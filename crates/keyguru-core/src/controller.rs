use crate::{
    config::Config,
    foreground,
    layout::{self, Layout},
    protocol::{self, Model},
    transport::{self, Connection, Endpoint, Transport},
};
use anyhow::{Context, Result, ensure};
use hidapi::HidApi;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use zapp_hid_proto::HidEvent as Event;

#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub id: i32,
    pub name: String,
    pub model: Model,
    pub pid: u16,
    pub serial: String,
    pub connected: bool,
    pub transport: Transport,
    pub bluetooth_id: Option<String>,
    pub presence: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub devices: Vec<DeviceInfo>,
    pub connected: Option<DeviceInfo>,
    pub firmware: String,
    pub protocol: Option<u8>,
    pub paired: bool,
    pub pairing: Vec<u8>,
    pub layer: u8,
    pub layer_known: bool,
    pub pressed: Vec<String>,
    pub heatmap: BTreeMap<String, u64>,
    pub config: Config,
    pub layout: Option<Layout>,
    pub geometry: Vec<layout::KeyPosition>,
    pub error: Option<String>,
    pub foreground_app: Option<String>,
    pub navigator: crate::navigator::State,
    pub connecting: bool,
    pub bluetooth_error: Option<String>,
    pub batteries: Option<transport::Batteries>,
}

