use crate::{
    editor::{Binding, Draft, validate_expression},
    layout,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub struct Upload {
    pub layers: Vec<Value>,
    pub config: Value,
    pub combos: Value,
    pub navigators: Value,
}

pub fn export(draft: &Draft, macro_acknowledged: bool) -> Result<Upload> {
    draft.validate()?;
    let mut layers = Vec::new();
    for (position, layer) in draft.layout.layers.iter().enumerate() {
        let mut keys = Vec::new();
        for (index, key) in layer.keys.iter().enumerate() {
            ensure!(
                key["keyguru"]["tapping_term"].is_null()
                    || crate::settings::enabled(draft, "perKeyTappingTerm"),
                "{} · Key {}: enable per-key tapping term in Settings before building this key’s custom timing with Oryx.",
                layer.title.as_deref().unwrap_or("Layer"),
                index + 1
            );
            let key = export_key(key, draft.layout.layers.len(), macro_acknowledged).map_err(
                |error| {
                    anyhow::anyhow!(
                        "{} · Key {}: {error:#}",
                        layer.title.as_deref().unwrap_or("Layer"),
                        index + 1
                    )
                },
            )?;
            keys.push(key);
        }
        layers.push(json!({"position":position,"title":layer.title,"keys":keys,"color":layer.extra.get("color"),"automouse":layer.extra.get("automouse").and_then(Value::as_bool).unwrap_or(false),"builtIn":layer.extra.get("builtIn")}));
    }
    let mut combos = draft
        .layout
        .extra
        .get("combos")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(json!([]));
    for combo in combos.as_array_mut().context("Invalid saved combos")? {
        if let Some(trigger) = combo.get_mut("trigger") {
            *trigger = export_key(trigger, draft.layout.layers.len(), macro_acknowledged)?;
            // Legacy editor history and tour annotations are outside the current trigger model.
            for field in ["about", "aboutPosition", "history"] {
                trigger.as_object_mut().unwrap().remove(field);
            }
            for stage in ["tap", "hold", "doubleTap", "tapHold"] {
                if let Some(action) = trigger.get_mut(stage).filter(|v| !v.is_null())
                    && action.get("macro").is_none_or(Value::is_null)
                {
                    let code = crate::editor::import_action(action, draft.layout.layers.len())?;
                    *action = export_action(&code, draft.layout.layers.len())?;
                }
            }
        }
    }
    let mut config = draft
        .layout
        .extra
        .get("config")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(json!({}));
    if draft.model == crate::protocol::Model::WirelessVoyager {
        config
            .as_object_mut()
            .context("Invalid keyboard configuration")?
            .insert("qmk24".into(), json!(true));
    }
    Ok(Upload {
        layers,
        config,
        combos,
        navigators: draft
            .layout
            .extra
            .get("navigators")
            .cloned()
            .unwrap_or(json!({})),
    })
}

fn export_key(raw: &Value, layers: usize, macro_acknowledged: bool) -> Result<Value> {
    let mut key = raw.clone();
    let fields = key.as_object_mut().context("Invalid key")?;
    for name in [
        "customLabel",
        "glowColor",
        "tap",
        "hold",
        "doubleTap",
        "tapHold",
        "icon",
        "emoji",
    ] {
        fields.entry(name).or_insert(Value::Null);
    }
    for stage in ["tap", "hold", "doubleTap", "tapHold"] {
        complete_action(fields.get_mut(stage).unwrap())?;
    }
    let Some(local) = key
        .as_object_mut()
        .context("Invalid key")?
        .remove("keyguru")
    else {
        return Ok(key);
    };
    let binding: Binding = serde_json::from_value(local)?;
    binding.validate(layers)?;
    ensure!(
        binding.triple_tap.is_empty()
            && binding.triple_hold.is_empty()
            && !binding.macros.contains_key("triple_tap")
            && !binding.macros.contains_key("triple_hold"),
        "Oryx does not support triple-action keys. Keep this definition locally or remove its triple actions before a cloud build."
    );
    ensure!(
        binding.behavior != "tap_dance",
        "Oryx chooses tap-dance behavior automatically. Set this key’s behavior to Automatic before a cloud build."
    );
    if !binding.macros.is_empty() {
        ensure!(
            binding.macros.len() == 1
                && binding.macros.contains_key("tap")
                && binding.stages().iter().skip(1).all(|s| s.is_empty()),
            "Oryx macros must be the sole tap action on a key."
        );
        let steps = &binding.macros["tap"];
        ensure!(steps.len() <= 24, "Oryx macros support at most 24 steps.");
        ensure!(
            steps.len() <= 5 || macro_acknowledged,
            "Enable longer macros in your Oryx account on the website before building this macro."
        );
        let keys = steps
            .iter()
            .map(|step| {
                let mut action = export_action(&step.code, layers)?;
                action["delay"] = json!(step.delay);
                Ok(action)
            })
            .collect::<Result<Vec<_>>>()?;
        key["tap"] = export_action("KC_TRANSPARENT", layers)?;
        key["tap"]["macro"] = json!({"name":binding.macro_labels.get("tap"),"keys":keys,"endEnter":false,"applyAlt":false});
    } else {
        key["tap"] = export_action(&binding.tap, layers)?;
    }
    for (stage, code) in [
        ("hold", &binding.hold),
        ("doubleTap", &binding.double_tap),
        ("tapHold", &binding.tap_hold),
    ] {
        key[stage] = export_action(code, layers)?;
    }
    key["tappingTerm"] = json!(binding.tapping_term);
    if binding.macros.is_empty() && binding.stages().iter().all(|s| s.is_empty()) {
        key["tap"] = export_action("KC_NO", layers)?;
    }
    Ok(key)
}

fn export_action(expression: &str, layers: usize) -> Result<Value> {
    if expression.is_empty() {
        return Ok(Value::Null);
    }
    validate_expression(expression, layers)?;
    let mut code = expression.trim();
    let mut modifiers = BTreeMap::new();
    while let Some((name, rest)) = code.split_once('(') {
        let modifier = match name.trim() {
            "LCTL" | "C" => "leftCtrl",
            "LSFT" | "S" => "leftShift",
            "LALT" | "A" => "leftAlt",
            "LGUI" | "G" => "leftGui",
            "RCTL" => "rightCtrl",
            "RSFT" => "rightShift",
            "RALT" => "rightAlt",
            "RGUI" => "rightGui",
            _ => break,
        };
        modifiers.insert(modifier, true);
        code = rest
            .strip_suffix(')')
            .context("Unbalanced modifier")?
            .trim();
    }
    let mut action = if let Some((name, rest)) = code.split_once('(') {
        let argument = rest.strip_suffix(')').context("Unbalanced action")?;
        if ["MO", "TG", "TO", "DF", "OSL", "TT"].contains(&name.trim()) {
            json!({"code":name.trim(),"layer":argument.parse::<usize>()?})
        } else if name.trim() == "OSM" {
            let modifier = match argument {
                "MOD_LCTL" => "leftCtrl",
                "MOD_LSFT" => "leftShift",
                "MOD_LALT" => "leftAlt",
                "MOD_LGUI" => "leftGui",
                "MOD_RCTL" => "rightCtrl",
                "MOD_RSFT" => "rightShift",
                "MOD_RALT" => "rightAlt",
                "MOD_RGUI" => "rightGui",
                "MOD_MEH" => "MOD_MEH",
                "MOD_HYPR" => "MOD_HYPR",
                _ => bail!("Unsupported Oryx one-shot modifier"),
            };
            ensure!(
                modifiers.is_empty(),
                "Oryx cannot preserve this modified one-shot action"
            );
            json!({"code":"OSM","modifier":modifier})
        } else {
            bail!(
                "Oryx cannot represent {code} as one action. Use separate tap and hold actions in the editor."
            )
        }
    } else if let Some(color) = code.strip_prefix("KG_RGB_") {
        crate::compiler::parse_color(color)?;
        json!({"code":"RGB","color":format!("#{color}")})
    } else {
        json!({"code":if code=="KG_CONSUMER_019E" {"MAC_LOCK"}else{code}})
    };
    if !modifiers.is_empty() {
        action["modifiers"] = json!(modifiers);
    }
    complete_action(&mut action)?;
    Ok(action)
}
fn complete_action(action: &mut Value) -> Result<()> {
    if action.is_null() {
        return Ok(());
    }
    let fields = action.as_object_mut().context("Invalid Oryx action")?;
    for name in [
        "color",
        "layer",
        "macro",
        "modifier",
        "modifiers",
        "description",
    ] {
        fields.entry(name).or_insert(Value::Null);
    }
    Ok(())
}

struct Api {
    client: reqwest::blocking::Client,
    token: String,
    origin: String,
}
impl Api {
    fn request(&self, query: &str, variables: Value) -> Result<Value> {
        let operation = query
            .split_once('{')
            .map(|(_, body)| {
                body.trim()
                    .split(['(', '{', ' '])
                    .next()
                    .unwrap_or("request")
            })
            .unwrap_or("request");
        let deadline = Instant::now()
            + Duration::from_secs(if operation == "compileRevision" {
                180
            } else {
                20
            });
        let retry_safe = operation.starts_with("update")
            || matches!(operation, "layout" | "currentUser" | "compileRevision")
            || operation == "upsertCombo" && variables["comboIdx"].is_number();
        let mut retries = 0;
        let response = loop {
            let response = self
                .client
                .post(format!("{}/graphql", self.origin))
                .timeout(deadline.saturating_duration_since(Instant::now()))
                .bearer_auth(&self.token)
                .json(&json!({"query":query,"variables":variables}))
                .send()
                .with_context(|| format!("Oryx {operation}"))?;
            let delay = Duration::from_secs(1 << retries);
            if retry_safe
                && retries < 3
                && matches!(response.status().as_u16(), 429 | 502 | 503 | 504)
                && deadline.saturating_duration_since(Instant::now()) > delay
            {
                std::thread::sleep(delay);
                retries += 1;
                continue;
            }
            break response;
        };
        let status = response.status();
        let mut bytes = Vec::new();
        response.take(4_000_001).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 4_000_000, "Oryx response is too large");
        let value: Value = serde_json::from_slice(&bytes).with_context(|| {
            let detail = String::from_utf8_lossy(&bytes).replace(&self.token, "[redacted]");
            format!(
                "Oryx {operation}: HTTP {status}: {}",
                detail.chars().take(240).collect::<String>()
            )
        })?;
        if let Some(errors) = value["errors"].as_array().filter(|e| !e.is_empty()) {
            bail!(
                "Oryx {operation}: {}",
                errors
                    .iter()
                    .filter_map(|e| e["message"].as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
                    .replace(&self.token, "[redacted]")
            );
        }
        ensure!(status.is_success(), "Oryx {operation}: HTTP {status}");
        ensure!(value["data"].is_object(), "Oryx returned no data");
        Ok(value["data"].clone())
    }
}

fn hash(value: &Value) -> Result<String> {
    let id = value.as_str().context("Oryx returned no identifier")?;
    ensure!(
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)),
        "Invalid Oryx identifier"
    );
    Ok(id.into())
}

