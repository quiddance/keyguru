use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub api_enabled: bool,
    pub auto_connect: bool,
    pub bluetooth_enabled: bool,
    pub heatmap_enabled: bool,
    pub smart_layers_enabled: bool,
    pub smart_layers: Vec<SmartLayer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmartLayer {
    pub bundle_id: String,
    pub layout: String,
    pub layer: u8,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data)
                .context("Invalid service configuration; original file preserved"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let pending = path.with_extension("pending");
        fs::write(&pending, serde_json::to_vec_pretty(self)?)?;
        fs::rename(pending, path)?;
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.smart_layers.len() <= 256,
            "At most 256 Smart Layer rules are supported"
        );
        for rule in &self.smart_layers {
            anyhow::ensure!(
                !rule.bundle_id.is_empty()
                    && rule.bundle_id.len() <= 255
                    && rule
                        .bundle_id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')),
                "Invalid application bundle identifier"
            );
            anyhow::ensure!(
                !rule.layout.is_empty() && rule.layout.len() < 100,
                "A Smart Layer must belong to a keyboard layout"
            );
            crate::protocol::layer(rule.layer as i32)?;
        }
        Ok(())
    }
}
