use crate::{
    editor::{Binding, Draft, MacroStep, validate_expression},
    layout,
    protocol::Model,
    settings,
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

pub fn catalog() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("key-catalog.json")).expect("key catalog")
    })
}
#[derive(Clone, Copy)]
struct KeyFacts {
    basic: bool,
    header: Option<&'static str>,
    reason: Option<&'static str>,
    setting: Option<&'static str>,
    setting_label: Option<&'static str>,
}
fn key_facts() -> &'static std::collections::HashMap<&'static str, KeyFacts> {
    static FACTS: OnceLock<std::collections::HashMap<&'static str, KeyFacts>> = OnceLock::new();
    FACTS.get_or_init(|| {
        let mut facts = std::collections::HashMap::new();
        for key in catalog().as_array().unwrap() {
            let value = KeyFacts {
                basic: key["basic"] == true,
                header: key["header"].as_str(),
                reason: key["unavailable_reason"].as_str(),
                setting: key["requires_setting"].as_str(),
                setting_label: key["setting_label"].as_str(),
            };
            facts.insert(key["code"].as_str().unwrap(), value);
            for alias in key["aliases"].as_array().unwrap() {
                if let Some(alias) = alias.as_str() {
                    facts.insert(alias, value);
                }
            }
        }
        facts
    })
}
pub fn unavailable_reason(code: &str, draft: Option<&Draft>) -> Option<String> {
    if matches!(code, "BLE_MENU" | "BT_MENU" | "ZSA_SHIP_MODE" | "ZSA_SHP")
        && draft.is_some_and(|d| d.model != Model::WirelessVoyager)
    {
        return Some("This key requires a Wireless Voyager.".into());
    }
    let fact = key_facts().get(code)?;
    if let Some(reason) = fact.reason {
        return Some(reason.into());
    }
    if let (Some(draft), Some(setting)) = (draft, fact.setting)
        && !settings::enabled(draft, setting)
    {
        return Some(format!(
            "Turn on {} in keyboard Settings first.",
            fact.setting_label.unwrap_or(setting)
        ));
    }
    None
}
pub fn catalog_for(draft: &Draft) -> Value {
    let mut catalog = catalog().clone();
    for key in catalog.as_array_mut().unwrap() {
        if let Some(reason) = unavailable_reason(key["code"].as_str().unwrap(), Some(draft)) {
            key["unavailable_reason"] = json!(reason);
        }
    }
    catalog
}
fn expression_headers(
    expression: &str,
    draft: &Draft,
    headers: &mut BTreeSet<&'static str>,
) -> Result<()> {
    for token in
        expression.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
    {
        if let Some(reason) = unavailable_reason(token, Some(draft)) {
            anyhow::bail!("{token}: {reason}");
        }
        if let Some(header) = key_facts().get(token).and_then(|k| k.header) {
            headers.insert(header);
        }
    }
    Ok(())
}
pub struct FirmwareSource {
    pub source: String,
    pub config: String,
    pub rules: String,
    pub modules: Value,
}
fn chordal_hold_hand(
    model: Model,
    key: &layout::KeyPosition,
    exclude_thumbs: bool,
) -> &'static str {
    // Electrical matrix identities and QMK argument order stay fixed when the drawing changes.
    let (right, thumb) = match model {
        Model::Voyager | Model::WirelessVoyager | Model::Moonlander => {
            (key.row >= 6, matches!(key.row, 5 | 11))
        }
        Model::Ergodox => (key.row >= 7, key.col == 5),
        // Planck's bottom row crosses electrical halves. The centered 2u space is its thumb key.
        Model::Planck => (
            if key.qmk_index < 36 {
                key.qmk_index % 12 >= 6
            } else {
                key.qmk_index >= 42
            },
            key.qmk_index == 41,
        ),
    };
    if exclude_thumbs && thumb {
        "'*'"
    } else if right {
        "'R'"
    } else {
        "'L'"
    }
}