const LAYOUT_QUERY: &str = "query($id:String!,$geometry:String){layout(hashId:$id,revisionId:\"latest\",geometry:$geometry){hashId privacy revision{hashId md5 layers{hashId position builtIn} combos{name}}}}";

pub struct BuiltFirmware {
    pub path: PathBuf,
    pub revision: String,
    pub layout_id: String,
}

pub fn build(
    draft: &Draft,
    token: String,
    directory: &Path,
    progress: impl FnMut(&str, &str) -> Result<()>,
) -> Result<BuiltFirmware> {
    ensure!(
        !token.is_empty() && token.len() < 16000,
        "Connect your Oryx account first"
    );
    let api = Api {
        client: reqwest::blocking::Client::builder()
            .user_agent("KeyGuru/0.1")
            .timeout(Duration::from_secs(180))
            .build()?,
        token,
        origin: "https://oryx.zsa.io".into(),
    };
    build_with_api(draft, directory, progress, &api)
}

fn save_uploads(directory: &Path, uploads: &[Value]) -> Result<()> {
    std::fs::create_dir_all(directory)?;
    let path = directory.join("oryx-upload.json");
    std::fs::write(
        path.with_extension("pending"),
        serde_json::to_vec(&json!({"uploads":uploads}))?,
    )?;
    std::fs::rename(path.with_extension("pending"), path)?;
    Ok(())
}