fn yes() -> bool {
    true
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Snapshot,
    Refresh,
    Connect {
        id: Option<i32>,
    },
    Pair,
    Disconnect,
    SetLayer {
        layer: i32,
        #[serde(default = "yes")]
        enabled: bool,
    },
    SetRgb {
        led: Option<i32>,
        red: i32,
        green: i32,
        blue: i32,
        sustain: i32,
    },
    SetStatusLed {
        led: i32,
        on: bool,
        sustain: i32,
    },
    Brightness {
        increase: bool,
    },
    RestoreRgb,
    RestoreStatus,
    SetConfig {
        config: Config,
    },
    ResetHeatmap,
    TrackNavigator {
        enabled: bool,
    },
    #[serde(skip)]
    ApplyLayout {
        layout: Layout,
        model: Model,
        pid: u16,
    },
}
type Envelope = (
    Command,
    mpsc::SyncSender<std::result::Result<Snapshot, String>>,
);
#[derive(Clone)]
pub struct Controller {
    tx: mpsc::SyncSender<Envelope>,
    pub workbench: Arc<crate::workbench::Workbench>,
}
impl Controller {
    pub fn start(directory: PathBuf) -> Result<Self> {
        let config = Config::load(&directory.join("config.json"))?;
        let workbench = crate::workbench::Workbench::open(directory.clone())?;
        let usb_blocked = workbench.usb_blocked.clone();
        config.validate()?;
        let api = HidApi::new().context("Could not initialize USB HID access")?;
        let (tx, rx) = mpsc::sync_channel::<Envelope>(64);
        let state = Snapshot {
            devices: vec![],
            connected: None,
            firmware: String::new(),
            protocol: None,
            paired: false,
            pairing: vec![],
            layer: 0,
            layer_known: false,
            pressed: vec![],
            heatmap: BTreeMap::new(),
            config,
            layout: None,
            geometry: vec![],
            error: None,
            foreground_app: None,
            navigator: Default::default(),
            connecting: false,
            bluetooth_error: None,
            batteries: None,
        };
        std::thread::Builder::new()
            .name("keyboard".into())
            .spawn(move || {
                let mut worker = Worker {
                    usb_blocked,
                    api,
                    device: None,
                    state,
                    directory,
                    ids: HashMap::new(),
                    next_id: 0,
                    scan: Instant::now() - Duration::from_secs(3),
                    foreground: Instant::now(),
                    last_app: None,
                    smart_previous: None,
                    rgb_reset: None,
                    status_reset: None,
                    handshake: None,
                    auto_retry: Instant::now(),
                    navigator: None,
                    bluetooth: None,
                    opening: None,
                    telemetry: Instant::now(),
                };
                loop {
                    match rx.recv_timeout(Duration::from_millis(5)) {
                        Ok((command, reply)) => {
                            let result = worker
                                .command(command)
                                .map(|_| worker.snapshot())
                                .map_err(|e| e.to_string());
                            let _ = reply.send(result);
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            worker.disconnect();
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    worker.tick();
                }
            })?;
        Ok(Self { tx, workbench })
    }
    pub fn request(&self, command: Command) -> Result<Snapshot> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.tx
            .try_send((command, tx))
            .context("Keyboard service is busy")?;
        rx.recv_timeout(Duration::from_secs(5))
            .context("Keyboard service did not respond")?
            .map_err(anyhow::Error::msg)
    }
}

struct Worker {
    usb_blocked: Arc<AtomicBool>,
    api: HidApi,
    device: Option<Connection>,
    state: Snapshot,
    directory: PathBuf,
    ids: HashMap<Endpoint, i32>,
    next_id: i32,
    scan: Instant,
    foreground: Instant,
    last_app: Option<String>,
    smart_previous: Option<u8>,
    rgb_reset: Option<Instant>,
    status_reset: Option<Instant>,
    handshake: Option<Instant>,
    auto_retry: Instant,
    navigator: Option<crate::navigator::Tracker>,
    bluetooth: Option<transport::Discovery>,
    opening: Option<(mpsc::Receiver<Result<Connection>>, Arc<AtomicBool>)>,
    telemetry: Instant,
}
impl Worker {
    fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.state.clone();
        if let Some(tracker) = &self.navigator {
            snapshot.navigator = tracker.state.lock().unwrap().clone();
        }
        snapshot
    }
    fn scan(&mut self) -> Result<()> {
        self.api.refresh_devices()?;
        let connected = self.state.connected.as_ref().map(|d| d.id);
        self.state.devices = self
            .api
            .device_list()
            .filter_map(|info| {
                let model = Model::identify(info.vendor_id(), info.product_id())?;
                if info.usage_page() != protocol::USAGE_PAGE || info.usage() != protocol::USAGE {
                    return None;
                }
                let id = *self
                    .ids
                    .entry(Endpoint::Usb(info.path().to_owned()))
                    .or_insert_with(|| {
                        let id = self.next_id;
                        self.next_id += 1;
                        id
                    });
                Some(DeviceInfo {
                    id,
                    name: model.name().into(),
                    model,
                    pid: info.product_id(),
                    serial: info.serial_number().unwrap_or_default().into(),
                    connected: connected == Some(id),
                    transport: Transport::Usb,
                    bluetooth_id: None,
                    presence: "connected".into(),
                })
            })
            .collect();
        if self.state.config.bluetooth_enabled && !self.usb_blocked.load(Ordering::SeqCst) {
            if self.bluetooth.is_none() {
                self.bluetooth = Some(transport::Discovery::start(self.directory.clone())?);
            }
            let discovery = self
                .bluetooth
                .as_ref()
                .unwrap()
                .state
                .lock()
                .unwrap()
                .clone();
            self.state.bluetooth_error = discovery.error;
            for board in discovery.boards {
                let id = *self
                    .ids
                    .entry(Endpoint::Bluetooth(board.key.clone()))
                    .or_insert_with(|| {
                        let id = self.next_id;
                        self.next_id += 1;
                        id
                    });
                self.state.devices.push(DeviceInfo {
                    id,
                    name: board.name.unwrap_or_else(|| "Wireless Voyager".into()),
                    model: Model::WirelessVoyager,
                    pid: 0x1978,
                    serial: String::new(),
                    connected: connected == Some(id),
                    transport: Transport::Bluetooth,
                    bluetooth_id: Some(board.key),
                    presence: match board.presence {
                        zapp_ble::Presence::Connected => "connected",
                        zapp_ble::Presence::Nearby => "nearby",
                        zapp_ble::Presence::Paired => "paired",
                    }
                    .into(),
                });
            }
        } else {
            self.bluetooth = None;
            self.state.bluetooth_error = None;
        }
        self.scan = Instant::now();
        Ok(())
    }
    fn write(&self, command: u8, params: &[u8]) -> Result<()> {
        let device = self.device.as_ref().context("Connect a keyboard first")?;
        device.send(command, params)
    }
    fn require_paired(&self) -> Result<()> {
        ensure!(
            self.state.paired,
            "Keyboard is not paired. Finish pairing before changing its state."
        );
        Ok(())
    }
    fn rgb_supported(&self) -> Result<()> {
        self.require_paired()?;
        ensure!(
            self.state.connected.as_ref().is_some_and(
                |d| d.model != Model::Ergodox || matches!(d.pid, 0x2010 | 0x2020 | 0x2030)
            ),
            "RGB API control is unavailable on Teensy ErgoDox firmware"
        );
        Ok(())
    }
    fn connect(&mut self, id: Option<i32>) -> Result<()> {
        ensure!(
            !self.usb_blocked.load(Ordering::SeqCst),
            "Firmware flashing is using the keyboard. Wait until it finishes."
        );
        self.scan()?;
        ensure!(
            self.opening.is_none(),
            "Wait for the previous Bluetooth connection to finish closing"
        );
        let info=self.state.devices.iter().find(|d|id.is_none_or(|id|d.id==id)).cloned().context("No matching ZSA keyboard found. Connect it with a USB data cable and close Keymapp.")?;
        self.disconnect();
        let path = self
            .ids
            .iter()
            .find(|(_, n)| **n == info.id)
            .map(|(p, _)| p)
            .unwrap();
        match path.clone() {
            Endpoint::Usb(path) => {
                self.device = Some(Connection::usb(self.api.open_path(&path).context(
                    "Could not open keyboard. Close other keyboard tools and retry.",
                )?)?)
            }
            Endpoint::Bluetooth(key) => {
                let (tx, rx) = mpsc::channel();
                let cancelled = Arc::new(AtomicBool::new(false));
                let cancel = cancelled.clone();
                std::thread::spawn(move || {
                    let result = Connection::bluetooth(&key);
                    if cancel.load(Ordering::SeqCst) {
                        if let Ok(connection) = result {
                            connection.close();
                        }
                        return;
                    }
                    if let Err(mpsc::SendError(Ok(connection))) = tx.send(result) {
                        connection.close();
                    }
                });
                self.opening = Some((rx, cancelled));
            }
        }
        self.state.geometry = layout::geometry(info.model);
        self.state.firmware = info.serial.clone();
        self.state.connected = Some(DeviceInfo {
            connected: true,
            ..info
        });
        self.state.error = None;
        self.state.connecting = self.opening.is_some();
        self.handshake =
            Some(Instant::now() + Duration::from_secs(if self.state.connecting { 45 } else { 5 }));
        Ok(())
    }
    fn disconnect(&mut self) {
        self.navigator = None;
        if let Some((_, cancel)) = &self.opening {
            cancel.store(true, Ordering::SeqCst);
        }
        if self.device.is_some() {
            let _ = self.write(5, &[0]);
            let _ = self.write(10, &[0]);
            let _ = self.write(3, &[]);
        }
        if let Some(device) = self.device.take() {
            device.close();
        }
        self.state.connecting = self.opening.is_some();
        self.state.batteries = None;
        self.state.connected = None;
        self.state.paired = false;
        self.state.protocol = None;
        self.state.firmware.clear();
        self.state.pairing.clear();
        self.state.pressed.clear();
        self.state.layer = 0;
        self.state.layer_known = false;
        self.state.layout = None;
        self.state.geometry.clear();
        self.state.heatmap.clear();
        self.rgb_reset = None;
        self.status_reset = None;
        self.handshake = None;
        self.smart_previous = None;
        self.last_app = None;
        for device in &mut self.state.devices {
            device.connected = false;
        }
    }
    fn command(&mut self, command: Command) -> Result<()> {
        match command {
            Command::TrackNavigator { enabled } => {
                self.navigator = None;
                if enabled {
                    let device = self
                        .state
                        .connected
                        .as_ref()
                        .context("Connect the ZSA keyboard first")?;
                    ensure!(
                        self.state
                            .devices
                            .iter()
                            .filter(|d| d.pid == device.pid && d.transport == device.transport)
                            .count()
                            == 1,
                        "Connect only one keyboard of this model before tracking its pointing reports"
                    );
                    self.navigator = Some(crate::navigator::Tracker::start(
                        device.pid,
                        device.serial.clone(),
                    )?);
                }
            }
            Command::Snapshot => {}
            Command::Refresh => self.scan()?,
            Command::Connect { id } => self.connect(id)?,
            Command::Pair => {
                self.state.error = None;
                self.state.pairing.clear();
                self.write(1, &[0; 6])?;
                self.handshake = Some(Instant::now() + Duration::from_secs(60));
            }
            Command::Disconnect => {
                self.disconnect();
                self.auto_retry = Instant::now() + Duration::from_secs(10);
            }
            Command::SetLayer { layer, enabled } => {
                self.require_paired()?;
                let layer = protocol::layer(layer)?;
                if enabled && let Some(layout) = &self.state.layout {
                    ensure!(
                        layout.layers.iter().any(|l| l.position == layer),
                        "This layer is absent from the loaded layout"
                    );
                }
                self.write(4, &[enabled as u8, layer])?;
            }
            Command::SetRgb {
                led,
                red,
                green,
                blue,
                sustain,
            } => {
                self.rgb_supported()?;
                let color = [
                    protocol::byte(red, "Red")?,
                    protocol::byte(green, "Green")?,
                    protocol::byte(blue, "Blue")?,
                ];
                let duration = protocol::sustain(sustain)?;
                if let Some(led) = led {
                    let count = self.state.connected.as_ref().unwrap().model.leds();
                    ensure!(
                        (0..count as i32).contains(&led),
                        "LED index must be between 0 and {}",
                        count - 1
                    );
                }
                if duration == Some(Duration::ZERO) {
                    self.write(5, &[0])?;
                } else if let Some(led) = led {
                    self.write(6, &[led as u8, color[0], color[1], color[2]])?;
                } else {
                    self.write(9, &color)?;
                }
                self.rgb_reset = duration
                    .filter(|d| !d.is_zero())
                    .map(|d| Instant::now() + d);
            }
            Command::SetStatusLed { led, on, sustain } => {
                self.require_paired()?;
                ensure!(
                    (0..6).contains(&led),
                    "Status LED index must be between 0 and 5"
                );
                let duration = protocol::sustain(sustain)?;
                if duration == Some(Duration::ZERO) {
                    self.write(10, &[0])?;
                } else {
                    self.write(7, &[led as u8, on as u8])?;
                }
                self.status_reset = duration
                    .filter(|d| !d.is_zero())
                    .map(|d| Instant::now() + d);
            }
            Command::Brightness { increase } => {
                self.rgb_supported()?;
                self.write(8, &[increase as u8])?;
            }
            Command::RestoreRgb => {
                self.require_paired()?;
                self.write(5, &[0])?;
                self.rgb_reset = None;
            }
            Command::RestoreStatus => {
                self.require_paired()?;
                self.write(10, &[0])?;
                self.status_reset = None;
            }
            Command::SetConfig { config } => {
                config.validate()?;
                config.save(&self.directory.join("config.json"))?;
                if !config.bluetooth_enabled
                    && self
                        .state
                        .connected
                        .as_ref()
                        .is_some_and(|d| d.transport == Transport::Bluetooth)
                {
                    self.disconnect();
                }
                if !config.heatmap_enabled {
                    self.state.heatmap.clear();
                }
                if self.state.config.smart_layers_enabled
                    && !config.smart_layers_enabled
                    && let Some(previous) = self.smart_previous.take()
                    && let Err(e) = self.write(4, &[1, previous])
                {
                    self.state.error = Some(e.to_string());
                }
                self.state.config = config;
                self.last_app = None;
            }
            Command::ResetHeatmap => self.state.heatmap.clear(),
            Command::ApplyLayout { layout, model, pid } => {
                if layout.identity == self.state.firmware
                    && self
                        .state
                        .connected
                        .as_ref()
                        .is_some_and(|d| d.model == model && d.pid == pid)
                {
                    std::fs::write(
                        self.directory.join(layout_cache_file(model)),
                        serde_json::to_vec(&layout)?,
                    )?;
                    self.state.layout = Some(layout);
                }
            }
        }
        Ok(())
    }
    fn event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::ProtocolVersion(version) => {
                ensure!(
                    matches!(version, 4..=6),
                    "Unsupported Oryx protocol {version}; use firmware supporting protocol 4, 5 or 6"
                );
                self.state.protocol = Some(version);
                if version >= 6 && self.state.paired {
                    self.write(zapp_hid_proto::CMD_GET_TELEMETRY, &[])?;
                }
            }
            Event::FirmwareVersion {
                layout_id,
                revision_id,
            } => {
                self.state.firmware = format!("{layout_id}/{revision_id}");
                if let Some(device) = &self.state.connected
                    && let Ok(data) =
                        std::fs::read(self.directory.join(layout_cache_file(device.model)))
                    && let Ok(layout) = serde_json::from_slice::<Layout>(&data)
                    && layout.identity == self.state.firmware
                {
                    self.state.layout = Some(layout);
                }
            }
            Event::PairingSuccess => {
                self.state.paired = true;
                self.state.pairing.clear();
                self.handshake = None;
                self.state.error = None;
                if self.state.protocol.is_some_and(|v| v >= 6) {
                    self.write(zapp_hid_proto::CMD_GET_TELEMETRY, &[])?;
                }
            }
            Event::PairingInit | Event::PairingKeyInput => {}
            Event::PairingFail => {
                self.state.paired = false;
                self.handshake = None;
                self.state.error = Some("Pairing failed. Choose Pair to retry.".into());
            }
            Event::LayerChanged(layer) => {
                if layer < 32 {
                    self.state.layer = layer;
                    self.state.layer_known = true;
                }
            }
            Event::Key {
                column: col,
                row,
                pressed: down,
            } => {
                if !self
                    .state
                    .geometry
                    .iter()
                    .any(|k| k.row == row && k.col == col)
                {
                    return Ok(());
                }
                let key = format!("{row}:{col}");
                if down {
                    if !self.state.pressed.contains(&key) {
                        self.state.pressed.push(key);
                        if self.state.config.heatmap_enabled && self.state.layer_known {
                            *self
                                .state
                                .heatmap
                                .entry(format!("{}:{row}:{col}", self.state.layer))
                                .or_default() += 1;
                        }
                    }
                } else {
                    self.state.pressed.retain(|k| k != &key);
                }
            }
            Event::Error(code) => {
                self.state.error = Some(format!(
                    "Keyboard rejected a command (Oryx error {code}). This feature may be unavailable on its firmware."
                ))
            }
            Event::ToggleSmartLayer => {
                let mut config = self.state.config.clone();
                config.smart_layers_enabled = !config.smart_layers_enabled;
                self.command(Command::SetConfig { config })?;
            }
            Event::TriggerSmartLayer => self.last_app = None,
            Event::Telemetry(value) => {
                if self
                    .state
                    .connected
                    .as_ref()
                    .is_some_and(|d| d.model == Model::WirelessVoyager)
                {
                    self.state.batteries = Some(transport::Batteries {
                        left: value.left.into(),
                        right: value.right.into(),
                    });
                }
            }
            Event::Disconnected => {
                self.disconnect();
                self.state.error = Some(
                    "Keyboard disconnected. A wireless keyboard may be asleep or out of range."
                        .into(),
                );
            }
            _ => {}
        }
        Ok(())
    }
    fn tick(&mut self) {
        if let Some((rx, cancel)) = &self.opening {
            let cancelled = cancel.load(Ordering::SeqCst);
            match rx.try_recv() {
                Ok(result) => {
                    self.opening = None;
                    self.state.connecting = false;
                    match result {
                        Ok(connection)
                            if !cancelled && !self.usb_blocked.load(Ordering::SeqCst) =>
                        {
                            self.device = Some(connection)
                        }
                        Ok(connection) => connection.close(),
                        Err(error) => {
                            self.disconnect();
                            self.state.error = Some(error.to_string());
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.opening = None;
                    self.state.connecting = false;
                    if !cancelled {
                        self.disconnect();
                        self.state.error =
                            Some("Bluetooth connection ended before pairing completed.".into());
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.scan.elapsed() > Duration::from_secs(2) {
            if let Err(e) = self.scan() {
                self.state.error = Some(e.to_string());
            }
            if self.device.is_none()
                && self.opening.is_none()
                && !self.usb_blocked.load(Ordering::SeqCst)
                && self.state.config.auto_connect
                && Instant::now() >= self.auto_retry
            {
                self.auto_retry = Instant::now() + Duration::from_secs(5);
                if !self.state.devices.is_empty()
                    && let Err(e) = self.connect(None)
                {
                    self.state.error = Some(e.to_string());
                }
            }
        }
        if let Some(device) = &self.device {
            match device.receive() {
                Ok(None) => {}
                Ok(Some(event)) => {
                    if let Err(e) = self.event(event) {
                        self.state.error = Some(e.to_string());
                        self.disconnect();
                    }
                }
                Err(e) => {
                    self.state.error = Some(format!("Keyboard disconnected: {e}"));
                    self.disconnect();
                }
            }
        }
        if self.state.paired
            && self.state.protocol.is_some_and(|v| v >= 6)
            && self
                .state
                .connected
                .as_ref()
                .is_some_and(|d| d.model == Model::WirelessVoyager)
            && self.telemetry.elapsed() > Duration::from_secs(15)
        {
            self.telemetry = Instant::now();
            let _ = self.write(zapp_hid_proto::CMD_GET_TELEMETRY, &[]);
        }
        if self
            .handshake
            .is_some_and(|deadline| Instant::now() > deadline)
        {
            self.state.error = Some(
                "Keyboard did not finish pairing. Close Keymapp and try connecting again.".into(),
            );
            self.disconnect();
        }
        for (expired, command) in [
            (
                self.rgb_reset.is_some_and(|t| Instant::now() >= t),
                Command::RestoreRgb,
            ),
            (
                self.status_reset.is_some_and(|t| Instant::now() >= t),
                Command::RestoreStatus,
            ),
        ] {
            if expired && let Err(e) = self.command(command) {
                self.state.error = Some(e.to_string());
            }
        }
        if self.foreground.elapsed() >= Duration::from_millis(500) {
            self.foreground = Instant::now();
            let app = foreground::bundle_id();
            self.state.foreground_app = app.clone();
            if self.state.config.smart_layers_enabled
                && self.state.paired
                && self.state.layer_known
                && app != self.last_app
            {
                let rule = self.state.config.smart_layers.iter().find(|r| {
                    Some(&r.bundle_id) == app.as_ref()
                        && self.state.firmware.split('/').next() == Some(r.layout.as_str())
                });
                let target = if let Some(rule) = rule {
                    self.smart_previous.get_or_insert(self.state.layer);
                    Some(rule.layer)
                } else {
                    self.smart_previous.take()
                };
                if let Some(layer) = target
                    && let Err(e) = self.write(4, &[1, layer])
                {
                    self.state.error = Some(e.to_string());
                }
                self.last_app = app;
            }
        }
    }
}

fn layout_cache_file(model: Model) -> &'static str {
    // Both Voyager defaults report default/latest, but their key definitions differ.
    if model == Model::WirelessVoyager {
        "layout-wireless-voyager.json"
    } else {
        "layout.json"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wired_and_wireless_defaults_never_share_the_live_layout_cache() {
        assert_ne!(
            layout_cache_file(Model::Voyager),
            layout_cache_file(Model::WirelessVoyager)
        );
    }
}