pub fn generate(d: &Draft) -> Result<FirmwareSource> {
    d.validate()?;
    ensure!(
        d.layout.identity.starts_with("local/") || d.layout.extra.contains_key("config"),
        "Restore the original Oryx settings before building this older draft; your key edits will be kept"
    );
    let geometry = layout::geometry(d.model);
    let layout_macro = match d.model {
        Model::Ergodox => "LAYOUT_ergodox",
        Model::Planck => "LAYOUT_planck_1x2uC",
        _ => "LAYOUT",
    };
    let mut config = settings::config(d)?;
    let mut modules = vec!["zsa/oryx", "zsa/defaults", "zsa/doubleclick"];
    if d.model == Model::WirelessVoyager {
        modules.push("zsa/wireless");
    }
    let mut rules = String::from(
        "TAP_DANCE_ENABLE = yes\nLAYER_LOCK_ENABLE = yes\nCAPS_WORD_ENABLE = yes\nREPEAT_KEY_ENABLE = yes\n",
    );
    for (field, feature) in [
        ("autoshift", "AUTO_SHIFT"),
        ("enableDynamicMacros", "DYNAMIC_MACRO"),
        ("enableSpaceCadet", "SPACE_CADET"),
        ("stenography", "STENO"),
    ] {
        rules.push_str(&format!(
            "{feature}_ENABLE = {}\n",
            if settings::enabled(d, field) {
                "yes"
            } else {
                "no"
            }
        ));
    }
    if settings::enabled(d, "stenography") {
        // Share keyboard reports to leave endpoints for serial stenography and Oryx's fixed raw-HID interface.
        rules.push_str("KEYBOARD_SHARED_EP = yes\n");
        rules.push_str(if settings::enabled(d, "geminipr") {
            "STENO_PROTOCOL = geminipr\n"
        } else {
            "STENO_PROTOCOL = txbolt\n"
        });
    }
    ensure!(
        d.layout
            .extra
            .get("config")
            .is_none_or(|v| v["liveTraining"] != false),
        "Keep Oryx / KeyGuru connection enabled to build with the keyboard service"
    );
    if settings::enabled(d, "disableNKRO") {
        rules.push_str("NKRO_ENABLE = no\n");
    }
    navigator(d, &mut config, &mut modules)?;
    let mut colors = BTreeSet::new();
    let mut consumers = BTreeSet::new();
    let mut headers = BTreeSet::new();
    let mut macros = Vec::new();
    let mut dances = Vec::new();
    let mut timing = Vec::new();
    let mut compiled = Vec::new();
    for (l, layer) in d.layout.layers.iter().enumerate() {
        let mut keys = vec![String::new(); geometry.len()];
        for i in 0..layer.keys.len() {
            let mut b = d
                .binding(l, i)
                .with_context(|| format!("Layer {l}, key {}", i + 1))?;
            b.validate(d.layout.layers.len())?;
            for (field, steps) in &b.macros.clone() {
                let code = format!("KG_SEQUENCE_{}", macros.len());
                macros.push(steps.clone());
                match field.as_str() {
                    "tap" => b.tap = code,
                    "hold" => b.hold = code,
                    "double_tap" => b.double_tap = code,
                    "tap_hold" => b.tap_hold = code,
                    "triple_tap" => b.triple_tap = code,
                    "triple_hold" => b.triple_hold = code,
                    _ => unreachable!(),
                }
            }
            for expression in b.stages() {
                validate_expression(expression, d.layout.layers.len())?;
                if let Some(color) = expression.strip_prefix("KG_RGB_") {
                    colors.insert(parse_color(color)?);
                }
                if let Some(usage) = expression.strip_prefix("KG_CONSUMER_") {
                    ensure!(
                        usage.len() == 4 && usage.bytes().all(|b| b.is_ascii_hexdigit()),
                        "Invalid consumer HID usage"
                    );
                    consumers.insert(u16::from_str_radix(usage, 16)?);
                }
            }
            for expression in b
                .stages()
                .into_iter()
                .chain(b.macros.values().flatten().map(|s| s.code.as_str()))
            {
                expression_headers(expression, d, &mut headers)?;
            }
            let extra = !b.double_tap.is_empty()
                || !b.tap_hold.is_empty()
                || !b.triple_tap.is_empty()
                || !b.triple_hold.is_empty();
            let key = if b.hold.is_empty() && !extra {
                nonempty(&b.tap).into()
            } else if b.tap.is_empty() && !extra {
                nonempty(&b.hold).into()
            } else if !extra
                && b.behavior != "tap_dance"
                && !settings::enabled(d, "legacyDualFunctionDances")
                && dual(&b).is_some()
            {
                dual(&b).unwrap()
            } else {
                let n = dances.len();
                dances.push(
                    dance(
                        n,
                        &b,
                        d.layout
                            .extra
                            .get("config")
                            .and_then(|c| c["dancesTapAction"].as_bool())
                            .unwrap_or(true),
                    )
                    .with_context(|| format!("Layer {l}, key {}", i + 1))?,
                );
                format!("TD({n})")
            };
            if let Some(term) = b.tapping_term {
                timing.push((key.clone(), geometry[i].row, geometry[i].col, term));
            }
            keys[geometry[i].qmk_index] = key;
        }
        compiled.push(keys);
    }
    for combo in d
        .layout
        .extra
        .get("combos")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let output = crate::editor::import_action(&combo["trigger"]["tap"], d.layout.layers.len())?;
        expression_headers(&output, d, &mut headers)?;
    }
    let mut source = String::from(
        "#include QMK_KEYBOARD_H\n#include \"process_rgb_matrix.h\"\n#include \"process_layer_lock.h\"\n",
    );
    for h in headers {
        source.push_str(&format!("#include \"{h}\"\n"));
    }
    source.push_str("enum kg_codes { KG_START = ZSA_SAFE_RANGE,\n");
    for color in &colors {
        source.push_str(&format!("KG_RGB_{color:06X},\n"));
    }
    for usage in &consumers {
        source.push_str(&format!("KG_CONSUMER_{usage:04X},\n"));
    }
    for n in 0..macros.len() {
        source.push_str(&format!("KG_SEQUENCE_{n},\n"));
    }
    source.push_str("};\n");
    source.push_str(&format!(
        "const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {{\n{}\n}};\n",
        compiled
            .iter()
            .enumerate()
            .map(|(l, keys)| format!("[{l}]={layout_macro}({})", keys.join(", ")))
            .collect::<Vec<_>>()
            .join(",\n")
    ));
    if settings::enabled(d, "chordalHold") {
        let mut hands = vec!["'L'"; geometry.len()];
        for k in &geometry {
            hands[k.qmk_index] =
                chordal_hold_hand(d.model, k, settings::enabled(d, "chordalHoldExcludeThumbs"));
        }
        source.push_str(&format!("const char chordal_hold_layout[MATRIX_ROWS][MATRIX_COLS] PROGMEM = {layout_macro}({});\n",hands.join(",")));
    }
    source.push_str("uint16_t get_tapping_term(uint16_t keycode,keyrecord_t *record) {\n");
    // Tap-dance timeout passes an empty record; native dual-role keys use their physical position.
    for (code, row, col, term) in timing {
        if code.starts_with("TD(") {
            source.push_str(&format!("if(keycode=={code}) return {term};\n"));
        } else {
            source.push_str(&format!("if(record->event.key.row=={row} && record->event.key.col=={col} && keycode=={code}) return {term};\n"));
        }
    }
    source.push_str("return TAPPING_TERM;}\n");
    source.push_str(&custom_actions(&colors, &consumers, &macros));
    if !dances.is_empty() {
        source.push_str(STAGE_DISPATCH);
        source.push_str(&dances.join("\n"));
        source.push_str("tap_dance_action_t tap_dance_actions[]={\n");
        for n in 0..dances.len() {
            source.push_str(&format!(
                "[{n}]=ACTION_TAP_DANCE_FN_ADVANCED(kg_each_{n},kg_finish_{n},kg_reset_{n}),\n"
            ));
        }
        source.push_str("};\n");
    }
    source.push_str(&lighting(d)?);
    if let Some(combos) = d
        .layout
        .extra
        .get("combos")
        .and_then(Value::as_array)
        .filter(|v| !v.is_empty())
    {
        ensure!(combos.len() <= 128, "A layout supports at most 128 combos");
        rules.push_str("COMBO_ENABLE = yes\n");
        config.push_str("#define COMBO_SHOULD_TRIGGER\n");
        let mut defs = Vec::new();
        let mut restrictions = Vec::new();
        for (n, combo) in combos.iter().enumerate() {
            let layer = combo["layerIdx"].as_u64().context("Missing combo layer")? as usize;
            ensure!(
                layer < compiled.len(),
                "Combo refers to an unavailable layer"
            );
            let indices = combo["keyIndices"]
                .as_array()
                .context("Invalid combo keys")?;
            ensure!((2..=8).contains(&indices.len()), "A combo needs 2–8 keys");
            let mut keys = Vec::new();
            for index in indices {
                let i = index.as_u64().context("Invalid combo index")? as usize;
                ensure!(i < geometry.len(), "Combo key is out of range");
                keys.push(compiled[layer][geometry[i].qmk_index].clone());
            }
            ensure!(
                keys.iter().collect::<BTreeSet<_>>().len() == keys.len(),
                "Combo has duplicate keycodes; assign distinct actions to its trigger keys"
            );
            let trigger =
                crate::editor::import_action(&combo["trigger"]["tap"], d.layout.layers.len())?;
            ensure!(
                !trigger.is_empty()
                    && ["hold", "doubleTap", "tapHold"]
                        .iter()
                        .all(|s| combo["trigger"][*s].is_null()),
                "This combo needs a single tap action"
            );
            ensure!(
                combo["trigger"]["tap"]["macro"].is_null(),
                "Macro combo triggers are preserved but need a local single-key trigger before building"
            );
            source.push_str(&format!(
                "const uint16_t PROGMEM kg_combo_{n}[]={{ {}, COMBO_END }};\n",
                keys.join(",")
            ));
            defs.push(format!("[{n}]=COMBO(kg_combo_{n},{trigger})"));
            let allowed = if settings::enabled(d, "layerIndependentCombos") {
                (0..compiled.len()).collect()
            } else if let Some(v) = combo["allowedLayerIndices"].as_array() {
                v.iter()
                    .map(|x| {
                        x.as_u64()
                            .map(|x| x as usize)
                            .context("Invalid combo layer")
                    })
                    .collect::<Result<Vec<_>>>()?
            } else {
                vec![layer]
            };
            ensure!(
                allowed.iter().all(|l| *l < compiled.len()),
                "Combo allowed layer is out of range"
            );
            restrictions.push(format!(
                "case {n}: return {};",
                if allowed.is_empty() {
                    "false".into()
                } else {
                    allowed
                        .iter()
                        .map(|l| format!("layer=={l}"))
                        .collect::<Vec<_>>()
                        .join("||")
                }
            ));
        }
        source.push_str(&format!("combo_t key_combos[]={{ {} }};\nbool combo_should_trigger(uint16_t index,combo_t *combo,uint16_t keycode,keyrecord_t *record){{ uint8_t layer=get_highest_layer(layer_state|default_layer_state);switch(index){{ {} }}return false;}}\n",defs.join(","),restrictions.join("\n")));
    }
    Ok(FirmwareSource {
        source,
        config,
        rules,
        modules: json!({"modules":modules}),
    })
}
fn nonempty(s: &str) -> &str {
    if s.is_empty() { "KC_NO" } else { s }
}
fn dual(b: &Binding) -> Option<String> {
    if !basic_expression(&b.tap) || b.tap.contains('(') {
        return None;
    }
    let modifier = match b.hold.as_str() {
        "KC_LCTRL" | "KC_LCTL" | "KC_LEFT_CTRL" => "MOD_LCTL",
        "KC_RCTRL" | "KC_RCTL" | "KC_RIGHT_CTRL" => "MOD_RCTL",
        "KC_LSHIFT" | "KC_LSFT" | "KC_LEFT_SHIFT" => "MOD_LSFT",
        "KC_RSHIFT" | "KC_RSFT" | "KC_RIGHT_SHIFT" => "MOD_RSFT",
        "KC_LALT" | "KC_LEFT_ALT" => "MOD_LALT",
        "KC_RALT" | "KC_RIGHT_ALT" => "MOD_RALT",
        "KC_LGUI" | "KC_LEFT_GUI" => "MOD_LGUI",
        "KC_RGUI" | "KC_RIGHT_GUI" => "MOD_RGUI",
        _ => "",
    };
    if !modifier.is_empty() {
        Some(format!("MT({modifier},{})", b.tap))
    } else {
        b.hold
            .strip_prefix("MO(")
            .and_then(|s| s.strip_suffix(')'))
            .filter(|s| s.parse::<u8>().is_ok_and(|l| l < 16))
            .map(|l| format!("LT({l},{})", b.tap))
    }
}
fn dance(n: usize, b: &Binding, prefer_tap: bool) -> Result<String> {
    for s in b.stages() {
        ensure!(
            !s.split(['(', ')', ',', ' '])
                .any(|token| ["MT", "LT", "TT", "LM"].contains(&token)),
            "Nested dual-function actions cannot be a tap-dance stage"
        );
        ensure!(
            s.is_empty()
                || basic_expression(s)
                || s.starts_with("KG_")
                || [
                    "MO(",
                    "TG(",
                    "TO(",
                    "DF(",
                    "OSL(",
                    "OSM(",
                    "RM_",
                    "RGB_",
                    "NAVIGATOR_",
                    "AUTOMOUSE_"
                ]
                .iter()
                .any(|prefix| s.starts_with(prefix))
                || [
                    "CW_TOGG",
                    "QK_CAPS_WORD_TOGGLE",
                    "QK_LLCK",
                    "QK_LAYER_LOCK",
                    "KC_MS_DBL_CLICK",
                    "DRAG_SCROLL",
                    "TOGGLE_SCROLL",
                    "TOGGLE_SCROLL_VERTICAL",
                    "TOGGLE_AIM",
                    "TOGGLE_TURBO",
                    "TOGGLE_LAYER_COLOR",
                    "LED_LEVEL"
                ]
                .contains(&s),
            "This quantum action can be a single key, but cannot be nested inside a tap dance yet"
        );
    }
    let max = if !b.triple_tap.is_empty() || !b.triple_hold.is_empty() {
        3
    } else {
        2
    };
    let held = if prefer_tap {
        "!s->interrupted&&s->pressed"
    } else {
        "s->pressed"
    };
    let tap = nonempty(&b.tap);
    let mut out = format!(
        "static uint16_t kg_held_{n};\nstatic void kg_each_{n}(tap_dance_state_t *s,void *u){{if(s->count=={}){{for(uint8_t i=0;i<s->count;i++){{kg_stage({tap},true);kg_stage({tap},false);}}}}else if(s->count>{}){{kg_stage({tap},true);kg_stage({tap},false);}}}}\n",
        max + 1,
        max + 1
    );
    out.push_str(&format!("static void kg_finish_{n}(tap_dance_state_t *s,void *u){{kg_held_{n}=KC_NO;if(s->count>{max})return; if(s->interrupted&&s->count>1){{for(uint8_t i=1;i<s->count;i++){{kg_stage({tap},true);kg_stage({tap},false);}}kg_held_{n}={tap};}}else{{switch((s->count-1)*2+(({held})?1:0)){{\n"));
    for (i, code) in b.stages().iter().enumerate().take(max * 2) {
        if code.is_empty() {
            out.push_str(&format!("case {i}: for(uint8_t i=0;i<{};i++){{kg_stage({tap},true);kg_stage({tap},false);}} kg_held_{n}={tap};break;\n",i/2));
        } else {
            out.push_str(&format!("case {i}: kg_held_{n}={code};break;\n"));
        }
    }
    out.push_str(&format!("}}}}kg_stage(kg_held_{n},true);}}\nstatic void kg_reset_{n}(tap_dance_state_t *s,void *u){{kg_stage(kg_held_{n},false);kg_held_{n}=KC_NO;}}\n"));
    Ok(out)
}
pub fn basic_expression(code: &str) -> bool {
    for wrapper in [
        "LCTL(", "LSFT(", "LALT(", "LGUI(", "RCTL(", "RSFT(", "RALT(", "RGUI(", "S(", "C(", "A(",
        "G(",
    ] {
        if let Some(inner) = code.strip_prefix(wrapper).and_then(|s| s.strip_suffix(')')) {
            return basic_expression(inner);
        }
    }
    key_facts().get(code).is_some_and(|k| k.basic)
}
fn custom_actions(
    colors: &BTreeSet<u32>,
    consumers: &BTreeSet<u16>,
    macros: &[Vec<MacroStep>],
) -> String {
    let mut out = String::new();
    if !macros.is_empty() {
        out.push_str("typedef struct {uint16_t code,delay;} kg_macro_step;\n");
        for (n, steps) in macros.iter().enumerate() {
            out.push_str(&format!(
                "static const kg_macro_step kg_macro_{n}[]={{ {} }};\n",
                steps
                    .iter()
                    .map(|s| format!("{{{},{}}}", s.code, s.delay))
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        out.push_str("static const kg_macro_step *kg_sequence;static uint16_t kg_sequence_count,kg_sequence_index,kg_sequence_delay;static uint32_t kg_sequence_time;\nvoid housekeeping_task_user(void){if(!kg_sequence||timer_elapsed32(kg_sequence_time)<kg_sequence_delay)return;if(kg_sequence_index>=kg_sequence_count){kg_sequence=NULL;return;}kg_macro_step s=kg_sequence[kg_sequence_index++];if(s.code!=KC_NO&&s.code!=KC_TRANSPARENT)tap_code16(s.code);kg_sequence_time=timer_read32();kg_sequence_delay=s.delay;}\n");
    }
    out.push_str("static bool kg_custom(uint16_t keycode,bool down){switch(keycode){\n");
    for usage in consumers {
        out.push_str(&format!(
            "case KG_CONSUMER_{usage:04X}:host_consumer_send(down?{usage}:0);return false;\n"
        ));
    }
    for color in colors {
        let (h, s, v) = hsv(*color);
        out.push_str(&format!("case KG_RGB_{color:06X}:\n#ifdef RGB_MATRIX_ENABLE\nif(down)rgb_matrix_sethsv({h},{s},{v});\n#endif\nreturn false;\n"));
    }
    for (n, steps) in macros.iter().enumerate() {
        out.push_str(&format!("case KG_SEQUENCE_{n}:if(down&&!kg_sequence){{kg_sequence=kg_macro_{n};kg_sequence_count={};kg_sequence_index=0;kg_sequence_delay=0;kg_sequence_time=timer_read32();}}return false;\n",steps.len()));
    }
    out.push_str("}return true;}\nbool process_record_user(uint16_t keycode,keyrecord_t *record){return kg_custom(keycode,record->event.pressed);}\n");
    out
}
const STAGE_DISPATCH: &str = r#"
static void kg_stage(uint16_t code,bool down){
if(code==KC_NO||code==KC_TRANSPARENT)return;
if(!kg_custom(code,down))return;
keyrecord_t record={.event={.pressed=down,.time=timer_read()}};
if(!process_record_modules(code,&record))return;
if(code>=QK_KB){process_record_kb(code,&record);return;}
if(IS_QK_MOMENTARY(code)){if(down)layer_on(QK_MOMENTARY_GET_LAYER(code));else layer_off(QK_MOMENTARY_GET_LAYER(code));return;}
if(IS_QK_TOGGLE_LAYER(code)){if(down)layer_invert(QK_TOGGLE_LAYER_GET_LAYER(code));return;}
if(IS_QK_TO(code)){if(down)layer_move(QK_TO_GET_LAYER(code));return;}
if(IS_QK_DEF_LAYER(code)){if(down)default_layer_set((layer_state_t)1<<QK_DEF_LAYER_GET_LAYER(code));return;}
if(IS_QK_ONE_SHOT_LAYER(code)){if(down)set_oneshot_layer(QK_ONE_SHOT_LAYER_GET_LAYER(code),ONESHOT_START);else clear_oneshot_layer_state(ONESHOT_PRESSED);return;}
if(IS_QK_ONE_SHOT_MOD(code)){if(down)set_oneshot_mods(QK_ONE_SHOT_MOD_GET_MODS(code));return;}
#ifdef RGB_MATRIX_ENABLE
if(!process_rgb_matrix(code,&record))return;
#endif
#ifdef LAYER_LOCK_ENABLE
if(!process_layer_lock(code,&record))return;
#endif
#ifdef CAPS_WORD_ENABLE
if(code==CW_TOGG){if(down)caps_word_toggle();return;}
#endif
if(down)register_code16(code);else unregister_code16(code);
}
"#;
fn hsv(rgb: u32) -> (u8, u8, u8) {
    let (r, g, b) = (
        ((rgb >> 16) & 255) as f64 / 255.0,
        ((rgb >> 8) & 255) as f64 / 255.0,
        (rgb & 255) as f64 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    (
        (hue * 255.0 / 6.0).round() as u8,
        if max == 0.0 {
            0
        } else {
            (delta / max * 255.0).round() as u8
        },
        (max * 255.0).round() as u8,
    )
}
pub fn parse_color(s: &str) -> Result<u32> {
    let s = s.trim_start_matches('#');
    ensure!(
        s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()),
        "Use a six-digit RGB color"
    );
    Ok(u32::from_str_radix(s, 16)?)
}
fn lighting(d: &Draft) -> Result<String> {
    let mut cases = String::new();
    let geometry = layout::geometry(d.model);
    for (l, layer) in d.layout.layers.iter().enumerate() {
        let base = layer
            .extra
            .get("color")
            .and_then(Value::as_str)
            .map(parse_color)
            .transpose()?;
        let mut assignments = String::new();
        for (i, key) in layer.keys.iter().enumerate() {
            if let Some(color) = key["glowColor"]
                .as_str()
                .map(parse_color)
                .transpose()?
                .or(base)
            {
                let k = &geometry[i];
                assignments.push_str(&format!("count=rgb_matrix_map_row_column_to_led({},{},leds);for(uint8_t j=0;j<count;j++){{rgb_matrix_set_color(leds[j],({}UL*brightness)/255,({}UL*brightness)/255,({}UL*brightness)/255);}}\n",k.row,k.col,(color>>16)&255,(color>>8)&255,color&255));
            }
        }
        if !assignments.is_empty() {
            cases.push_str(&format!("case {l}: {assignments}break;\n"));
        }
    }
    if cases.is_empty() {
        return Ok(String::new());
    }
    Ok(format!(
        "#ifdef RGB_MATRIX_ENABLE\n#include \"oryx.h\"\nbool rgb_matrix_indicators_user(void){{if(rawhid_state.rgb_control||keyboard_config.disable_layer_led)return true;uint8_t leds[RGB_MATRIX_LED_COUNT],count,brightness=rgb_matrix_get_val();switch(get_highest_layer(layer_state|default_layer_state)){{{cases}}}return true;}}\n#endif\n"
    ))
}
fn navigator(d: &Draft, config: &mut String, modules: &mut Vec<&'static str>) -> Result<()> {
    let Some(navs) = d.layout.extra.get("navigators").and_then(Value::as_object) else {
        return Ok(());
    };
    ensure!(
        matches!(d.model, Model::Voyager | Model::WirelessVoyager)
            || navs.values().all(Value::is_null),
        "Navigator modules currently require a Voyager target"
    );
    let mut kinds = BTreeSet::new();
    for (side, nav) in navs {
        if nav.is_null() {
            continue;
        }
        ensure!(side == "left" || side == "right", "Unknown Navigator side");
        let kind = nav["kind"].as_str().context("Missing Navigator type")?;
        ensure!(
            ["trackball", "trackpad"].contains(&kind),
            "Unknown Navigator type"
        );
        ensure!(
            kinds.insert(kind),
            "Two Navigators of the same kind need a calibrated dual-device firmware target"
        );
        modules.push(if kind == "trackball" {
            "zsa/navigator_trackball"
        } else {
            "zsa/navigator_trackpad"
        });
        for (key, define, default, min, max) in [
            (
                "sensitivity",
                if kind == "trackball" {
                    "NAVIGATOR_TRACKBALL_CPI"
                } else {
                    "TRACKPAD_MOUSE_SENSITIVITY"
                },
                40.0,
                1.0,
                125.0,
            ),
            (
                "scrollSensitivity",
                "NAVIGATOR_SCROLL_DIVIDER",
                50.0,
                1.0,
                100.0,
            ),
            (
                "rotation",
                if kind == "trackball" {
                    "NAVIGATOR_TRACKBALL_ROTATION"
                } else {
                    "NAVIGATOR_TRACKPAD_ROTATION"
                },
                0.0,
                -180.0,
                180.0,
            ),
        ] {
            if let Some(v) = nav.get(key).filter(|v| !v.is_null()) {
                let n = v.as_f64().context("Invalid Navigator setting")?;
                ensure!(n >= min && n <= max, "Navigator {key} is outside its range");
                let _ = default;
                if kind == "trackpad" && key == "sensitivity" {
                    config.push_str(&format!("#define {define} {:.4}f\n", n / 100.0));
                } else if kind == "trackball" || key == "rotation" {
                    config.push_str(&format!("#define {define} {n}\n"));
                }
            }
        }
        for (key, define) in [
            ("invertScrollX", "NAVIGATOR_SCROLL_INVERT_X"),
            ("invertScrollY", "NAVIGATOR_SCROLL_INVERT_Y"),
            ("scrollOnly", "NAVIGATOR_TRACKBALL_SCROLL_ONLY"),
        ] {
            if kind == "trackball"
                && (nav[key] == true
                    || nav["invertScroll"] == true && key.starts_with("invertScroll"))
            {
                config.push_str(&format!("#define {define}\n"));
            }
        }
        if kind == "trackball" {
            for (key, define, default) in [
                ("aimDivider", "NAVIGATOR_AIM_DIVIDER", 3),
                ("turboMultiplier", "NAVIGATOR_TURBO_MULTIPLIER", 3),
            ] {
                let n = nav[key].as_u64().unwrap_or(default);
                ensure!((1..=10).contains(&n), "Invalid Navigator speed setting");
                config.push_str(&format!("#define {define} {n}\n"));
            }
            for (key, define) in [
                ("aimLayers", "NAVIGATOR_AIM_LAYERS"),
                ("turboLayers", "NAVIGATOR_TURBO_LAYERS"),
                ("dragScrollLayers", "NAVIGATOR_DRAG_SCROLL_LAYERS"),
            ] {
                if let Some(layers) = nav[key].as_array().filter(|l| !l.is_empty()) {
                    let layers = layers
                        .iter()
                        .map(|l| {
                            let n = l.as_u64().context("Invalid Navigator layer")?;
                            ensure!(
                                n < d.layout.layers.len() as u64,
                                "Navigator layer is out of range"
                            );
                            Ok(n.to_string())
                        })
                        .collect::<Result<Vec<_>>>()?;
                    config.push_str(&format!("#define {define} {{{}}}\n", layers.join(",")));
                }
            }
            for field in ["aimSpeed", "turboSpeed"] {
                ensure!(
                    nav[field].is_null() || nav[field] == 1,
                    "Restore the Navigator's speed preset to default and choose an explicit local divider or multiplier"
                );
            }
        }
        if let Some(layer) = d
            .layout
            .layers
            .iter()
            .find(|l| l.extra.get("automouse") == Some(&Value::Bool(true)))
        {
            if !modules.contains(&"zsa/automouse") {
                modules.push("zsa/automouse");
                config.push_str(&format!("#define AUTOMOUSE_LAYER {}\n", layer.position));
            }
            let suffix = if kind == "trackball" {
                "TRACKBALL"
            } else {
                "TRACKPAD"
            };
            for (key, define, default, min, max) in [
                ("automouseTime", "TIMEOUT", 650, 1, 10000),
                ("automouseThreshold", "THRESHOLD", 10, 0, 100),
                ("oneShotAutoMouseTimeout", "ONESHOT_TIMEOUT", 0, 0, 60),
            ] {
                let n = nav[key].as_u64().unwrap_or(default);
                ensure!((min..=max).contains(&n), "Invalid Navigator {key}");
                config.push_str(&format!(
                    "#define AUTOMOUSE_{define}_{suffix} {}\n",
                    if key == "oneShotAutoMouseTimeout" {
                        n * 1000
                    } else {
                        n
                    }
                ));
            }
            config.push_str(&format!(
                "#define AUTOMOUSE_ONESHOT_{suffix} {}\n",
                nav["oneShotAutoMouse"] == true
            ));
        }
        for field in ["tap", "tapRight"] {
            ensure!(
                nav[field].is_null(),
                "Navigator {field} gesture is preserved but cannot be built yet"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wireless_module_and_keycodes_require_the_wireless_target() {
        let mut draft:Draft=serde_json::from_value(json!({"model":"wireless_voyager","pid":0x1978,"layout":{"title":"Wireless","identity":"default/latest","config":{"qmk24":true},"layers":[{"position":0,"keys":vec![json!({"tap":{"code":"KC_A"}});52]}]}})).unwrap();
        draft.layout.layers[0].keys[0] = json!({"tap":{"code":"BT_MENU"}});
        draft.layout.layers[0].keys[1] = json!({"tap":{"code":"ZSA_SHIP_MODE"}});
        draft.validate().unwrap();
        let source = generate(&draft).unwrap();
        assert!(source.modules.to_string().contains("zsa/wireless"));
        assert!(source.source.contains("BT_MENU"));
        assert!(source.source.contains("ZSA_SHIP_MODE"));
        assert!(unavailable_reason("BT_MENU", Some(&draft)).is_none());
        draft.model = Model::Voyager;
        draft.pid = 0x1977;
        assert!(
            unavailable_reason("BLE_MENU", Some(&draft))
                .unwrap()
                .contains("Wireless Voyager")
        );
        assert!(generate(&draft).is_err());
    }
    #[test]
    fn chordal_hands_use_hardware_identity_and_exclude_only_thumb_positions() {
        // Expected LAYOUT argument order from each ZSA QMK keyboard definition.
        let cases: [(Model, u16, String, &[usize]); 4] = [
            (
                Model::Voyager,
                0x1977,
                "LLLLLLRRRRRR".repeat(4) + "LLRR",
                &[48, 49, 50, 51],
            ),
            (
                Model::Moonlander,
                0x1969,
                "LLLLLLLRRRRRRR".repeat(3) + &"LLLLLLRRRRRR".repeat(2) + "LLLRRR",
                &[59, 60, 66, 67, 68, 69, 70, 71],
            ),
            (
                Model::Ergodox,
                0x4974,
                "L".repeat(38) + &"R".repeat(38),
                &[32, 33, 34, 35, 36, 37, 70, 71, 72, 73, 74, 75],
            ),
            (
                Model::Planck,
                0x6060,
                "LLLLLLRRRRRR".repeat(3) + "LLLLLLRRRRR",
                &[41],
            ),
        ];
        for (model, pid, hands, thumbs) in cases {
            let geometry = layout::geometry(model);
            assert_eq!(hands.len(), geometry.len());
            for exclude_thumbs in [false, true] {
                let expected: Vec<_> = hands
                    .chars()
                    .enumerate()
                    .map(|(i, hand)| {
                        if exclude_thumbs && thumbs.contains(&i) {
                            "'*'"
                        } else if hand == 'R' {
                            "'R'"
                        } else {
                            "'L'"
                        }
                    })
                    .collect();
                let draft = Draft {
                    model,
                    pid,
                    layout: layout::Layout {
                        title: "Chordal hold test".into(),
                        identity: "local/test".into(),
                        layers: vec![layout::Layer {
                            title: None,
                            position: 0,
                            keys: vec![json!({"tap":{"code":"KC_A"}}); geometry.len()],
                            extra: Default::default(),
                        }],
                        extra: serde_json::from_value(json!({"config":{
                            "chordalHold":true,
                            "chordalHoldExcludeThumbs":exclude_thumbs
                        }}))
                        .unwrap(),
                    },
                };
                let source = generate(&draft).unwrap().source;
                let declaration = source
                    .lines()
                    .find(|line| line.starts_with("const char chordal_hold_layout"))
                    .unwrap();
                assert!(
                    declaration.ends_with(&format!("({});", expected.join(","))),
                    "{model:?}, exclude_thumbs={exclude_thumbs}: {declaration}"
                );
                for mut key in geometry.clone() {
                    // Moving, resizing or rotating a cap cannot change firmware behavior.
                    key.x = -key.x;
                    key.y = 100.0;
                    key.w = 3.0;
                    key.h = 4.0;
                    key.r = 90.0;
                    key.rx = None;
                    key.ry = None;
                    assert_eq!(
                        chordal_hold_hand(model, &key, exclude_thumbs),
                        expected[key.qmk_index]
                    );
                }
            }
        }
    }

    #[test]
    fn combo_only_international_outputs_include_their_header() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../macos/Tests/Fixtures/voyager.json"))
                .unwrap();
        let mut draft = Draft {
            model: Model::Voyager,
            pid: 0x1977,
            layout: serde_json::from_value(fixture["state"]["layout"].clone()).unwrap(),
        };
        draft.layout.extra.insert("combos".into(),json!([{"name":"French shortcut","layerIdx":0,"keyIndices":[0,1],"allowedLayerIndices":[0],"trigger":{"tap":{"code":"LGUI(FR_A)"}}}]));
        draft
            .validate_combo(&draft.layout.extra["combos"][0])
            .unwrap();
        assert!(
            generate(&draft)
                .unwrap()
                .source
                .contains("#include \"keymap_french_mac_iso.h\"")
        );
    }
    #[test]
    fn unavailable_actions_explain_missing_settings_and_refresh_after_enabling() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../macos/Tests/Fixtures/voyager.json"))
                .unwrap();
        let mut draft = Draft {
            model: Model::Voyager,
            pid: 0x1977,
            layout: serde_json::from_value(fixture["state"]["layout"].clone()).unwrap(),
        };
        draft
            .layout
            .extra
            .insert("config".into(), json!({"enableDynamicMacros":false}));
        let code = "QK_DYNAMIC_MACRO_PLAY_1";
        assert!(
            unavailable_reason(code, Some(&draft))
                .unwrap()
                .contains("Settings")
        );
        assert!(
            catalog_for(&draft)
                .as_array()
                .unwrap()
                .iter()
                .find(|k| k["code"] == code)
                .unwrap()["unavailable_reason"]
                .is_string()
        );
        draft
            .layout
            .extra
            .insert("config".into(), json!({"enableDynamicMacros":true}));
        assert_eq!(unavailable_reason(code, Some(&draft)), None);
        assert!(
            catalog_for(&draft)
                .as_array()
                .unwrap()
                .iter()
                .find(|k| k["code"] == code)
                .unwrap()["unavailable_reason"]
                .is_null()
        );
        assert!(
            unavailable_reason("QK_MIDI_ALL_NOTES_OFF", Some(&draft))
                .unwrap()
                .contains("MIDI")
        );
    }
    #[test]
    fn dual_role_and_dance_generation() {
        let b = Binding {
            tap: "KC_A".into(),
            hold: "KC_LEFT_CTRL".into(),
            ..Default::default()
        };
        assert_eq!(dual(&b).as_deref(), Some("MT(MOD_LCTL,KC_A)"));
        let b = Binding {
            triple_tap: "KC_C".into(),
            ..b
        };
        let code = dance(0, &b, true).unwrap();
        assert!(code.contains("case 4: kg_held_0=KC_C"));
        assert!(code.contains("if(s->count>3)return"));
        assert!(parse_color("#ffae64").is_ok());
        assert!(parse_color("#fff;bad").is_err());
        assert!(basic_expression("LGUI(KC_C)"));
        assert!(basic_expression("KC_MS_BTN1"));
        assert!(!basic_expression("MO(1)"));
        assert!(
            dance(
                1,
                &Binding {
                    tap: "KC_A".into(),
                    hold: "LALT(KC_NO)".into(),
                    ..Default::default()
                },
                true
            )
            .is_ok()
        );
    }
    #[test]
    fn generated_dance_executes_six_stages_and_interrupted_fallbacks() {
        let binding = Binding {
            tap: "KC_A".into(),
            hold: "KC_LCTL".into(),
            double_tap: "KC_B".into(),
            tap_hold: "MO(1)".into(),
            triple_tap: "KC_C".into(),
            triple_hold: "KC_D".into(),
            ..Default::default()
        };
        let prefix = r#"
#include <stdint.h>
#include <stdbool.h>
#include <assert.h>
#define KC_NO 0
#define KC_A 4
#define KC_B 5
#define KC_C 6
#define KC_D 7
#define KC_LCTL 224
#define MO(n) (100+(n))
typedef struct {int count;bool interrupted,pressed;} tap_dance_state_t;
static int codes[32],downs[32],events;
static void kg_stage(uint16_t code,bool down){if(code){codes[events]=code;downs[events++]=down;}}
"#;
        let harness = r#"
int main(void){
int expected[]={KC_A,KC_LCTL,KC_B,MO(1),KC_C,KC_D};
for(int i=0;i<6;i++){events=0;tap_dance_state_t s={.count=i/2+1,.pressed=i%2};kg_finish_0(&s,0);kg_reset_0(&s,0);assert(events==2);assert(codes[0]==expected[i]&&codes[1]==expected[i]);assert(downs[0]&&!downs[1]);}
for(int count=2;count<=3;count++){events=0;tap_dance_state_t s={.count=count,.pressed=true,.interrupted=true};kg_finish_0(&s,0);kg_reset_0(&s,0);assert(events==2*count);for(int i=0;i<events;i++)assert(codes[i]==KC_A&&downs[i]==(i%2==0));}
events=0;tap_dance_state_t s={.count=4};kg_each_0(&s,0);kg_finish_0(&s,0);kg_reset_0(&s,0);assert(events==8);
return 0;}
"#;
        let directory = std::env::temp_dir().join(format!("keyguru-dance-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("dance.c");
        let binary = directory.join("dance");
        std::fs::write(
            &path,
            format!("{prefix}{}{harness}", dance(0, &binding, true).unwrap()),
        )
        .unwrap();
        let result = std::process::Command::new("cc")
            .arg(&path)
            .arg("-o")
            .arg(&binary)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(
            std::process::Command::new(&binary)
                .status()
                .unwrap()
                .success()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