fn build_with_api(
    draft: &Draft,
    directory: &Path,
    mut progress: impl FnMut(&str, &str) -> Result<()>,
    api: &Api,
) -> Result<BuiltFirmware> {
    ensure!(
        layout::identity(&draft.layout.identity).is_some(),
        "This draft has no valid layout ID; import the layout again before syncing"
    );
    progress("uploading", "Checking your Oryx account")?;
    let user = api.request(
        "{currentUser{name needs2fa ackMacroRisks} myLayouts{hashId geometry}}",
        json!({}),
    )?;
    ensure!(
        user["currentUser"]["name"].is_string() && user["currentUser"]["needs2fa"] != true,
        "Connect your Oryx account and complete verification first"
    );
    let owned = user["myLayouts"]
        .as_array()
        .context("Oryx did not return your layouts; no layout was changed")?;
    let upload = export(draft, user["currentUser"]["ackMacroRisks"] == true)?;
    let geometry = draft.model.geometry(draft.pid);
    let seed = api.request(LAYOUT_QUERY, json!({"id":"default","geometry":geometry}))?;
    let default_id = hash(&seed["layout"]["hashId"])?;
    let seed_revision = hash(&seed["layout"]["revision"]["hashId"])?;
    // Copy only public defaults: private draft data is uploaded after privacy is verified.
    ensure!(
        seed["layout"]["privacy"] == false,
        "Oryx’s default layout could not be verified as public"
    );
    let mut seed_layers = seed["layout"]["revision"]["layers"]
        .as_array()
        .context("Oryx returned no layers")?
        .clone();
    seed_layers.sort_by_key(|l| l["position"].as_u64().unwrap_or(u64::MAX));
    for (index, layer) in seed_layers
        .iter()
        .enumerate()
        .filter(|(_, l)| !l["builtIn"].is_null())
    {
        ensure!(
            upload
                .layers
                .get(index)
                .is_some_and(|local| local["builtIn"] == layer["builtIn"]),
            "This keyboard has built-in Oryx layers. Import its current Oryx layout again before building so their roles can be preserved."
        );
    }
    let cache_path = directory.join("oryx-upload.json");
    let cached = match std::fs::File::open(&cache_path) {
        Ok(file) => serde_json::from_reader::<_, Value>(file.take(4_000_001))
            .context("Cannot read saved Oryx layout IDs; refusing to create a duplicate")?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({"uploads":[]}),
        Err(error) => return Err(error).context("Cannot read saved Oryx layout IDs"),
    };
    let mut uploads = if let Some(uploads) = cached["uploads"].as_array() {
        uploads.clone()
    } else {
        // Migrate the original single-copy cache without tying its ID to mutable key definitions.
        let old: Draft = serde_json::from_value(cached["draft"].clone())
            .context("Invalid saved Oryx layout IDs; refusing to create a duplicate")?;
        vec![
            json!({"source":[cached["user"],old.model,old.pid,old.layout.identity],"layout_id":hash(&cached["layout_id"])?}),
        ]
    };
    for entry in &uploads {
        ensure!(
            entry["source"].as_array().is_some_and(|s| s.len() == 4),
            "Invalid saved Oryx layout IDs; refusing to create a duplicate"
        );
        hash(&entry["layout_id"])?;
    }
    let source = json!([
        user["currentUser"]["name"],
        draft.model,
        draft.pid,
        draft.layout.identity
    ]);
    let original = if let Some(id) = draft.layout.extra.get("oryxLayoutId") {
        Some(hash(id)?)
    } else {
        layout::identity(&draft.layout.identity).map(|(id, _)| id.to_owned())
    };
    if let (Some(original), Some((identity, _))) =
        (original.as_ref(), layout::identity(&draft.layout.identity))
    {
        ensure!(
            identity == "local"
                || identity == original
                || identity == "default" && original == &default_id,
            "The draft's Oryx layout IDs disagree; import the layout again before syncing"
        );
    }
    let original =
        original.filter(|id| !matches!(id.as_str(), "local" | "default") && id != &default_id);
    let saved = uploads.iter().find(|entry| entry["source"] == source);
    let target = original
        .clone()
        .or(saved.map(|s| hash(&s["layout_id"])).transpose()?);
    let layout_id = if let Some(id) = target {
        ensure!(
            owned
                .iter()
                .any(|layout| layout["hashId"] == id && layout["geometry"] == geometry),
            "This Oryx layout is not owned by the connected account for this keyboard. For a wired-to-wireless migration, use Oryx’s Migrate to Wireless once, then import that layout. No duplicate was created."
        );
        progress("uploading", "Syncing your existing Oryx layout")?;
        id
    } else {
        progress("uploading", "Creating your Oryx layout")?;
        let created = api.request(
        "mutation($id:String!,$parent:String!,$geometry:String!,$alternate:Boolean){createLayout(title:\"KeyGuru build\",revisionHashId:$id,parentHashId:$parent,geometry:$geometry,mcuAlternate:$alternate){hashId}}",
        json!({"id":seed_revision,"parent":default_id,"geometry":geometry,"alternate":matches!((draft.model,draft.pid),(crate::protocol::Model::Moonlander,0x1972))}),
        )?;
        let id = hash(&created["createLayout"]["hashId"])?;
        uploads.push(json!({"source":source,"layout_id":id}));
        // Persist immediately so a failed privacy check or upload retries the same layout.
        save_uploads(directory, &uploads)?;
        id
    };
    if original.is_none() {
        api.request(
            "mutation($id:String!){updateLayoutPrivacy(hashId:$id,privacy:true){hashId}}",
            json!({"id":layout_id}),
        )?;
    }
    let current = api.request(LAYOUT_QUERY, json!({"id":layout_id,"geometry":geometry}))?;
    ensure!(
        original.is_some() || current["layout"]["privacy"] == true,
        "Oryx did not confirm a private layout. Your draft has not been uploaded."
    );
    ensure!(
        current["layout"]["hashId"] == layout_id,
        "Oryx returned a different layout; nothing was uploaded"
    );
    save_uploads(directory, &uploads)?;
    let mut copy = current;
    let mut revision = hash(&copy["layout"]["revision"]["hashId"])?;
    // Compiled firmware pins a revision; an uncompiled revision is already editable.
    if !copy["layout"]["revision"]["md5"].is_null() {
        ensure!(
            copy["layout"]["revision"]["md5"].is_string(),
            "Oryx returned an invalid revision build marker"
        );
        progress("uploading", "Preparing a new layout revision")?;
        let forked = api.request(
            "mutation($id:String!){forkRevision(hashId:$id){hashId}}",
            json!({"id":revision}),
        )?;
        revision = hash(&forked["forkRevision"]["hashId"])?;
        copy = api.request(LAYOUT_QUERY, json!({"id":layout_id,"geometry":geometry}))?;
        ensure!(
            copy["layout"]["hashId"] == layout_id
                && copy["layout"]["revision"]["hashId"] == revision,
            "Oryx returned a different layout revision; nothing was uploaded"
        );
    }
    api.request(
        "mutation($id:String!,$title:String!){updateLayoutTitle(hashId:$id,title:$title){hashId}}",
        json!({"id":layout_id,"title":draft.layout.title}),
    )?;
    api.request("mutation($id:String!,$title:String!){updateRevisionTitle(hashId:$id,title:$title){hashId}}",json!({"id":revision,"title":draft.layout.title}))?;
    let mut layers = copy["layout"]["revision"]["layers"]
        .as_array()
        .context("Oryx returned no layers")?
        .clone();
    let empty_keys = vec![
        json!({"customLabel":null,"glowColor":null,"tap":null,"hold":null,"doubleTap":null,"tapHold":null,"icon":null,"emoji":null});
        layout::geometry(draft.model).len()
    ];
    layers.sort_by_key(|l| l["position"].as_u64().unwrap_or(u64::MAX));
    let remote_combos = &copy["layout"]["revision"]["combos"];
    ensure!(
        remote_combos.is_null() || remote_combos.is_array(),
        "Oryx returned invalid combos"
    );
    let existing_combos = remote_combos.as_array().map_or(0, Vec::len);
    // Clear default bindings before deleting excess layers, so inherited references cannot block deletion.
    for layer in &layers {
        api.request(
            "mutation($id:String!,$keys:Json){updateLayer(hashId:$id,newKeys:$keys){hashId}}",
            json!({"id":hash(&layer["hashId"])?,"keys":empty_keys}),
        )?;
    }
    // Create every destination before uploading bindings that may refer to later layers.
    while layers.len() < upload.layers.len() {
        progress("uploading", "Preparing layer structure")?;
        let index = layers.len();
        let created = api.request("mutation($id:String!,$keys:Json!,$position:Int!,$title:String){createLayer(revisionHashId:$id,newKeys:$keys,position:$position,title:$title){hashId}}",json!({"id":revision,"keys":empty_keys,"position":index,"title":upload.layers[index]["title"]}))?;
        layers.push(json!({"hashId":hash(&created["createLayer"]["hashId"])?}));
    }
    for (index, local) in upload.layers.iter().enumerate() {
        progress(
            "uploading",
            &format!("Uploading layer {} of {}", index + 1, upload.layers.len()),
        )?;
        let id = hash(&layers[index]["hashId"])?;
        api.request("mutation($id:String!,$keys:Json,$position:Int,$title:String){updateLayer(hashId:$id,newKeys:$keys,position:$position,title:$title){hashId}}",json!({"id":id,"keys":local["keys"],"position":index,"title":local["title"]}))?;
        api.request("mutation($id:String!,$color:String){updateLayerColor(hashId:$id,color:$color){hashId}}",json!({"id":id,"color":local["color"]}))?;
        api.request("mutation($id:String!,$position:Int!){updateRevisionAutomouse(revisionHash:$id,layerPosition:$position,automouse:false){status}}",json!({"id":revision,"position":index}))?;
    }
    if let Some(layer) = upload.layers.iter().find(|l| l["automouse"] == true) {
        api.request("mutation($id:String!,$position:Int!){updateRevisionAutomouse(revisionHash:$id,layerPosition:$position,automouse:true){status}}",json!({"id":revision,"position":layer["position"]}))?;
    }
    api.request("mutation($id:String!,$config:Json!){updateRevisionConfig(hashId:$id,config:$config){hashId}}",json!({"id":revision,"config":upload.config}))?;
    api.request("mutation($id:String!,$navigators:Json){updateNavigators(revisionHash:$id,navigators:$navigators){navigators}}",json!({"id":revision,"navigators":upload.navigators}))?;
    if let Some(swatch) = draft.layout.extra.get("swatch") {
        api.request("mutation($id:String!,$swatch:Json!){updateRevisionSwatch(hashId:$id,swatch:$swatch){hashId}}",json!({"id":revision,"swatch":swatch}))?;
    }
    for index in (upload.combos.as_array().unwrap().len()..existing_combos).rev() {
        api.request("mutation($id:String!,$index:Int!){deleteCombo(revisionHashId:$id,comboIdx:$index){comboIdx}}",json!({"id":revision,"index":index}))?;
    }
    for (index, combo) in upload.combos.as_array().unwrap().iter().enumerate() {
        progress(
            "uploading",
            &format!(
                "Uploading combo {} of {}",
                index + 1,
                upload.combos.as_array().unwrap().len()
            ),
        )?;
        let query = "mutation($revisionHashId:String!,$comboIdx:Int,$name:String!,$layerIdx:Int!,$keyIndices:[Int!]!,$trigger:Json!,$allowedLayerIndices:[Int!]){upsertCombo(revisionHashId:$revisionHashId,comboIdx:$comboIdx,name:$name,layerIdx:$layerIdx,keyIndices:$keyIndices,trigger:$trigger,allowedLayerIndices:$allowedLayerIndices){comboIdx}}";
        let mut variables = json!({"revisionHashId":revision,"comboIdx":(index<existing_combos).then_some(index),"name":combo["name"],"layerIdx":combo["layerIdx"],"keyIndices":combo["keyIndices"],"trigger":combo["trigger"],"allowedLayerIndices":combo["allowedLayerIndices"]});
        if let Err(error) = api.request(query, variables.clone()) {
            if index < existing_combos {
                return Err(error).with_context(|| format!("Combo {}", index + 1));
            }
            // An append may have committed before a failed response; read back before retrying by index.
            let current = api.request(LAYOUT_QUERY, json!({"id":layout_id,"geometry":geometry}))?;
            if current["layout"]["revision"]["hashId"] != revision
                || current["layout"]["revision"]["combos"].get(index).is_none()
            {
                return Err(error).with_context(|| format!("Combo {}", index + 1));
            }
            variables["comboIdx"] = json!(index);
            api.request(query, variables)
                .with_context(|| format!("Combo {}", index + 1))?;
        }
    }
    for layer in layers.iter().skip(upload.layers.len()).rev() {
        progress("uploading", "Finishing layer structure")?;
        api.request(
            "mutation($id:String!){deleteLayer(hashId:$id){hashId}}",
            json!({"id":hash(&layer["hashId"]) ?}),
        )?;
    }
    progress("compiling", "Oryx is compiling your firmware")?;
    let compiled = api.request(
        "mutation($id:String!){compileRevision(hashId:$id){md5 altMd5 buildErrorLog}}",
        json!({"id":revision}),
    )?;
    let result = &compiled["compileRevision"];
    if !result["buildErrorLog"].is_null() {
        bail!(
            "Oryx build failed: {}",
            result["buildErrorLog"]
                .as_str()
                .unwrap_or("No build log supplied")
        );
    }
    ensure!(
        result["md5"].is_string(),
        "Oryx did not return a completed firmware build"
    );
    progress("downloading", "Downloading and checking your firmware")?;
    let alternate = draft.model == crate::protocol::Model::Moonlander && draft.pid == 0x1972;
    if alternate {
        ensure!(
            result["altMd5"].is_string(),
            "Oryx did not produce firmware for this hardware revision"
        );
    }
    let url = format!(
        "{}/firmware/{revision}{}",
        api.origin,
        if alternate { "?alt=true" } else { "" }
    );
    let response = api
        .client
        .get(url)
        .bearer_auth(&api.token)
        .timeout(Duration::from_secs(30))
        .send()?
        .error_for_status()?;
    let mut bytes = Vec::new();
    response.take(2_000_001).read_to_end(&mut bytes)?;
    ensure!(
        !bytes.is_empty() && bytes.len() <= 2_000_000,
        "Invalid firmware download size"
    );
    let expected = result[if alternate { "altMd5" } else { "md5" }]
        .as_str()
        .context("Oryx returned no firmware checksum")?;
    ensure!(
        format!("{:x}", md5::compute(&bytes)).eq_ignore_ascii_case(expected),
        "Downloaded firmware does not match Oryx’s checksum. Build again before flashing."
    );
    #[cfg(feature = "flashing")]
    crate::firmware::validate_target(
        &zapp_core::firmware::load_firmware_from_bytes(&bytes)?,
        draft.model,
        draft.pid,
    )?;
    let output = directory.join("builds").join(format!("oryx_{revision}"));
    std::fs::create_dir_all(&output)?;
    let extension = if bytes.first() == Some(&b':') {
        "hex"
    } else {
        "bin"
    };
    let path = output.join(format!("firmware.{extension}"));
    std::fs::write(&path, bytes)?;
    let mut archived = draft.clone();
    archived.layout.identity = format!("{layout_id}/{revision}");
    archived
        .layout
        .extra
        .insert("oryxLayoutId".into(), json!(layout_id));
    std::fs::write(output.join("layout.json"), serde_json::to_vec(&archived)?)?;
    Ok(BuiltFirmware {
        path,
        revision,
        layout_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
        thread,
    };
    fn draft() -> Draft {
        let mut draft:Draft = serde_json::from_value(json!({"model":"voyager","pid":0x1977,"layout":{"title":"Private local title","identity":"local/draft","config":{"perKeyTappingTerm":true},"layers":[{"position":0,"title":"Base","keys":vec![json!({"tap":{"code":"KC_A"}});52]},{"position":1,"title":"Other","keys":vec![json!({"tap":{"code":"KC_TRANSPARENT"}});52]}]}})).unwrap();
        draft.layout.extra.insert("combos".into(),json!([{"name":"Escape","layerIdx":0,"keyIndices":[0,1],"allowedLayerIndices":null,"trigger":{"tap":{"code":"KC_ESCAPE"},"history":[],"about":null,"aboutPosition":null}}]));
        draft
    }
    fn firmware() -> Vec<u8> {
        let mut image = vec![0xAA; 32];
        image.extend_from_slice(&[
            0, 0, 0x91, 0x07, 0x97, 0x32, 0, 0, b'U', b'F', b'D', 16, 0, 0, 0, 0,
        ]);
        image
    }
    #[test]
    fn export_preserves_keys_and_rejects_unrepresentable_definitions() {
        let mut d = draft();
        d.layout.layers[0].keys[0] = json!({"customLabel":"Hello 👋","glowColor":"#FFAA00","lockGlowColor":true,"keyguru":{"tap":"LGUI(LSFT(KC_A))","hold":"MO(1)","double_tap":"KG_RGB_FFAE64","tap_hold":"OSM(MOD_LCTL)","tapping_term":280}});
        let upload = export(&d, true).unwrap();
        let key = &upload.layers[0]["keys"][0];
        assert!(upload.combos[0]["allowedLayerIndices"].is_null());
        assert!(upload.combos[0]["trigger"].get("history").is_none());
        assert!(
            d.layout.extra["combos"][0]["trigger"]
                .get("history")
                .is_some()
        );
        assert_eq!(key["tap"]["code"], "KC_A");
        assert_eq!(
            key["tap"]["modifiers"],
            json!({"leftGui":true,"leftShift":true})
        );
        assert_eq!(key["hold"]["code"], "MO");
        assert_eq!(key["hold"]["layer"], 1);
        assert_eq!(key["doubleTap"]["color"], "#FFAE64");
        assert!(key["tap"].as_object().unwrap().contains_key("macro"));
        assert_eq!(key["tappingTerm"], 280);
        assert_eq!(key["customLabel"], "Hello 👋");
        assert_eq!(key["lockGlowColor"], true);
        assert!(key.get("keyguru").is_none());
        d.layout.layers[0].keys[0]["keyguru"]["triple_tap"] = json!("KC_C");
        assert!(format!("{:#}", export(&d, true).err().unwrap()).contains("triple"));
        d.layout.layers[0].keys[0] = json!({"keyguru":{}});
        assert_eq!(
            export(&d, true).unwrap().layers[0]["keys"][0]["tap"]["code"],
            "KC_NO"
        );
        d.layout.layers[0].keys[0] = json!({"keyguru":{"tap":"KC_TRANSPARENT"}});
        assert_eq!(
            export(&d, true).unwrap().layers[0]["keys"][0]["tap"]["code"],
            "KC_TRANSPARENT"
        );
        d.layout.layers[0].keys[0] = json!({"keyguru":{"macros":{"tap":vec![json!({"code":"KC_A","delay":100});6]},"macro_labels":{"tap":"Greeting"}}});
        assert!(export(&d, false).is_err());
        assert_eq!(
            export(&d, true).unwrap().layers[0]["keys"][0]["tap"]["macro"]["name"],
            "Greeting"
        );
        d.layout.layers[0].keys[0]["keyguru"]["macros"]["tap"] =
            json!(vec![json!({"code":"KC_A","delay":100}); 25]);
        assert!(export(&d, true).is_err());
    }
    fn server(
        private: bool,
        corrupt: bool,
    ) -> (String, Arc<Mutex<Vec<Value>>>, thread::JoinHandle<()>) {
        server_with_layouts(
            private,
            corrupt,
            json!([{"hashId":"copy","geometry":"voyager"},{"hashId":"original","geometry":"voyager"}]),
        )
    }
    fn server_with_layouts(
        private: bool,
        corrupt: bool,
        owned: Value,
    ) -> (String, Arc<Mutex<Vec<Value>>>, thread::JoinHandle<()>) {
        server_for_geometry(private, corrupt, owned, "voyager")
    }
    fn server_for_geometry(
        private: bool,
        corrupt: bool,
        owned: Value,
        geometry: &'static str,
    ) -> (String, Arc<Mutex<Vec<Value>>>, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let journal = Arc::new(Mutex::new(Vec::new()));
        let captured = journal.clone();
        let thread = thread::spawn(move || {
            let mut target_firmware = firmware();
            if geometry == "wireless-voyager" {
                let offset = target_firmware.len() - 14;
                target_firmware[offset] = 0x92;
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut combo_created = false;
            let mut forked = false;
            let mut created_copy = false;
            while Instant::now() < deadline {
                let (stream, _) = match listener.accept() {
                    Ok(v) => v,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(e) => panic!("{e}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let download = line.starts_with("GET ");
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header == "\r\n" {
                        break;
                    }
                    if let Some((key, value)) = header.split_once(':')
                        && key.eq_ignore_ascii_case("content-length")
                    {
                        length = value.trim().parse::<usize>().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let (bytes, stop) = if download {
                    let mut image = target_firmware.clone();
                    if corrupt {
                        image[0] ^= 1;
                    }
                    (image, true)
                } else {
                    let request: Value = serde_json::from_slice(&body).unwrap();
                    let q = request["query"].as_str().unwrap();
                    let vars = &request["variables"];
                    if q.contains("upsertCombo") {
                        if vars["comboIdx"].is_null() {
                            assert!(!combo_created);
                            combo_created = true;
                        } else {
                            assert_eq!(vars["comboIdx"], 0);
                            assert!(combo_created);
                        }
                    }
                    let fault = if q.contains("updateRevisionTitle") {
                        "updateRevisionTitle"
                    } else if q.contains("upsertCombo") {
                        "upsertCombo"
                    } else {
                        ""
                    };
                    if !fault.is_empty()
                        && !captured
                            .lock()
                            .unwrap()
                            .iter()
                            .any(|r: &Value| r["query"].as_str().unwrap().contains(fault))
                    {
                        captured.lock().unwrap().push(request);
                        reader.get_mut().write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 12\r\nConnection: close\r\n\r\nServer Error").unwrap();
                        continue;
                    }
                    let data = if q.contains("currentUser") {
                        json!({"currentUser":{"name":"Test","needs2fa":false,"ackMacroRisks":true},"myLayouts":owned})
                    } else if q.contains("layout(hashId") {
                        json!({"layout":{"hashId":if vars["id"]=="default" {json!("public-default")}else{vars["id"].clone()},"privacy":if vars["id"]=="default" {false}else{private},"revision":{"hashId":if vars["id"]=="default" {"seed"}else if forked || created_copy {"revision"}else{"previous"},"md5":if forked || created_copy {Value::Null}else{json!("compiled-checksum")},"layers":[{"hashId":"layer0","position":0,"builtIn":null}],"combos":if combo_created {json!([{"name":"Escape"}])}else{Value::Null}}}})
                    } else if q.contains("createLayout(") {
                        assert_eq!(vars["id"], "seed");
                        assert_eq!(vars["parent"], "public-default");
                        assert_eq!(vars["geometry"], geometry);
                        assert_eq!(vars["alternate"], false);
                        created_copy = true;
                        json!({"createLayout":{"hashId":"copy"}})
                    } else if q.contains("forkRevision") {
                        assert_eq!(vars["id"], "previous");
                        forked = true;
                        json!({"forkRevision":{"hashId":"revision"}})
                    } else if q.contains("createLayer") {
                        json!({"createLayer":{"hashId":"layer1"}})
                    } else if q.contains("compileRevision") {
                        json!({"compileRevision":{"md5":format!("{:x}",md5::compute(&target_firmware)),"buildErrorLog":null}})
                    } else {
                        json!({"result":{"hashId":"copy","status":true}})
                    };
                    let stop = q.contains("layout(hashId")
                        && ((!private && vars["id"] == "copy")
                            || (owned == json!([]) && vars["id"] == "default"));
                    captured.lock().unwrap().push(request);
                    (serde_json::to_vec(&json!({"data":data})).unwrap(), stop)
                };
                let stream = reader.get_mut();
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                )
                .unwrap();
                stream.write_all(&bytes).unwrap();
                if stop {
                    return;
                }
            }
            panic!("Oryx mock did not finish")
        });
        (origin, journal, thread)
    }
    #[test]
    fn private_copy_is_verified_before_any_draft_upload() {
        let (origin, journal, server) = server(false, false);
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let dir = std::env::temp_dir().join(format!("keyguru-private-test-{}", std::process::id()));
        let mut default = draft();
        default.layout.identity = "public-default/seed".into();
        default
            .layout
            .extra
            .insert("oryxLayoutId".into(), json!("public-default"));
        let error = build_with_api(&default, &dir, |_, _| Ok(()), &api)
            .err()
            .unwrap();
        server.join().unwrap();
        assert!(error.to_string().contains("private"));
        let requests = journal.lock().unwrap();
        assert_eq!(requests.len(), 5);
        assert!(
            requests
                .iter()
                .all(|r| !r.to_string().contains("Private local title"))
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&std::fs::read(dir.join("oryx-upload.json")).unwrap())
                .unwrap()["uploads"][0]["layout_id"],
            "copy"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(feature = "flashing")]
    #[test]
    fn wireless_cloud_build_reuses_its_owned_layout_and_correct_geometry() {
        let (origin, journal, server) = server_for_geometry(
            true,
            false,
            json!([{"hashId":"original","geometry":"wireless-voyager"}]),
            "wireless-voyager",
        );
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let directory =
            std::env::temp_dir().join(format!("keyguru-wireless-cloud-{}", std::process::id()));
        let mut draft = draft();
        draft.model = crate::protocol::Model::WirelessVoyager;
        draft.pid = 0x1978;
        draft.layout.identity = "original/previous".into();
        draft
            .layout
            .extra
            .insert("oryxLayoutId".into(), json!("original"));
        let result = build_with_api(&draft, &directory, |_, _| Ok(()), &api).unwrap();
        server.join().unwrap();
        assert_eq!(result.layout_id, "original");
        assert_eq!(export(&draft, true).unwrap().config["qmk24"], true);
        let requests = journal.lock().unwrap();
        assert!(
            requests
                .iter()
                .filter(|r| r["query"].as_str().unwrap().contains("layout(hashId"))
                .all(|r| r["variables"]["geometry"] == "wireless-voyager")
        );
        assert!(
            requests
                .iter()
                .all(|r| !r["query"].as_str().unwrap().contains("createLayout("))
        );
        assert!(
            requests
                .iter()
                .any(|r| r["query"].as_str().unwrap().contains("compileRevision"))
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[cfg(feature = "flashing")]
    #[test]
    fn cloud_upload_compiles_downloads_and_validates_the_exact_target() {
        let (origin, journal, server) = server(true, false);
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let dir = std::env::temp_dir().join(format!("keyguru-cloud-test-{}", std::process::id()));
        let result = build_with_api(&draft(), &dir, |_, _| Ok(()), &api).unwrap();
        server.join().unwrap();
        assert!(result.path.is_file());
        assert_eq!(result.revision, "revision");
        assert_eq!(result.layout_id, "copy");
        let workbench = crate::workbench::Workbench::open(dir.clone()).unwrap();
        let offline = workbench
            .load_layout(draft().model, draft().pid, "copy/revision")
            .unwrap();
        assert_eq!(offline.identity, "copy/revision");
        assert_eq!(offline.layers.len(), 2);
        assert!(
            workbench
                .load_layout(draft().model, 0x1978, "copy/revision")
                .is_err()
        );
        let requests = journal.lock().unwrap();
        assert!(
            requests
                .iter()
                .all(|r| !r["query"].as_str().unwrap().contains("forkRevision"))
        );
        let privacy = requests
            .iter()
            .position(|r| r["query"].as_str().unwrap().contains("updateLayoutPrivacy"))
            .unwrap();
        let upload = requests
            .iter()
            .position(|r| r["query"].as_str().unwrap().contains("updateLayoutTitle"))
            .unwrap();
        assert!(privacy < upload);
        assert_eq!(
            requests
                .iter()
                .filter(|r| r["query"].as_str().unwrap().contains("updateRevisionTitle"))
                .count(),
            2
        );
        assert_eq!(
            requests
                .iter()
                .filter(|r| r["query"].as_str().unwrap().contains("upsertCombo"))
                .count(),
            2
        );
        assert!(
            requests
                .iter()
                .any(|r| r["query"].as_str().unwrap().contains("compileRevision"))
        );
        let (origin, resumed, server) = self::server(true, false);
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let mut edited = draft();
        edited.layout.title = "Renamed layout".into();
        edited.layout.layers[0].keys[0] = json!({"tap":{"code":"KC_B"}});
        build_with_api(&edited, &dir, |_, _| Ok(()), &api).unwrap();
        server.join().unwrap();
        assert!(
            !resumed
                .lock()
                .unwrap()
                .iter()
                .any(|r| r["query"].as_str().unwrap().contains("createLayout("))
        );
        assert!(
            !std::fs::read_to_string(dir.join("oryx-upload.json"))
                .unwrap()
                .contains("test-session")
        );
        std::fs::write(
            dir.join("oryx-upload.json"),
            serde_json::to_vec(&json!({"layout_id":"copy","user":"Test","draft":draft()})).unwrap(),
        )
        .unwrap();
        let (origin, migrated, server) = self::server(true, false);
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        build_with_api(&edited, &dir, |_, _| Ok(()), &api).unwrap();
        server.join().unwrap();
        assert!(
            migrated
                .lock()
                .unwrap()
                .iter()
                .all(|r| !r["query"].as_str().unwrap().contains("createLayout("))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn imported_layout_keeps_its_id_title_and_public_visibility() {
        let (origin, journal, server) = server(false, false);
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let mut draft = draft();
        draft.layout.identity = "original/oldRevision".into();
        draft
            .layout
            .extra
            .insert("oryxLayoutId".into(), json!("original"));
        let dir =
            std::env::temp_dir().join(format!("keyguru-existing-test-{}", std::process::id()));
        let result = build_with_api(&draft, &dir, |_, _| Ok(()), &api).unwrap();
        server.join().unwrap();
        assert_eq!(result.layout_id, "original");
        let requests = journal.lock().unwrap();
        assert!(requests.iter().all(|r| {
            let q = r["query"].as_str().unwrap();
            !q.contains("createLayout(") && !q.contains("updateLayoutPrivacy")
        }));
        assert!(
            requests
                .iter()
                .any(|r| r["query"].as_str().unwrap().contains("forkRevision")
                    && r["variables"]["id"] == "previous")
        );
        let title = requests
            .iter()
            .find(|r| r["query"].as_str().unwrap().contains("updateLayoutTitle"))
            .unwrap();
        assert_eq!(
            title["variables"],
            json!({"id":"original","title":draft.layout.title})
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unowned_layout_never_falls_back_to_a_duplicate() {
        let (origin, journal, server) = server_with_layouts(true, false, json!([]));
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let mut draft = draft();
        draft.layout.identity = "original/oldRevision".into();
        let dir = std::env::temp_dir().join(format!("keyguru-unowned-test-{}", std::process::id()));
        let error = build_with_api(&draft, &dir, |_, _| Ok(()), &api)
            .err()
            .unwrap();
        server.join().unwrap();
        assert!(error.to_string().contains("not owned"));
        assert!(
            journal
                .lock()
                .unwrap()
                .iter()
                .all(|r| !r["query"].as_str().unwrap().starts_with("mutation"))
        );
        assert!(!dir.exists());
    }
    #[test]
    fn damaged_upload_cache_never_creates_another_layout() {
        let (origin, journal, server) = server_with_layouts(true, false, json!([]));
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let dir =
            std::env::temp_dir().join(format!("keyguru-damaged-cache-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("oryx-upload.json"), b"{incomplete").unwrap();
        let error = build_with_api(&draft(), &dir, |_, _| Ok(()), &api)
            .err()
            .unwrap();
        server.join().unwrap();
        assert!(error.to_string().contains("refusing to create a duplicate"));
        assert!(
            journal
                .lock()
                .unwrap()
                .iter()
                .all(|r| !r["query"].as_str().unwrap().starts_with("mutation"))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn checksum_mismatch_never_saves_a_flashable_artifact() {
        let (origin, _, server) = server(true, true);
        let api = Api {
            client: reqwest::blocking::Client::new(),
            token: "test-session".into(),
            origin,
        };
        let dir = std::env::temp_dir().join(format!("keyguru-corrupt-test-{}", std::process::id()));
        let error = build_with_api(&draft(), &dir, |_, _| Ok(()), &api)
            .err()
            .unwrap();
        server.join().unwrap();
        assert!(error.to_string().contains("checksum"));
        assert!(!dir.join("builds").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
