use crate::editor::Draft;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Setting {
    pub key: String,
    pub default: Value,
    pub define: String,
    pub min: i64,
    pub max: i64,
    pub kind: String,
    pub scale: i64,
    #[serde(default)]
    pub options: Vec<Effect>,
}
#[derive(Deserialize)]
pub struct Effect {
    pub id: String,
    pub define: String,
}
pub fn catalog() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("settings.json")).expect("settings catalog")
    })
}
pub fn validate(key: &str, value: &Value) -> Result<()> {
    let setting: Setting = serde_json::from_value(
        catalog()
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == key)
            .context("Unknown keyboard setting")?
            .clone(),
    )?;
    if value.is_null() {
        return Ok(());
    }
    if setting.kind == "effects" {
        let values = value
            .as_array()
            .context("Choose a list of lighting effects")?;
        let mut unique = std::collections::BTreeSet::new();
        ensure!(
            values.len() <= setting.options.len(),
            "Too many lighting effects"
        );
        for value in values {
            let id = value.as_str().context("Invalid lighting effect")?;
            ensure!(
                setting.options.iter().any(|o| o.id == id),
                "Unknown lighting effect {id}"
            );
            ensure!(unique.insert(id), "Duplicate lighting effect {id}");
        }
    } else if setting.kind == "number" {
        ensure!(
            value
                .as_i64()
                .is_some_and(|n| (setting.min..=setting.max).contains(&n)),
            "Setting is outside its allowed range"
        );
    } else {
        ensure!(value.is_boolean(), "This setting needs an on/off value");
    }
    Ok(())
}
pub fn enabled(d: &Draft, key: &str) -> bool {
    d.layout.extra.get("config").is_some_and(|c| c[key] == true)
}
pub fn config(d: &Draft) -> Result<String> {
    let mut output = String::from("#pragma once\n#define TAPPING_TERM_PER_KEY\n");
    let settings: Vec<Setting> = serde_json::from_value(catalog().clone())?;
    if let Some(config) = d.layout.extra.get("config").and_then(Value::as_object) {
        for (key, value) in config {
            if value.is_null() || key == "pristine" {
                continue;
            }
            if matches!(key.as_str(), "qmk24" | "qmkCanary") {
                ensure!(
                    value.is_boolean(),
                    "Invalid Oryx firmware generation preference"
                );
                continue; // Local builds already select the firmware25 source tree explicitly.
            }
            // Oryx's language switches only filter its picker; native builds include headers for actual bindings.
            if [
                "belgian",
                "bepo",
                "brazilian",
                "cms",
                "croatian",
                "czech",
                "danish",
                "uk",
                "estonian",
                "french",
                "frenchca",
                "german",
                "hungarian",
                "icelandic",
                "italian",
                "japanese",
                "kazakh",
                "korean",
                "lithuanian",
                "nordic",
                "norwegian",
                "polish",
                "portuguese",
                "portugueseOsx",
                "romanian",
                "russian",
                "slovak",
                "slovenian",
                "spanish",
                "spanishla",
                "swedish",
                "swissFrench",
                "swissGerman",
                "turkish",
                "ukranian",
                "usint",
            ]
            .contains(&key.as_str())
            {
                ensure!(
                    value.is_boolean(),
                    "Invalid international picker preference"
                );
                continue;
            }
            let Some(s) = settings.iter().find(|s| &s.key == key) else {
                // Locale toggles only filter Oryx's picker; generated source includes the header needed by each actual keycode.
                if value == false {
                    continue;
                }
                anyhow::bail!(
                    "Keyboard setting ‘{key}’ is preserved but not supported by local builds yet"
                );
            };
            validate(key, value)?;
            if s.kind == "effects" {
                for id in value.as_array().unwrap() {
                    let effect = s.options.iter().find(|o| id == &o.id).unwrap();
                    output.push_str(&format!("#undef {}\n", effect.define));
                }
            }
            if s.define.is_empty() {
                continue;
            }
            if s.kind == "number" {
                let n = value.as_i64().unwrap() * s.scale;
                if key == "flowTap" && n == 0 {
                    continue;
                }
                output.push_str(&format!("#undef {}\n#define {} {n}\n", s.define, s.define));
            } else {
                let enabled = value.as_bool().unwrap() ^ (s.kind == "inverted_flag");
                output.push_str(&format!("#undef {}\n", s.define));
                if enabled {
                    output.push_str(&format!("#define {}\n", s.define));
                }
            }
        }
    }
    if enabled(d, "tappingForceHold") {
        output.push_str("#define QUICK_TAP_TERM 0\n");
    }
    if enabled(d, "lowPollingRate") {
        output.push_str("#define USB_POLLING_INTERVAL_MS 10\n");
    }
    if enabled(d, "disableNKRO") {
        output.push_str("#undef FORCE_NKRO\n");
    }
    if enabled(d, "tapCodeDelay") {
        output.push_str("#undef TAP_CODE_DELAY\n#define TAP_CODE_DELAY 10\n");
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    #[test]
    fn lighting_effects_are_validated_and_change_generated_firmware() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../macos/Tests/Fixtures/voyager.json"))
                .unwrap();
        let mut draft: crate::editor::Draft =
            serde_json::from_value(fixture["draft"]["document"].clone()).unwrap();
        assert!(
            super::validate(
                "disabledAnimations",
                &json!(["breathing", "reactiveSplash"])
            )
            .is_ok()
        );
        for invalid in [
            json!(true),
            json!(["INJECT"]),
            json!(["breathing", "breathing"]),
            json!([10]),
        ] {
            assert!(super::validate("disabledAnimations", &invalid).is_err());
        }
        draft.layout.extra.insert("config".into(),json!({"disabledAnimations":["breathing","reactiveSplash"],"tapCodeDelay":true,"stenography":true,"geminipr":true,"russian":true}));
        let generated = crate::compiler::generate(&draft).unwrap();
        assert!(
            generated
                .config
                .contains("#undef ENABLE_RGB_MATRIX_BREATHING\n")
        );
        assert!(
            generated
                .config
                .contains("#undef ENABLE_RGB_MATRIX_SPLASH\n")
        );
        assert!(generated.config.contains("#define TAP_CODE_DELAY 10\n"));
        assert!(generated.rules.contains("STENO_ENABLE = yes\n"));
        assert!(generated.rules.contains("KEYBOARD_SHARED_EP = yes\n"));
        assert!(generated.rules.contains("STENO_PROTOCOL = geminipr\n"));
        assert!(crate::compiler::unavailable_reason("QK_STENO_BOLT", Some(&draft)).is_none());
        draft.layout.extra["config"]["stenography"] = json!(false);
        assert!(
            crate::compiler::unavailable_reason("QK_STENO_BOLT", Some(&draft))
                .unwrap()
                .contains("Stenography")
        );
        let options = super::catalog()
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["key"] == "disabledAnimations")
            .unwrap()["options"]
            .as_array()
            .unwrap();
        assert_eq!(options.len(), 48);
    }
    #[test]
    fn settings_reject_invalid_types_and_ranges() {
        assert!(super::validate("tappingTerm", &serde_json::json!(280)).is_ok());
        for value in [
            serde_json::json!("280"),
            serde_json::json!(-1),
            serde_json::json!(65536),
        ] {
            assert!(super::validate("tappingTerm", &value).is_err());
        }
        assert!(super::validate("permissiveHold", &serde_json::json!(true)).is_ok());
        assert!(super::validate("INJECT", &serde_json::json!(true)).is_err());
    }
}
