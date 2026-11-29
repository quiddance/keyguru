use crate::protocol::Model;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, io::Read, time::Duration};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyPosition {
    pub x: f64,
    pub y: f64,
    pub row: u8,
    pub col: u8,
    pub qmk_index: usize,
    #[serde(default = "one")]
    pub w: f64,
    #[serde(default = "one")]
    pub h: f64,
    #[serde(default)]
    pub r: f64,
    #[serde(default)]
    pub rx: Option<f64>,
    #[serde(default)]
    pub ry: Option<f64>,
}
fn one() -> f64 {
    1.0
}

pub fn geometry(model: Model) -> Vec<KeyPosition> {
    let data: BTreeMap<String, Vec<KeyPosition>> =
        serde_json::from_str(include_str!("geometry.json")).expect("bundled geometry");
    data[match model {
        Model::Voyager => "voyager",
        Model::WirelessVoyager => "wireless_voyager",
        Model::Moonlander => "moonlander",
        Model::Ergodox => "ergodox",
        Model::Planck => "planck",
    }]
    .clone()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layer {
    pub title: Option<String>,
    pub position: u8,
    pub keys: Vec<Value>,
    #[serde(default, flatten)]
    pub extra: serde_json::Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    pub title: String,
    pub identity: String,
    pub layers: Vec<Layer>,
    #[serde(default, flatten)]
    pub extra: serde_json::Map<String, Value>,
}

pub fn identity(firmware: &str) -> Option<(&str, &str)> {
    let (layout, revision) = firmware.split_once('/')?;
    let valid = |s: &str| {
        !s.is_empty()
            && s.len() <= 64
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
    };
    (valid(layout) && valid(revision)).then_some((layout, revision))
}

pub fn fetch(model: Model, pid: u16, firmware: &str) -> Result<Layout> {
    let mut layout = fetch_authenticated(model, pid, firmware, None)?;
    layout.identity = firmware.into();
    Ok(layout)
}

pub fn fetch_authenticated(
    model: Model,
    pid: u16,
    firmware: &str,
    token: Option<&str>,
) -> Result<Layout> {
    let (id,revision) = identity(firmware).context("This firmware has no Oryx layout identifier. Custom firmware still supports the matrix view.")?;
    let mut request = reqwest::blocking::Client::builder().timeout(Duration::from_secs(15)).build()?
        .post("https://oryx.zsa.io/graphql")
        .json(&serde_json::json!({"query":"query ($hashId: String!, $revisionId: String!, $geometry: String) { layout(hashId: $hashId, revisionId: $revisionId, geometry: $geometry) { title hashId revision { hashId config navigators swatch qmkVersion model combos { allowedLayerIndices keyIndices layerIdx name trigger } layers { hashId title position keys color automouse builtIn } } } }", "variables": {"hashId": id, "revisionId": revision, "geometry": model.geometry(pid)}}));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send()?.error_for_status()?;
    let mut bytes = Vec::new();
    response.take(2_000_001).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 2_000_000,
        "Oryx layout response exceeded the size limit"
    );
    let value: Value = serde_json::from_slice(&bytes)?;
    ensure!(
        value.get("errors").is_none(),
        "Oryx could not load this layout: {}",
        value["errors"]
    );
    let data = &value["data"]["layout"];
    let layers: Vec<Layer> = serde_json::from_value(data["revision"]["layers"].clone())
        .context("Oryx layout was missing or inaccessible")?;
    ensure!(
        !layers.is_empty() && layers.len() <= 32,
        "Invalid Oryx layer count"
    );
    ensure!(
        layers
            .iter()
            .all(|l| l.position < 32 && l.keys.len() <= 100),
        "Invalid Oryx layer data"
    );
    let mut extra = data["revision"]
        .as_object()
        .cloned()
        .context("Missing revision")?;
    extra.remove("layers");
    extra.insert("oryxLayoutId".into(), data["hashId"].clone());
    Ok(Layout {
        title: data["title"].as_str().unwrap_or("Oryx layout").into(),
        identity: format!(
            "{}/{}",
            data["hashId"].as_str().unwrap_or(id),
            data["revision"]["hashId"].as_str().unwrap_or(revision)
        ),
        layers,
        extra,
    })
}

pub fn merge_missing_metadata(local: &mut Layout, remote: &Layout) -> Result<()> {
    ensure!(
        local.identity == remote.identity,
        "Oryx returned a different revision; the local draft was preserved"
    );
    ensure!(
        local.layers.len() == remote.layers.len()
            && local
                .layers
                .iter()
                .zip(&remote.layers)
                .all(|(a, b)| a.position == b.position && a.keys.len() == b.keys.len()),
        "The layer structure differs from the original revision; import a separate copy to compare settings"
    );
    for (key, value) in &remote.extra {
        local
            .extra
            .entry(key.clone())
            .or_insert_with(|| value.clone());
    }
    for (local, remote) in local.layers.iter_mut().zip(&remote.layers) {
        for (key, value) in &remote.extra {
            local
                .extra
                .entry(key.clone())
                .or_insert_with(|| value.clone());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_and_layout_identity() {
        for (model, count) in [
            (Model::Voyager, 52),
            (Model::WirelessVoyager, 52),
            (Model::Moonlander, 72),
            (Model::Ergodox, 76),
            (Model::Planck, 47),
        ] {
            let g = geometry(model);
            assert_eq!(g.len(), count);
            let keys: std::collections::BTreeSet<_> = g.iter().map(|k| (k.row, k.col)).collect();
            assert_eq!(keys.len(), count);
            let mut order: Vec<_> = g.iter().map(|k| k.qmk_index).collect();
            order.sort();
            assert_eq!(order, (0..count).collect::<Vec<_>>());
        }
        // Oryx arrays contain the whole left half before the right half, unlike QMK's interleaved macro order.
        let voyager = geometry(Model::Voyager);
        assert_eq!((voyager[6].row, voyager[6].col), (1, 1));
        assert_eq!((voyager[26].row, voyager[26].col), (6, 0));
        assert_eq!(identity("abc/def"), Some(("abc", "def")));
        assert!(identity("../https://x").is_none());
    }
    #[test]
    fn metadata_restore_preserves_local_edits() {
        let mut local:Layout=serde_json::from_value(serde_json::json!({"identity":"abc/rev","title":"Edited title","layers":[{"position":0,"title":"Mine","keys":[{"tap":{"code":"KC_Z"}}],"color":"#FFAA00"}]})).unwrap();
        let remote:Layout=serde_json::from_value(serde_json::json!({"identity":"abc/rev","title":"Original","config":{"tappingTerm":280},"layers":[{"position":0,"title":"Base","keys":[{"tap":{"code":"KC_A"}}],"color":"#000000","automouse":true}]})).unwrap();
        merge_missing_metadata(&mut local, &remote).unwrap();
        assert_eq!(local.title, "Edited title");
        assert_eq!(local.layers[0].keys[0]["tap"]["code"], "KC_Z");
        assert_eq!(local.layers[0].extra["color"], "#FFAA00");
        assert_eq!(local.extra["config"]["tappingTerm"], 280);
    }
}
