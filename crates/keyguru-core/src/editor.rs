use crate::{
    layout::{self, Layout},
    protocol::Model,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub model: Model,
    pub pid: u16,
    pub layout: Layout,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Binding {
    pub tap: String,
    pub hold: String,
    pub double_tap: String,
    pub tap_hold: String,
    pub triple_tap: String,
    pub triple_hold: String,
    pub tapping_term: Option<u16>,
    pub behavior: String,
    pub macros: std::collections::BTreeMap<String, Vec<MacroStep>>,
    pub macro_labels: std::collections::BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroStep {
    pub code: String,
    #[serde(default)]
    pub delay: u16,
}
impl Binding {
    pub fn stages(&self) -> [&str; 6] {
        [
            &self.tap,
            &self.hold,
            &self.double_tap,
            &self.tap_hold,
            &self.triple_tap,
            &self.triple_hold,
        ]
    }
    pub fn validate(&self, layers: usize) -> Result<()> {
        ensure!(
            matches!(self.behavior.as_str(), "" | "auto" | "tap_dance"),
            "Unknown key behavior"
        );
        ensure!(
            self.tapping_term.is_none_or(|v| (50..=5000).contains(&v)),
            "Tapping term must be 50–5000 ms"
        );
        for s in self.stages() {
            validate_expression(s, layers)?;
        }
        ensure!(self.macros.len() <= 6, "Too many macros on one key");
        for (stage, label) in &self.macro_labels {
            ensure!(
                self.macros.contains_key(stage),
                "A macro label needs an existing macro"
            );
            ensure!(
                label.chars().count() <= 80,
                "Keep macro labels under 80 characters"
            );
        }
        for (stage, steps) in &self.macros {
            ensure!(
                [
                    "tap",
                    "hold",
                    "double_tap",
                    "tap_hold",
                    "triple_tap",
                    "triple_hold"
                ]
                .contains(&stage.as_str()),
                "Unknown macro stage"
            );
            ensure!(
                !steps.is_empty() && steps.len() <= 128,
                "A macro needs 1–128 steps"
            );
            for step in steps {
                validate_expression(&step.code, layers)?;
                ensure!(
                    step.delay <= 5000 && !step.code.is_empty(),
                    "Invalid macro step"
                );
                ensure!(
                    crate::compiler::basic_expression(&step.code),
                    "Macros accept basic, mouse, media, international keys and modifier chords"
                );
            }
        }
        Ok(())
    }
}
impl Draft {
    pub fn normalize_legacy_target(&mut self) {
        if self.pid == 0x1978 && self.model == Model::Voyager {
            self.model = Model::WirelessVoyager;
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            Model::identify(0x3297, self.pid) == Some(self.model),
            "Keyboard model and hardware revision do not match"
        );
        ensure!(
            !self.layout.title.is_empty() && self.layout.title.len() <= 200,
            "Give the layout a title of 1–200 characters"
        );
        ensure!(
            !self.layout.layers.is_empty() && self.layout.layers.len() <= 32,
            "A layout needs 1–32 layers"
        );
        let count = layout::geometry(self.model).len();
        for (i, layer) in self.layout.layers.iter().enumerate() {
            ensure!(
                usize::from(layer.position) == i && layer.keys.len() == count,
                "Layer {i} has the wrong position or number of keys"
            );
            ensure!(
                layer.title.as_ref().is_none_or(|v| v.len() <= 200),
                "Layer title is too long"
            );
            ensure!(
                layer.keys.iter().all(Value::is_object),
                "Invalid key data on layer {i}"
            );
        }
        Ok(())
    }
    pub fn binding(&self, layer: usize, index: usize) -> Result<Binding> {
        let key = self
            .layout
            .layers
            .get(layer)
            .and_then(|l| l.keys.get(index))
            .context("Select an existing key")?;
        if let Some(value) = key.get("keyguru") {
            return Ok(serde_json::from_value(value.clone())?);
        }
        let mut binding = Binding {
            tap: import_action(&key["tap"], self.layout.layers.len())?,
            hold: import_action(&key["hold"], self.layout.layers.len())?,
            double_tap: import_action(&key["doubleTap"], self.layout.layers.len())?,
            tap_hold: import_action(&key["tapHold"], self.layout.layers.len())?,
            tapping_term: key["tappingTerm"].as_u64().map(u16::try_from).transpose()?,
            ..Default::default()
        };
        for (stage, field) in [
            ("tap", "tap"),
            ("hold", "hold"),
            ("double_tap", "doubleTap"),
            ("tap_hold", "tapHold"),
        ] {
            if let Some(m) = key[field]["macro"].as_object() {
                let steps = m
                    .get("keys")
                    .and_then(Value::as_array)
                    .context("Missing macro steps")?;
                let mut converted = Vec::new();
                for step in steps {
                    let mut code = import_action(step, self.layout.layers.len())?;
                    if m.get("applyAlt").and_then(Value::as_bool) == Some(true) {
                        code = format!("LALT({code})");
                    }
                    converted.push(MacroStep {
                        code,
                        delay: step["delay"].as_u64().unwrap_or(100).try_into()?,
                    });
                }
                if m.get("endEnter").and_then(Value::as_bool) == Some(true) {
                    converted.push(MacroStep {
                        code: "KC_ENTER".into(),
                        delay: 0,
                    });
                }
                binding.macros.insert(stage.into(), converted);
            }
        }
        if binding.stages().iter().all(|s| s.is_empty()) && binding.macros.is_empty() {
            binding.tap = "KC_TRANSPARENT".into();
        }
        binding.validate(self.layout.layers.len())?;
        Ok(binding)
    }
    pub fn set_key(
        &mut self,
        layer: usize,
        index: usize,
        binding: Binding,
        label: String,
    ) -> Result<()> {
        binding.validate(self.layout.layers.len())?;
        ensure!(
            label.chars().count() <= 80,
            "Keep the key label under 80 characters"
        );
        let key = self
            .layout
            .layers
            .get_mut(layer)
            .and_then(|l| l.keys.get_mut(index))
            .context("Select an existing key")?;
        key["keyguru"] = serde_json::to_value(binding)?;
        key["customLabel"] = json!(label);
        Ok(())
    }
    pub fn transfer_key(
        &mut self,
        from_layer: usize,
        from_index: usize,
        to_layer: usize,
        to_index: usize,
        swap: bool,
    ) -> Result<()> {
        let from = self
            .layout
            .layers
            .get(from_layer)
            .and_then(|l| l.keys.get(from_index))
            .context("Unknown source key")?
            .clone();
        let to = self
            .layout
            .layers
            .get(to_layer)
            .and_then(|l| l.keys.get(to_index))
            .context("Unknown destination key")?
            .clone();
        self.layout.layers[to_layer].keys[to_index] = from;
        if swap {
            self.layout.layers[from_layer].keys[from_index] = to;
        }
        Ok(())
    }
    pub fn move_layer(&mut self, from: usize, to: usize) -> Result<()> {
        let count = self.layout.layers.len();
        ensure!(from < count && to < count, "Choose an existing layer");
        let mut order: Vec<_> = (0..count).collect();
        let moved = order.remove(from);
        order.insert(to, moved);
        self.reorder_layers(&order)
    }
    pub fn remove_layer(&mut self, layer: usize) -> Result<()> {
        ensure!(self.layout.layers.len() > 1, "Keep at least one layer");
        ensure!(layer < self.layout.layers.len(), "Choose an existing layer");
        let order: Vec<_> = (0..self.layout.layers.len())
            .filter(|i| *i != layer)
            .collect();
        self.reorder_layers(&order)
    }
    fn reorder_layers(&mut self, order: &[usize]) -> Result<()> {
        let mut mapping = vec![None; self.layout.layers.len()];
        for (new, &old) in order.iter().enumerate() {
            mapping[old] = Some(new);
        }
        // Work on a copy so a blocked deletion or LT's 16-layer limit cannot partly change a draft.
        let mut next = self.clone();
        next.layout.layers = order
            .iter()
            .map(|&i| self.layout.layers[i].clone())
            .collect();
        for (position, layer) in next.layout.layers.iter_mut().enumerate() {
            layer.position = position as u8;
            for (index, key) in layer.keys.iter_mut().enumerate() {
                remap_key_layers(key, &mapping).map_err(|error| {
                    anyhow::anyhow!(
                        "Layer {} · Key {}: {error:#}. Change this binding first.",
                        layer.title.as_deref().unwrap_or("Untitled"),
                        index + 1
                    )
                })?;
            }
        }
        if let Some(combos) = next
            .layout
            .extra
            .get_mut("combos")
            .and_then(Value::as_array_mut)
        {
            combos.retain(|combo| {
                combo["layerIdx"]
                    .as_u64()
                    .is_none_or(|i| mapping.get(i as usize).is_none_or(Option::is_some))
            });
            for combo in combos {
                let name = combo["name"].as_str().unwrap_or("Untitled").to_owned();
                remap_index(&mut combo["layerIdx"], &mapping)
                    .with_context(|| format!("Combo {name}"))?;
                if let Some(allowed) = combo["allowedLayerIndices"].as_array_mut() {
                    for index in allowed {
                        remap_index(index, &mapping).with_context(|| format!("Combo {name}: change its activation layers before deleting this layer"))?;
                    }
                }
                remap_key_layers(&mut combo["trigger"], &mapping)?;
            }
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn validate_combo(&self, combo: &Value) -> Result<()> {
        ensure!(combo.is_object(), "Invalid combo");
        ensure!(
            combo["name"]
                .as_str()
                .is_some_and(|s| s.chars().count() <= 80),
            "Keep the combo name under 80 characters"
        );
        let layer = combo["layerIdx"].as_u64().context("Choose a combo layer")? as usize;
        ensure!(layer < self.layout.layers.len(), "Unknown combo layer");
        let indices = combo["keyIndices"]
            .as_array()
            .context("Choose the combo keys")?;
        ensure!((2..=8).contains(&indices.len()), "A combo needs 2–8 keys");
        let mut unique = std::collections::BTreeSet::new();
        for index in indices {
            let i = index.as_u64().context("Invalid combo key")? as usize;
            ensure!(
                i < self.layout.layers[layer].keys.len(),
                "Unknown combo key"
            );
            ensure!(unique.insert(i), "Choose distinct combo keys");
        }
        let allowed = combo["allowedLayerIndices"]
            .as_array()
            .context("Choose where the combo works")?;
        ensure!(
            !allowed.is_empty(),
            "Enable the combo on at least one layer"
        );
        for layer in allowed {
            ensure!(
                layer
                    .as_u64()
                    .is_some_and(|l| l < self.layout.layers.len() as u64),
                "Unknown combo activation layer"
            );
        }
        let trigger = &combo["trigger"];
        ensure!(
            ["hold", "doubleTap", "tapHold"]
                .iter()
                .all(|s| trigger[*s].is_null()),
            "Combos currently send one key or shortcut"
        );
        let code = import_action(&trigger["tap"], self.layout.layers.len())?;
        ensure!(
            !code.is_empty()
                && crate::compiler::basic_expression(&code)
                && !["KC_NO", "KC_TRANSPARENT", "KC_TRNS"].contains(&code.as_str()),
            "Choose a key or shortcut for the combo output"
        );
        Ok(())
    }
    pub fn source(&self) -> Result<String> {
        Ok(crate::compiler::generate(self)?.source)
    }
}

fn remap_index(value: &mut Value, mapping: &[Option<usize>]) -> Result<()> {
    let old = value.as_u64().context("Invalid layer reference")? as usize;
    let new =
        mapping.get(old).copied().flatten().with_context(|| {
            format!("This action refers to layer {old}, which would be removed")
        })?;
    *value = json!(new);
    Ok(())
}
fn remap_key_layers(value: &mut Value, mapping: &[Option<usize>]) -> Result<()> {
    match value {
        Value::Object(object) => {
            let overridden = object.contains_key("keyguru");
            if let Some(index) = object.get_mut("layer").filter(|v| !v.is_null()) {
                remap_index(index, mapping)?;
            }
            if let Some(code) = object.get_mut("code")
                && let Some(expression) = code.as_str().filter(|s| s.contains('('))
            {
                *code = json!(remap_expression(expression, mapping)?);
            }
            if let Some(binding) = object.get_mut("keyguru").and_then(Value::as_object_mut) {
                for stage in [
                    "tap",
                    "hold",
                    "double_tap",
                    "tap_hold",
                    "triple_tap",
                    "triple_hold",
                ] {
                    if let Some(expression) = binding.get_mut(stage) {
                        let remapped = remap_expression(
                            expression.as_str().context("Invalid key expression")?,
                            mapping,
                        )?;
                        *expression = json!(remapped);
                    }
                }
            }
            for (field, child) in object.iter_mut() {
                if overridden && field != "keyguru" {
                    // Imported actions beneath a local override are archival and cannot block an edit.
                    let mut archived = child.clone();
                    if remap_key_layers(&mut archived, mapping).is_ok() {
                        *child = archived;
                    }
                } else {
                    remap_key_layers(child, mapping)?;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                remap_key_layers(item, mapping)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn remap_expression(expression: &str, mapping: &[Option<usize>]) -> Result<String> {
    validate_expression(expression, mapping.len())?;
    let bytes = expression.as_bytes();
    let mut result = String::new();
    let mut copied = 0;
    let mut cursor = 0;
    while cursor < bytes.len() {
        let start = cursor;
        while cursor < bytes.len()
            && (bytes[cursor].is_ascii_alphanumeric() || bytes[cursor] == b'_')
        {
            cursor += 1;
        }
        let token = &expression[start..cursor];
        while bytes.get(cursor) == Some(&b' ') {
            cursor += 1;
        }
        if matches!(token, "LT" | "MO" | "TG" | "TO" | "DF" | "OSL" | "TT")
            && bytes.get(cursor) == Some(&b'(')
        {
            cursor += 1;
            let number = cursor;
            while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
                cursor += 1;
            }
            let mut index = json!(expression[number..cursor].parse::<usize>()?);
            remap_index(&mut index, mapping)?;
            result.push_str(&expression[copied..number]);
            result.push_str(&index.to_string());
            copied = cursor;
        }
        if cursor == start {
            cursor += 1;
        }
    }
    result.push_str(&expression[copied..]);
    validate_expression(&result, mapping.iter().flatten().count())?;
    Ok(result)
}

pub(crate) fn import_action(value: &Value, layers: usize) -> Result<String> {
    if value.is_null() {
        return Ok(String::new());
    }
    ensure!(
        value.is_object(),
        "Unsupported Oryx action; assign a local binding"
    );
    if value["macro"].is_object() {
        return Ok(String::new());
    }
    if value["code"].as_str() == Some("RGB") {
        let color = value["color"]
            .as_str()
            .context("Missing RGB color")?
            .trim_start_matches('#');
        ensure!(
            color.len() == 6 && color.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid Oryx RGB color"
        );
        return Ok(format!("KG_RGB_{}", color.to_uppercase()));
    }
    if value["code"].as_str() == Some("OSM") {
        let modifier = value["modifier"]
            .as_str()
            .context("Missing one-shot modifier")?;
        let name = match modifier {
            "leftCtrl" | "MOD_LCTL" => "MOD_LCTL",
            "leftShift" | "MOD_LSFT" => "MOD_LSFT",
            "leftAlt" | "MOD_LALT" => "MOD_LALT",
            "leftGui" | "MOD_LGUI" => "MOD_LGUI",
            "rightCtrl" | "MOD_RCTL" => "MOD_RCTL",
            "rightShift" | "MOD_RSFT" => "MOD_RSFT",
            "rightAlt" | "MOD_RALT" => "MOD_RALT",
            "rightGui" | "MOD_RGUI" => "MOD_RGUI",
            "MOD_MEH" => "MOD_MEH",
            "MOD_HYPR" => "MOD_HYPR",
            _ => bail!("Unknown one-shot modifier"),
        };
        return Ok(format!("OSM({name})"));
    }
    for field in ["modifier", "color"] {
        ensure!(
            value[field].is_null(),
            "Oryx {field} action needs a local binding"
        );
    }
    let mut code = value["code"]
        .as_str()
        .context("Missing action code")?
        .to_owned();
    if code == "RGB_SLD" {
        code = "RGB_MODE_PLAIN".into();
    }
    code = match code.as_str() {
        "MAC_LOCK" => "KG_CONSUMER_019E".into(),
        "KC_MAC_COPY" => "LGUI(KC_C)".into(),
        "KC_MAC_CUT" => "LGUI(KC_X)".into(),
        "KC_MAC_PASTE" => "LGUI(KC_V)".into(),
        "KC_MAC_UNDO" => "LGUI(KC_Z)".into(),
        "MAC_MISSION_CONTROL" => "KC_MISSION_CONTROL".into(),
        "MEH_T" | "MOD_MEH" => "LCTL(LSFT(LALT(KC_NO)))".into(),
        "MOD_HYPR" => "LCTL(LSFT(LALT(LGUI(KC_NO))))".into(),
        _ => code,
    };
    if let Some(layer) = value["layer"].as_u64() {
        ensure!(
            matches!(code.as_str(), "MO" | "TG" | "TO" | "DF" | "OSL" | "TT"),
            "Unsupported layer action"
        );
        code = format!("{code}({layer})");
    }
    if let Some(modifiers) = value["modifiers"].as_object() {
        for (name, enabled) in modifiers {
            if enabled.as_bool() == Some(true) {
                let modifier = match name.as_str() {
                    "leftCtrl" => "LCTL",
                    "leftShift" => "LSFT",
                    "leftAlt" => "LALT",
                    "leftGui" => "LGUI",
                    "rightCtrl" => "RCTL",
                    "rightShift" => "RSFT",
                    "rightAlt" => "RALT",
                    "rightGui" => "RGUI",
                    _ => bail!("Unknown modifier"),
                };
                code = format!("{modifier}({code})");
            }
        }
    }
    validate_expression(&code, layers)?;
    Ok(code)
}

pub fn validate_expression(s: &str, layers: usize) -> Result<()> {
    if s.is_empty() {
        return Ok(());
    }
    ensure!(
        s.len() <= 160
            && s.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b"_(), ".contains(&b)),
        "Use a QMK keycode such as KC_A, LCTL(KC_C), or MO(1)"
    );
    // Parse the complete expression; no C tokens, directives, or unvalidated function calls reach generated source.
    fn parse(s: &[u8], pos: &mut usize, layers: usize) -> Result<()> {
        while s.get(*pos) == Some(&b' ') {
            *pos += 1;
        }
        let start = *pos;
        while s
            .get(*pos)
            .is_some_and(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_')
        {
            *pos += 1;
        }
        ensure!(*pos > start, "Expected a keycode");
        let token = std::str::from_utf8(&s[start..*pos])?;
        while s.get(*pos) == Some(&b' ') {
            *pos += 1;
        }
        if s.get(*pos) == Some(&b'(') {
            ensure!(
                matches!(
                    token,
                    "LCTL"
                        | "LSFT"
                        | "LALT"
                        | "LGUI"
                        | "RCTL"
                        | "RSFT"
                        | "RALT"
                        | "RGUI"
                        | "S"
                        | "C"
                        | "A"
                        | "G"
                        | "MT"
                        | "LT"
                        | "MO"
                        | "TG"
                        | "TO"
                        | "DF"
                        | "OSL"
                        | "OSM"
                        | "TT"
                ),
                "Unsupported QMK expression {token}"
            );
            *pos += 1;
            if matches!(token, "LT" | "MO" | "TG" | "TO" | "DF" | "OSL" | "TT") {
                let start = *pos;
                while s.get(*pos).is_some_and(u8::is_ascii_digit) {
                    *pos += 1;
                }
                let layer = std::str::from_utf8(&s[start..*pos])?.parse::<usize>()?;
                ensure!(layer < layers, "Expression references an unavailable layer");
                ensure!(
                    token != "LT" || layer < 16,
                    "Layer-tap actions can only target layers 0–15"
                );
                if token == "LT" {
                    ensure!(s.get(*pos) == Some(&b','), "LT needs a layer and keycode");
                    *pos += 1;
                    parse(s, pos, layers)?;
                }
            } else {
                parse(s, pos, layers)?;
                if token == "MT" {
                    ensure!(
                        s.get(*pos) == Some(&b','),
                        "MT needs a modifier and keycode"
                    );
                    *pos += 1;
                    parse(s, pos, layers)?;
                }
            }
            while s.get(*pos) == Some(&b' ') {
                *pos += 1;
            }
            ensure!(s.get(*pos) == Some(&b')'), "Unbalanced QMK expression");
            *pos += 1;
        } else {
            ensure!(
                !token.as_bytes()[0].is_ascii_digit(),
                "Expected a named QMK keycode"
            );
        }
        Ok(())
    }
    let mut pos = 0;
    parse(s.as_bytes(), &mut pos, layers)?;
    ensure!(pos == s.len(), "Unexpected content after keycode");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn layer_draft(count: usize) -> Draft {
        Draft {
            model: Model::Voyager, pid: 0x1977,
            layout: serde_json::from_value(json!({"identity":"local/test","title":"Test","layers":(0..count).map(|position| json!({"position":position,"title":format!("Layer {position}"),"keys":vec![json!({"tap":{"code":"KC_A"}});52],"color":format!("#{position:06X}"),"automouse":position==1})).collect::<Vec<_>>()})).unwrap(),
        }
    }
    #[test]
    fn moving_layers_preserves_every_stage_and_imported_metadata() {
        let mut d = layer_draft(3);
        d.layout.layers[0].keys[0] = json!({"tap":{"code":"MO","layer":1},"hold":{"code":"TO","layer":2},"customLabel":"Keep me","glowColor":"#FFAA00","keyguru":{"tap":"LT(1,KC_SPACE)","hold":"LCTL(MO(2))","double_tap":"TG(1)","tap_hold":"TO(2)","triple_tap":"DF(0)","triple_hold":"OSL(1)","macro_labels":{"tap":"Name"}}});
        d.layout.layers[0].keys[1] = json!({"tap":{"code":"LGUI(TT(1))"}});
        d.layout.extra.insert("combos".into(), json!([{"name":"Test","layerIdx":1,"allowedLayerIndices":[0,1,2],"trigger":{"tap":{"code":"KC_B"}}}]));
        d.move_layer(1, 2).unwrap();
        assert_eq!(
            d.layout
                .layers
                .iter()
                .map(|l| l.title.as_deref().unwrap())
                .collect::<Vec<_>>(),
            ["Layer 0", "Layer 2", "Layer 1"]
        );
        let key = &d.layout.layers[0].keys[0];
        assert_eq!(key["tap"]["layer"], 2);
        assert_eq!(key["hold"]["layer"], 1);
        for (field, expected) in [
            ("tap", "LT(2,KC_SPACE)"),
            ("hold", "LCTL(MO(1))"),
            ("double_tap", "TG(2)"),
            ("tap_hold", "TO(1)"),
            ("triple_tap", "DF(0)"),
            ("triple_hold", "OSL(2)"),
        ] {
            assert_eq!(key["keyguru"][field], expected);
        }
        assert_eq!(key["customLabel"], "Keep me");
        assert_eq!(key["glowColor"], "#FFAA00");
        assert_eq!(key["keyguru"]["macro_labels"]["tap"], "Name");
        assert_eq!(d.layout.layers[0].keys[1]["tap"]["code"], "LGUI(TT(2))");
        assert_eq!(d.layout.layers[2].extra["automouse"], true);
        assert_eq!(d.layout.layers[2].extra["color"], "#000001");
        assert_eq!(d.layout.extra["combos"][0]["layerIdx"], 2);
        assert_eq!(
            d.layout.extra["combos"][0]["allowedLayerIndices"],
            json!([0, 2, 1])
        );
        d.move_layer(2, 0).unwrap();
        assert_eq!(d.layout.layers[0].title.as_deref(), Some("Layer 1"));
        d.validate().unwrap();
    }
    #[test]
    fn deleting_middle_layers_remaps_references_and_rejects_dangling_ones_atomically() {
        let mut d = layer_draft(3);
        d.layout.layers[0].keys[0] = json!({"keyguru":{"tap":"MO(2)"}});
        d.layout.extra.insert("combos".into(),json!([{"name":"Owned","layerIdx":1},{"name":"Keep","layerIdx":2,"allowedLayerIndices":[0,2]}]));
        d.remove_layer(1).unwrap();
        assert_eq!(d.layout.layers[1].position, 1);
        assert_eq!(d.layout.layers[0].keys[0]["keyguru"]["tap"], "MO(1)");
        assert_eq!(
            d.layout.extra["combos"],
            json!([{"name":"Keep","layerIdx":1,"allowedLayerIndices":[0,1],"trigger":null}])
        );
        let saved = serde_json::to_value(&d).unwrap();
        assert!(format!("{:#}", d.remove_layer(1).unwrap_err()).contains("Key 1"));
        assert_eq!(serde_json::to_value(&d).unwrap(), saved);
        d.layout.layers[0].keys[0] = json!({"tap":{"code":"KC_A"}});
        d.layout.extra["combos"] =
            json!([{"name":"Activation","layerIdx":0,"allowedLayerIndices":[1]}]);
        assert!(format!("{:#}", d.remove_layer(1).unwrap_err()).contains("Activation"));
        d.layout.extra["combos"] = json!([]);
        d.layout.layers[0].keys[0] =
            json!({"tap":{"code":"MO","layer":1},"keyguru":{"tap":"KC_A"}});
        d.remove_layer(1).unwrap();
        assert_eq!(d.binding(0, 0).unwrap().tap, "KC_A");
        assert!(d.remove_layer(0).is_err());
        assert!(d.move_layer(0, 1).is_err());
    }
    #[test]
    fn moving_a_layer_beyond_layer_taps_encoding_limit_is_atomic() {
        let mut d = layer_draft(17);
        d.layout.layers[0].keys[0] = json!({"keyguru":{"tap":"LT(1,KC_A)"}});
        let saved = serde_json::to_value(&d).unwrap();
        assert!(d.move_layer(1, 16).is_err());
        assert_eq!(serde_json::to_value(&d).unwrap(), saved);
        d = layer_draft(3);
        d.layout.extra.insert(
            "combos".into(),
            json!([{"name":"Invalid import","layerIdx":99}]),
        );
        let saved = serde_json::to_value(&d).unwrap();
        assert!(d.move_layer(1, 2).is_err());
        assert_eq!(serde_json::to_value(&d).unwrap(), saved);
    }
    #[test]
    fn expressions_are_bounded_and_layer_aware() {
        for expression in [
            "KC_A",
            "LCTL(LSFT(KC_C))",
            "LT(1,KC_SPACE)",
            "MT(MOD_LCTL, KC_TAB)",
        ] {
            validate_expression(expression, 3).unwrap();
        }
        for expression in [
            "KC_A;evil()",
            "MO(3)",
            "FOO(KC_A)",
            "KC_A KC_B",
            "LCTL(KC_A",
            "1",
        ] {
            assert!(validate_expression(expression, 3).is_err(), "{expression}");
        }
    }
    #[test]
    fn empty_oryx_keys_inherit_but_explicit_no_action_does_not() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../macos/Tests/Fixtures/voyager.json"))
                .unwrap();
        let mut draft = Draft {
            model: Model::Voyager,
            pid: 0x1977,
            layout: serde_json::from_value(fixture["state"]["layout"].clone()).unwrap(),
        };
        draft.layout.layers[1].keys[24] =
            json!({"tap":null,"hold":null,"doubleTap":null,"tapHold":null});
        assert_eq!(draft.binding(1, 24).unwrap().tap, "KC_TRANSPARENT");
        draft.layout.layers[1].keys[25] = json!({"tap":{"code":"KC_NO"}});
        assert_eq!(draft.binding(1, 25).unwrap().tap, "KC_NO");
        draft
            .set_key(1, 24, Binding::default(), String::new())
            .unwrap();
        assert!(draft.binding(1, 24).unwrap().tap.is_empty());
    }
    #[test]
    fn edit_is_lossless_and_source_uses_qmk_order() {
        let fixture: Value =
            serde_json::from_str(include_str!("../../../macos/Tests/Fixtures/voyager.json"))
                .unwrap();
        let mut draft = Draft {
            model: Model::Voyager,
            pid: 0x1977,
            layout: serde_json::from_value(fixture["state"]["layout"].clone()).unwrap(),
        };
        let before = draft.layout.layers[0].keys[0].clone();
        draft
            .set_key(
                0,
                0,
                Binding {
                    tap: "KC_F24".into(),
                    ..Default::default()
                },
                "Hello".into(),
            )
            .unwrap();
        assert_eq!(draft.layout.layers[0].keys[0]["hold"], before["hold"]);
        assert_eq!(draft.layout.layers[0].keys[0]["customLabel"], "Hello");
        // Explicitly replace imported custom actions for this source-generation check.
        for l in 0..draft.layout.layers.len() {
            for i in 0..52 {
                draft
                    .set_key(
                        l,
                        i,
                        Binding {
                            tap: if i == 26 {
                                "KC_6".into()
                            } else {
                                "KC_A".into()
                            },
                            ..Default::default()
                        },
                        String::new(),
                    )
                    .unwrap();
            }
        }
        let source = draft.source().unwrap();
        assert!(source.contains("LAYOUT(KC_A, KC_A, KC_A, KC_A, KC_A, KC_A, KC_6,"));
    }
}
