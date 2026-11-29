#[cfg(feature = "flashing")]
use crate::Command;
use crate::{
    Controller,
    editor::{Binding, Draft},
    layout::{self, Layer},
    protocol::Model,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Default, Serialize)]
pub struct Job {
    pub active: bool,
    pub phase: String,
    pub message: String,
    pub progress: f64,
    pub artifact: Option<PathBuf>,
    pub log: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct PreparedFirmware {
    path: PathBuf,
    revision: String,
    layout_id: String,
    draft: Draft,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    EditorSnapshot,
    NewDraft {
        model: Model,
        pid: u16,
    },
    ImportOryx {
        model: Model,
        pid: u16,
        identity: String,
        #[serde(default)]
        token: Option<String>,
    },
    ImportDraft {
        path: PathBuf,
    },
    RestoreOryxSettings {
        #[serde(default)]
        token: Option<String>,
    },
    ExportDraft {
        path: PathBuf,
    },
    SetKey {
        layer: usize,
        index: usize,
        binding: Binding,
        label: String,
    },
    TransferKey {
        source_layer: usize,
        source_index: usize,
        target_layer: usize,
        target_index: usize,
        swap: bool,
    },
    SetKeyAppearance {
        layer: usize,
        index: usize,
        label: String,
        color: Option<String>,
    },
    SetCombo {
        index: Option<usize>,
        combo: Value,
    },
    RemoveCombo {
        index: usize,
    },
    UndoEdit,
    SetLighting {
        layer: usize,
        index: Option<usize>,
        color: Option<String>,
    },
    SetSetting {
        key: String,
        value: Value,
    },
    SetNavigator {
        side: String,
        value: Value,
    },
    SetAutomouseLayer {
        layer: usize,
        enabled: bool,
    },
    RenameDraft {
        title: String,
    },
    RenameLayer {
        layer: usize,
        title: String,
    },
    AddLayer {
        duplicate: Option<usize>,
    },
    RemoveLastLayer,
    MoveLayer {
        from: usize,
        to: usize,
    },
    RemoveLayer {
        layer: usize,
    },
    Build {
        qmk_directory: PathBuf,
    },
    BuildOryx {
        token: String,
    },
    Flash {
        path: PathBuf,
        model: Model,
        pid: u16,
        #[serde(default)]
        transport: crate::Transport,
        #[serde(default)]
        device: Option<String>,
    },
    CancelJob,
}
pub struct Workbench {
    directory: PathBuf,
    draft: Mutex<Option<Draft>>,
    undo: Mutex<Option<Draft>>,
    editing: Mutex<()>,
    job: Mutex<Job>,
    prepared: Mutex<Option<PreparedFirmware>>,
    cancel: AtomicBool,
    closing: AtomicBool,
    pub usb_blocked: Arc<AtomicBool>,
}
impl Workbench {
    pub fn open(directory: PathBuf) -> Result<Arc<Self>> {
        let path = directory.join("draft.json");
        let draft = if path.exists() {
            let mut d: Draft = serde_json::from_slice(&read_bounded(&path, 2_000_000)?)?;
            let original = d.model;
            d.normalize_legacy_target();
            d.validate()?;
            if original != d.model {
                fs::write(
                    path.with_extension("pending"),
                    serde_json::to_vec_pretty(&d)?,
                )?;
                fs::rename(path.with_extension("pending"), &path)?;
            }
            Some(d)
        } else {
            None
        };
        let prepared = read_bounded(&directory.join("prepared-firmware.json"), 4_000_000)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<PreparedFirmware>(&bytes).ok())
            .filter(|saved| {
                saved.path.is_file()
                    && draft.as_ref().is_some_and(|d| {
                        serde_json::to_value(d).ok() == serde_json::to_value(&saved.draft).ok()
                    })
            });
        Ok(Arc::new(Self {
            directory,
            draft: Mutex::new(draft),
            undo: Mutex::new(None),
            editing: Mutex::new(()),
            job: Mutex::new(Job::default()),
            prepared: Mutex::new(prepared),
            cancel: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            usb_blocked: Arc::new(AtomicBool::new(false)),
        }))
    }
    pub fn status(&self) -> Value {
        let prepared=self.prepared.lock().unwrap().as_ref().map(|p|json!({"path":p.path,"revision":p.revision,"layout_id":p.layout_id,"model":p.draft.model,"pid":p.draft.pid}));
        json!({"local_builds":cfg!(feature="local-builds"),"flashing":cfg!(feature="flashing"),"oryx_sync":true,"wireless":true,"prepared_firmware":prepared,"job":self.job.lock().unwrap().clone(),"has_draft":self.draft.lock().unwrap().is_some()})
    }
    pub fn can_shutdown(&self) -> Result<()> {
        ensure!(
            !self.job.lock().unwrap().active,
            "A build or flash is running. Wait for it to finish, or cancel before writing firmware."
        );
        Ok(())
    }
    pub fn begin_shutdown(&self) -> Result<()> {
        let _editing = self.editing.lock().unwrap();
        self.can_shutdown()?;
        self.stop_accepting_jobs();
        Ok(())
    }
    pub fn stop_accepting_jobs(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }
    pub fn cancel_waiting(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
    pub fn is_active(&self) -> bool {
        self.job.lock().unwrap().active
    }
    pub fn load_layout(&self, model: Model, pid: u16, firmware: &str) -> Result<layout::Layout> {
        if let Some((id, revision)) = layout::identity(firmware) {
            let directory = self.directory.join("builds").join(if id == "local" {
                revision.into()
            } else {
                format!("oryx_{revision}")
            });
            if id != "local" && !directory.join("layout.json").is_file() {
                return layout::fetch(model, pid, firmware);
            }
            let draft: Draft =
                serde_json::from_slice(&read_bounded(&directory.join("layout.json"), 2_000_000)?)?;
            draft.validate()?;
            ensure!(
                draft.model == model && draft.pid == pid,
                "Saved build belongs to a different keyboard revision"
            );
            ensure!(
                id == "local" || draft.layout.identity == firmware,
                "Saved build belongs to a different Oryx layout"
            );
            let mut layout = draft.layout;
            layout.identity = firmware.into();
            return Ok(layout);
        }
        layout::fetch(model, pid, firmware)
    }
    pub fn edit(self: &Arc<Self>, edit: Edit, controller: Controller) -> Result<Value> {
        let _editing = self.editing.lock().unwrap();
        ensure!(
            !self.closing.load(Ordering::SeqCst),
            "The service is shutting down"
        );
        match edit {
            Edit::Build { qmk_directory } => self.start_build(qmk_directory)?,
            Edit::BuildOryx { token } => self.start_oryx_build(token)?,
            Edit::Flash {
                path,
                model,
                pid,
                transport,
                device,
            } => self.start_flash(path, model, pid, transport, device, controller)?,
            Edit::CancelJob => {
                let mut job = self.job.lock().unwrap();
                ensure!(
                    !matches!(job.phase.as_str(), "erasing" | "writing" | "resetting"),
                    "Firmware writing has started. Keep the keyboard connected until it finishes."
                );
                self.cancel.store(true, Ordering::SeqCst);
                if matches!(
                    job.phase.as_str(),
                    "uploading" | "compiling" | "downloading"
                ) {
                    job.message = "Cancelling after the current Oryx request finishes…".into();
                }
            }
            Edit::EditorSnapshot => {}
            Edit::ExportDraft { path } => {
                let guard = self.draft.lock().unwrap();
                let draft = guard.as_ref().context("Create or import a layout first")?;
                let mut file = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
                    .context("Choose a new file name; existing files are never overwritten")?;
                use std::io::Write;
                file.write_all(&serde_json::to_vec_pretty(draft)?)?;
                file.sync_all()?;
            }
            edit => {
                self.can_shutdown()?;
                // Work on a copy: failed edits cannot damage either the saved or in-memory draft.
                let previous = self.draft.lock().unwrap().clone();
                let mut next = previous.clone();
                let undoing = matches!(&edit, Edit::UndoEdit);
                match edit {
                    Edit::UndoEdit => {
                        next = Some(
                            self.undo
                                .lock()
                                .unwrap()
                                .clone()
                                .context("There is no local edit to undo")?,
                        )
                    }
                    Edit::NewDraft { model, pid } => {
                        next = Some(Draft {
                            model,
                            pid,
                            layout: layout::Layout {
                                title: "My keyboard".into(),
                                identity: format!(
                                    "local/draft_{}",
                                    std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)?
                                        .as_nanos()
                                ),
                                extra: Default::default(),
                                layers: vec![Layer {
                                    title: Some("Base".into()),
                                    position: 0,
                                    extra: Default::default(),
                                    keys: vec![
                                        json!({"tap":{"code":"KC_NO"}});
                                        layout::geometry(model).len()
                                    ],
                                }],
                            },
                        })
                    }
                    Edit::ImportOryx {
                        model,
                        pid,
                        identity,
                        token,
                    } => {
                        next = Some(Draft {
                            model,
                            pid,
                            layout: if identity.starts_with("local/") {
                                self.load_layout(model, pid, &identity)?
                            } else {
                                layout::fetch_authenticated(
                                    model,
                                    pid,
                                    &identity,
                                    token.as_deref(),
                                )?
                            },
                        })
                    }
                    Edit::ImportDraft { path } => {
                        let mut draft: Draft =
                            serde_json::from_slice(&read_bounded(&path, 2_000_000)?)?;
                        draft.normalize_legacy_target();
                        next = Some(draft);
                    }
                    Edit::RestoreOryxSettings { token } => {
                        let draft = next.as_mut().context("Import a layout first")?;
                        let (_, revision) = layout::identity(&draft.layout.identity)
                            .context("This draft has no original Oryx revision")?;
                        ensure!(
                            !draft.layout.identity.starts_with("local/") && revision != "latest",
                            "Reimport this layout to choose an exact Oryx revision"
                        );
                        let remote = layout::fetch_authenticated(
                            draft.model,
                            draft.pid,
                            &draft.layout.identity,
                            token.as_deref(),
                        )?;
                        layout::merge_missing_metadata(&mut draft.layout, &remote)?;
                    }
                    edit => {
                        let draft = next.as_mut().context("Create or import a layout first")?;
                        match edit {
                            Edit::TransferKey {
                                source_layer,
                                source_index,
                                target_layer,
                                target_index,
                                swap,
                            } => draft.transfer_key(
                                source_layer,
                                source_index,
                                target_layer,
                                target_index,
                                swap,
                            )?,
                            Edit::SetKeyAppearance {
                                layer,
                                index,
                                label,
                                color,
                            } => {
                                ensure!(
                                    label.chars().count() <= 80,
                                    "Keep the key label under 80 characters"
                                );
                                if let Some(color) = &color {
                                    crate::compiler::parse_color(color)?;
                                }
                                let key = draft
                                    .layout
                                    .layers
                                    .get_mut(layer)
                                    .and_then(|l| l.keys.get_mut(index))
                                    .context("Unknown key")?;
                                key["customLabel"] = json!(label);
                                key["glowColor"] = json!(color);
                            }
                            Edit::SetCombo { index, combo } => {
                                draft.validate_combo(&combo)?;
                                let combos = draft
                                    .layout
                                    .extra
                                    .entry("combos")
                                    .or_insert(json!([]))
                                    .as_array_mut()
                                    .context("Invalid saved combos")?;
                                if let Some(index) = index {
                                    *combos.get_mut(index).context("Unknown combo")? = combo;
                                } else {
                                    ensure!(
                                        combos.len() < 128,
                                        "A layout supports at most 128 combos"
                                    );
                                    combos.push(combo);
                                }
                            }
                            Edit::RemoveCombo { index } => {
                                let combos = draft
                                    .layout
                                    .extra
                                    .get_mut("combos")
                                    .and_then(Value::as_array_mut)
                                    .context("No combos to remove")?;
                                ensure!(index < combos.len(), "Unknown combo");
                                combos.remove(index);
                            }
                            Edit::SetKey {
                                layer,
                                index,
                                binding,
                                label,
                            } => draft.set_key(layer, index, binding, label)?,
                            Edit::SetLighting {
                                layer,
                                index,
                                color,
                            } => {
                                if let Some(color) = &color {
                                    crate::compiler::parse_color(color)?;
                                }
                                let l = draft
                                    .layout
                                    .layers
                                    .get_mut(layer)
                                    .context("Unknown layer")?;
                                if let Some(index) = index {
                                    l.keys.get_mut(index).context("Unknown key")?["glowColor"] =
                                        json!(color);
                                } else {
                                    l.extra.insert("color".into(), json!(color));
                                }
                            }
                            Edit::SetSetting { key, value } => {
                                crate::settings::validate(&key, &value)?;
                                let config =
                                    draft.layout.extra.entry("config").or_insert(json!({}));
                                if !config.is_object() {
                                    *config = json!({});
                                }
                                if value.is_null() {
                                    config.as_object_mut().unwrap().remove(&key);
                                } else {
                                    config[&key] = value;
                                }
                            }
                            Edit::SetNavigator { side, value } => {
                                ensure!(
                                    ["left", "right"].contains(&side.as_str()),
                                    "Choose the left or right Navigator"
                                );
                                ensure!(
                                    value.is_null() || value.is_object(),
                                    "Invalid Navigator configuration"
                                );
                                ensure!(
                                    value.is_null()
                                        || ["trackball", "trackpad"]
                                            .contains(&value["kind"].as_str().unwrap_or("")),
                                    "Choose a trackball or trackpad"
                                );
                                ensure!(
                                    serde_json::to_vec(&value)?.len() <= 16000,
                                    "Navigator configuration is too large"
                                );
                                let navs =
                                    draft.layout.extra.entry("navigators").or_insert(json!({}));
                                if !navs.is_object() {
                                    *navs = json!({});
                                }
                                navs[&side] = value;
                            }
                            Edit::SetAutomouseLayer { layer, enabled } => {
                                ensure!(layer < draft.layout.layers.len(), "Unknown layer");
                                for l in &mut draft.layout.layers {
                                    l.extra.insert(
                                        "automouse".into(),
                                        json!(enabled && usize::from(l.position) == layer),
                                    );
                                }
                            }
                            Edit::RenameDraft { title } => draft.layout.title = title,
                            Edit::RenameLayer { layer, title } => {
                                draft
                                    .layout
                                    .layers
                                    .get_mut(layer)
                                    .context("Unknown layer")?
                                    .title = Some(title)
                            }
                            Edit::AddLayer { duplicate } => {
                                ensure!(
                                    draft.layout.layers.len() < 32,
                                    "A layout supports at most 32 layers"
                                );
                                let keys = if let Some(i) = duplicate {
                                    draft
                                        .layout
                                        .layers
                                        .get(i)
                                        .context("Unknown layer")?
                                        .keys
                                        .clone()
                                } else {
                                    vec![
                                        json!({"tap":{"code":"KC_TRANSPARENT"}});
                                        layout::geometry(draft.model).len()
                                    ]
                                };
                                draft.layout.layers.push(Layer {
                                    position: draft.layout.layers.len() as u8,
                                    title: None,
                                    keys,
                                    extra: Default::default(),
                                });
                            }
                            Edit::RemoveLastLayer => {
                                draft.remove_layer(draft.layout.layers.len() - 1)?
                            }
                            Edit::MoveLayer { from, to } => draft.move_layer(from, to)?,
                            Edit::RemoveLayer { layer } => draft.remove_layer(layer)?,
                            _ => unreachable!(),
                        }
                    }
                }
                let draft = next.as_ref().unwrap();
                draft.validate()?;
                let path = self.directory.join("draft.json");
                fs::write(
                    path.with_extension("pending"),
                    serde_json::to_vec_pretty(draft)?,
                )?;
                fs::rename(path.with_extension("pending"), path)?;
                *self.draft.lock().unwrap() = next;
                *self.prepared.lock().unwrap() = None;
                let _ = fs::remove_file(self.directory.join("prepared-firmware.json"));
                *self.undo.lock().unwrap() = if undoing { None } else { previous };
                // A saved edit invalidates the previous build's shortcut; its files remain in the build archive.
                *self.job.lock().unwrap() = Job::default();
            }
        }
        self.view()
    }
    fn view(&self) -> Result<Value> {
        let guard = self.draft.lock().unwrap();
        Ok(if let Some(d) = guard.as_ref() {
            let bindings: Vec<Vec<Value>> = d
                .layout
                .layers
                .iter()
                .enumerate()
                .map(|(l, layer)| {
                    layer
                        .keys
                        .iter()
                        .enumerate()
                        .map(|(i, _)| match d.binding(l, i) {
                            Ok(b) => json!({"binding":b}),
                            Err(e) => json!({"error":e.to_string()}),
                        })
                        .collect()
                })
                .collect();
            let combo_outputs: Vec<String> = d
                .layout
                .extra
                .get("combos")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|c| {
                    crate::editor::import_action(&c["trigger"]["tap"], d.layout.layers.len())
                        .unwrap_or_default()
                })
                .collect();
            json!({"document":d,"geometry":layout::geometry(d.model),"bindings":bindings,"catalog":crate::compiler::catalog_for(d),"settings":crate::settings::catalog(),"combo_outputs":combo_outputs,"can_undo":self.undo.lock().unwrap().is_some(),"build_issue":d.source().err().map(|e|format!("{e:#}")),"oryx_issue":crate::oryx::export(d,true).err().map(|e|format!("{e:#}"))})
        } else {
            Value::Null
        })
    }
    fn begin(&self, phase: &str, message: &str) -> Result<()> {
        let mut job = self.job.lock().unwrap();
        ensure!(
            !self.closing.load(Ordering::SeqCst),
            "The service is shutting down"
        );
        ensure!(!job.active, "Another build or flash is already running");
        self.cancel.store(false, Ordering::SeqCst);
        *job = Job {
            active: true,
            phase: phase.into(),
            message: message.into(),
            ..Default::default()
        };
        Ok(())
    }
    fn finish(&self, result: Result<()>) {
        let mut job = self.job.lock().unwrap();
        job.active = false;
        match result {
            Ok(()) => {
                job.phase = "complete".into();
                job.progress = 1.0;
            }
            Err(e) => {
                job.phase = if self.cancel.load(Ordering::SeqCst)
                    && !matches!(job.phase.as_str(), "erasing" | "writing" | "resetting")
                {
                    "cancelled"
                } else {
                    "failed"
                }
                .into();
                job.message = format!("{e:#}").chars().take(16_384).collect();
            }
        }
        self.usb_blocked.store(false, Ordering::SeqCst);
    }
    fn start_oryx_build(self: &Arc<Self>, token: String) -> Result<()> {
        ensure!(
            !token.is_empty() && token.len() < 16000,
            "Connect your Oryx account first"
        );
        ensure!(
            cfg!(feature = "flashing"),
            "This app build cannot validate downloaded firmware"
        );
        let draft = self
            .draft
            .lock()
            .unwrap()
            .clone()
            .context("Create or import a layout first")?;
        crate::oryx::export(&draft, true)?;
        self.begin("uploading", "Preparing your Oryx build")?;
        let this = self.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let built = crate::oryx::build(
                    &draft,
                    token,
                    &this.directory,
                    |phase, message| {
                        ensure!(
                            !this.cancelled(),
                            "Oryx build cancelled. Any changes already synced remain in your Oryx layout."
                        );
                        this.progress(phase, 0.0, message.into())
                    },
                )?;
                ensure!(!this.cancelled(), "Oryx build cancelled");
                let saved = PreparedFirmware {
                    path: built.path.clone(),
                    revision: built.revision,
                    layout_id: built.layout_id,
                    draft,
                };
                let path = this.directory.join("prepared-firmware.json");
                fs::write(
                    path.with_extension("pending"),
                    serde_json::to_vec_pretty(&saved)?,
                )?;
                fs::rename(path.with_extension("pending"), path)?;
                *this.prepared.lock().unwrap() = Some(saved);
                let mut job = this.job.lock().unwrap();
                job.artifact = Some(built.path);
                job.message = "Firmware downloaded and checked. Ready to flash.".into();
                Ok(())
            })();
            this.finish(result);
        });
        Ok(())
    }
    fn start_build(self: &Arc<Self>, qmk: PathBuf) -> Result<()> {
        #[cfg(not(feature = "local-builds"))]
        {
            let _ = qmk;
            bail!("This build has no firmware tools. Rebuild with KEYGURU_LOCAL_BUILDS=1.");
        }
        #[cfg(feature = "local-builds")]
        {
            let draft = self
                .draft
                .lock()
                .unwrap()
                .clone()
                .context("Create or import a layout first")?;
            let source = crate::compiler::generate(&draft)?;
            let target = target(draft.model, draft.pid)?;
            ensure!(
                qmk.is_absolute()
                    && qmk.join("Makefile").is_file()
                    && qmk.join("keyboards").join(target).is_dir(),
                "Choose a ZSA QMK firmware25 source folder with this keyboard target"
            );
            self.begin("building", "Compiling your layout locally")?;
            let this = self.clone();
            std::thread::spawn(move || {
                let result = this.build(qmk, draft, source, target);
                this.finish(result);
            });
            Ok(())
        }
    }
    fn start_flash(
        self: &Arc<Self>,
        path: PathBuf,
        model: Model,
        pid: u16,
        transport: crate::Transport,
        device: Option<String>,
        controller: Controller,
    ) -> Result<()> {
        #[cfg(not(feature = "flashing"))]
        {
            let _ = (path, model, pid, transport, device, controller);
            bail!("This build has no flashing support.");
        }
        #[cfg(feature = "flashing")]
        {
            ensure!(
                Model::identify(0x3297, pid) == Some(model),
                "Select a matching hardware revision"
            );
            let snapshot = controller.request(Command::Snapshot)?;
            ensure!(
                !snapshot.connecting,
                "Wait for the Bluetooth connection attempt to finish before flashing"
            );
            if transport == crate::Transport::Bluetooth {
                ensure!(
                    snapshot.config.bluetooth_enabled,
                    "Enable Bluetooth discovery in Service first"
                );
                ensure!(
                    device
                        .as_ref()
                        .is_some_and(|id| snapshot
                            .devices
                            .iter()
                            .any(|d| d.bluetooth_id.as_ref() == Some(id) && d.model == model)),
                    "Select a discovered Bluetooth keyboard before flashing"
                );
            }
            let firmware = crate::firmware::Image::parse(
                &read_bounded(&path, 4_000_000)?,
                path.extension().and_then(|e| e.to_str()).unwrap_or(""),
                model,
                pid,
                transport,
            )?;
            self.begin(
                "waiting",
                if transport == crate::Transport::Usb {
                    "Press your keyboard’s physical reset button. Waiting up to 60 seconds…"
                } else {
                    "Connecting to the selected Bluetooth keyboard…"
                },
            )?;
            self.usb_blocked.store(true, Ordering::SeqCst);
            let this = self.clone();
            std::thread::spawn(move || {
                let result = (|| {
                    let state = controller.request(Command::Disconnect)?;
                    ensure!(
                        !state.connecting,
                        "A Bluetooth connection was opening. Wait for it to close, then retry flashing."
                    );
                    firmware.install(&this, model, pid, transport, device)
                })();
                this.finish(result);
            });
            Ok(())
        }
    }
    pub(crate) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
    pub(crate) fn progress(&self, phase: &str, progress: f64, message: String) -> Result<()> {
        let mut job = self.job.lock().unwrap();
        if job.phase == "waiting" {
            ensure!(!self.cancelled(), "Flash cancelled before writing");
        }
        job.phase = phase.into();
        job.progress = progress;
        job.message = message;
        Ok(())
    }
    #[cfg(feature = "local-builds")]
    fn build(
        &self,
        qmk: PathBuf,
        draft: Draft,
        source: crate::compiler::FirmwareSource,
        target: &str,
    ) -> Result<()> {
        use std::{
            io::{Read, Seek, SeekFrom},
            os::unix::process::CommandExt,
            process::{Command as Process, Stdio},
            time::{Duration, SystemTime, UNIX_EPOCH},
        };
        let id = format!(
            "keyguru_{}",
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis()
        );
        let directory = qmk.join("keyboards").join(target).join("keymaps").join(&id);
        fs::create_dir_all(directory.parent().unwrap())?;
        fs::create_dir(&directory)?;
        fs::write(directory.join("keymap.c"), source.source)?;
        fs::write(directory.join("rules.mk"), source.rules)?;
        fs::write(
            directory.join("keymap.json"),
            serde_json::to_vec_pretty(&source.modules)?,
        )?;
        fs::write(
            directory.join("config.h"),
            format!(
                "{}\n#undef SERIAL_NUMBER\n#define SERIAL_NUMBER \"local/{id}\"\n",
                source.config
            ),
        )?;
        let output = self.directory.join("builds").join(&id);
        fs::create_dir_all(&output)?;
        fs::write(
            output.join("layout.json"),
            serde_json::to_vec_pretty(&draft)?,
        )?;
        for file in ["keymap.c", "rules.mk", "keymap.json", "config.h"] {
            fs::copy(directory.join(file), output.join(file))?;
        }
        let log_path = output.join("build.log");
        let log = fs::File::create(&log_path)?;
        let path = format!(
            "{}/.venv/bin:{}/.local/bin:/opt/homebrew/opt/arm-none-eabi-gcc@8/bin:/opt/homebrew/opt/arm-none-eabi-binutils/bin:/opt/homebrew/opt/avr-gcc@8/bin:/usr/local/opt/arm-none-eabi-gcc@8/bin:/usr/local/opt/arm-none-eabi-binutils/bin:/usr/local/opt/avr-gcc@8/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin",
            qmk.display(),
            std::env::var("HOME").unwrap_or_default()
        );
        struct BuildProcess(std::process::Child);
        impl Drop for BuildProcess {
            fn drop(&mut self) {
                if self.0.try_wait().ok().flatten().is_none() {
                    unsafe extern "C" {
                        fn kill(pid: i32, signal: i32) -> i32;
                    }
                    unsafe {
                        kill(-(self.0.id() as i32), 15);
                    }
                    let _ = self.0.wait();
                }
            }
        }
        let mut child = BuildProcess(
            Process::new("/usr/bin/make")
                .args(["-j2", "COLOR=false", &format!("{target}:{id}")])
                .current_dir(&qmk)
                .env("PATH", path)
                .process_group(0)
                .stdin(Stdio::null())
                .stdout(log.try_clone()?)
                .stderr(log)
                .spawn()?,
        );
        let status = loop {
            if self.cancelled() {
                unsafe extern "C" {
                    fn kill(pid: i32, signal: i32) -> i32;
                }
                // Terminate make and its compiler children as one process group.
                unsafe {
                    kill(-(child.0.id() as i32), 15);
                }
                let _ = child.0.wait();
                bail!("Build cancelled. The saved layout and generated source are intact.");
            }
            let mut file = fs::File::open(&log_path)?;
            let len = file.metadata()?.len();
            file.seek(SeekFrom::Start(len.saturating_sub(32000)))?;
            let mut log = Vec::new();
            file.read_to_end(&mut log)?;
            self.job.lock().unwrap().log = String::from_utf8_lossy(&log).into_owned();
            if let Some(status) = child.0.try_wait()? {
                break status;
            }
            std::thread::sleep(Duration::from_millis(150));
        };
        ensure!(
            status.success(),
            "QMK compilation failed. Read the build log; install QMK’s compiler tools and initialize its submodules if needed."
        );
        let stem = format!("{}_{}", target.replace('/', "_"), id);
        let artifact = ["bin", "hex"]
            .into_iter()
            .map(|ext| qmk.join(format!("{stem}.{ext}")))
            .find(|p| p.is_file())
            .context("QMK completed but did not produce a BIN or HEX file")?;
        let destination = output.join(artifact.file_name().unwrap());
        fs::copy(artifact, &destination)?;
        let parsed =
            zapp_core::firmware::load_firmware_from_bytes(&read_bounded(&destination, 2_000_000)?)?;
        crate::firmware::validate_target(&parsed, draft.model, draft.pid)?;
        let mut job = self.job.lock().unwrap();
        job.artifact = Some(destination);
        job.message = "Firmware built. Review the hardware revision before flashing.".into();
        Ok(())
    }
}
fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "File exceeds the size limit");
    Ok(bytes)
}
#[cfg(feature = "local-builds")]
fn target(model: Model, pid: u16) -> Result<&'static str> {
    Ok(match (model, pid) {
        (Model::Voyager, 0x1977) => "zsa/voyager",
        (Model::WirelessVoyager, 0x1978) => "zsa/wireless_voyager",
        (Model::Moonlander, 0x1969) => "zsa/moonlander/reva",
        (Model::Moonlander, 0x1972) => "zsa/moonlander/revb",
        (Model::Ergodox, 0x4974 | 0x1307) => "zsa/ergodox_ez/m32u4/base",
        (Model::Ergodox, 0x4975) => "zsa/ergodox_ez/m32u4/shine",
        (Model::Ergodox, 0x4976) => "zsa/ergodox_ez/m32u4/glow",
        (Model::Ergodox, 0x2030) => "zsa/ergodox_ez/stm32/base",
        (Model::Ergodox, 0x2020) => "zsa/ergodox_ez/stm32/shine",
        (Model::Ergodox, 0x2010) => "zsa/ergodox_ez/stm32/glow",
        (Model::Planck, 0x6060 | 0xc6ce) => "zsa/planck_ez/base",
        (Model::Planck, 0xc6cf) => "zsa/planck_ez/glow",
        _ => bail!(
            "Local compilation for this hardware revision is not calibrated yet. Import an official firmware file to flash instead."
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_wireless_draft_is_migrated_without_changing_its_layout_id() {
        let directory =
            std::env::temp_dir().join(format!("keyguru-wireless-migration-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let draft = json!({"model":"voyager","pid":0x1978,"layout":{"title":"Existing wireless draft","identity":"existing/revision","layers":[{"position":0,"keys":vec![json!({});52]}]}});
        fs::write(
            directory.join("draft.json"),
            serde_json::to_vec(&draft).unwrap(),
        )
        .unwrap();
        let workbench = Workbench::open(directory.clone()).unwrap();
        let saved: Draft =
            serde_json::from_slice(&fs::read(directory.join("draft.json")).unwrap()).unwrap();
        assert_eq!(saved.model, Model::WirelessVoyager);
        assert_eq!(saved.layout.identity, "existing/revision");
        assert_eq!(workbench.status()["wireless"], true);
        assert!(
            serde_json::from_value::<Edit>(
                json!({"op":"flash","path":"/tmp/test.bin","model":"voyager","pid":0x1977})
            )
            .is_ok()
        );
        assert!(serde_json::from_value::<Edit>(json!({"op":"flash","path":"/tmp/test.bin","model":"wireless_voyager","pid":0x1978,"transport":"bluetooth","device":"UUID"})).is_ok());
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn prepared_firmware_survives_restart_only_for_the_same_draft_and_existing_file() {
        let directory =
            std::env::temp_dir().join(format!("keyguru-prepared-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let draft: Draft = serde_json::from_value(json!({"model":"voyager","pid":0x1977,"layout":{"title":"Test","identity":"local/draft","layers":[{"position":0,"keys":vec![json!({});52]}]}})).unwrap();
        let path = directory.join("firmware.bin");
        fs::write(&path, b"test artifact").unwrap();
        fs::write(
            directory.join("draft.json"),
            serde_json::to_vec(&draft).unwrap(),
        )
        .unwrap();
        let prepared = PreparedFirmware {
            path: path.clone(),
            revision: "revision".into(),
            layout_id: "copy".into(),
            draft: draft.clone(),
        };
        fs::write(
            directory.join("prepared-firmware.json"),
            serde_json::to_vec(&prepared).unwrap(),
        )
        .unwrap();
        assert_eq!(
            Workbench::open(directory.clone()).unwrap().status()["prepared_firmware"]["revision"],
            "revision"
        );
        let mut changed = draft.clone();
        changed.layout.title = "Edited".into();
        fs::write(
            directory.join("draft.json"),
            serde_json::to_vec(&changed).unwrap(),
        )
        .unwrap();
        assert!(
            Workbench::open(directory.clone()).unwrap().status()["prepared_firmware"].is_null()
        );
        fs::write(
            directory.join("draft.json"),
            serde_json::to_vec(&draft).unwrap(),
        )
        .unwrap();
        fs::remove_file(path).unwrap();
        assert!(
            Workbench::open(directory.clone()).unwrap().status()["prepared_firmware"].is_null()
        );
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn shutdown_rejects_active_jobs_before_closing_admission() {
        let directory =
            std::env::temp_dir().join(format!("keyguru-admission-{}", std::process::id()));
        let workbench = Workbench::open(directory).unwrap();
        workbench.job.lock().unwrap().active = true;
        assert!(workbench.begin_shutdown().is_err());
        assert!(!workbench.closing.load(Ordering::SeqCst));
        workbench.job.lock().unwrap().active = false;
        workbench.begin_shutdown().unwrap();
        assert!(workbench.closing.load(Ordering::SeqCst));
        #[cfg(feature = "local-builds")]
        assert!(workbench.begin("waiting", "test").is_err());
    }
}
