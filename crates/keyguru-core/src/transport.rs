use crate::protocol;
use anyhow::{Context, Result, ensure};
use hidapi::HidDevice;
use serde::{Deserialize, Serialize};
use std::{
    ffi::CString,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use zapp_hid_proto::HidEvent;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    #[default]
    Usb,
    Bluetooth,
}

#[derive(Clone, Hash, PartialEq, Eq)]
pub enum Endpoint {
    Usb(CString),
    Bluetooth(String),
}

pub enum Connection {
    Usb(HidDevice),
    Bluetooth(zapp_core::hid::HidConnection),
}
impl Connection {
    pub fn usb(device: HidDevice) -> Result<Self> {
        device.set_blocking_mode(false)?;
        let connection = Self::Usb(device);
        connection.send(0, &[])?;
        Ok(connection)
    }
    pub fn bluetooth(key: &str) -> Result<Self> {
        let connection = Self::Bluetooth(zapp_ble::oryx::open(Some(key))?);
        // Custom firmware need not supply an Oryx layout identifier to finish pairing.
        connection.send(1, &[0; 6])?;
        connection.send(0xfe, &[])?;
        Ok(connection)
    }
    pub fn send(&self, command: u8, params: &[u8]) -> Result<()> {
        match self {
            Self::Usb(device) => ensure!(
                device.write(&protocol::report(command, params))? == 33,
                "Incomplete HID write"
            ),
            Self::Bluetooth(connection) => {
                ensure!(!connection.is_closed(), "Bluetooth connection closed");
                connection.send(command, params);
            }
        }
        Ok(())
    }
    pub fn receive(&self) -> Result<Option<HidEvent>> {
        match self {
            Self::Usb(device) => {
                let mut data = [0; 32];
                let count = device.read_timeout(&mut data, 1)?;
                if count == 0 {
                    return Ok(None);
                }
                let (event, replies) = zapp_hid_proto::process_packet(&data[..count]);
                for (command, params) in replies {
                    self.send(command, &params)?;
                }
                if data[0] == 0 && event.is_none() {
                    self.send(1, &[0; 6])?;
                    self.send(0xfe, &[])?;
                }
                Ok(event)
            }
            Self::Bluetooth(connection) => Ok(connection
                .try_recv()
                .or_else(|| connection.is_closed().then_some(HidEvent::Disconnected))),
        }
    }
    pub fn close(self) {
        if let Self::Bluetooth(connection) = self {
            connection.close();
        }
    }
}

#[derive(Clone, Default)]
pub struct DiscoveryState {
    pub boards: Vec<zapp_ble::BleBoard>,
    pub error: Option<String>,
}
pub struct Discovery {
    pub state: Arc<Mutex<DiscoveryState>>,
    stop: Arc<AtomicBool>,
}
impl Discovery {
    pub fn start(directory: PathBuf) -> Result<Self> {
        let state = Arc::new(Mutex::new(DiscoveryState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let output = state.clone();
        let stopped = stop.clone();
        std::thread::Builder::new().name("bluetooth-discovery".into()).spawn(move||{
            let result=(||->Result<()> {
                let path=directory.join("bluetooth-devices.json");
                let mut known:Vec<String>=match std::fs::read(&path) {
                    Ok(data)=>{ensure!(data.len()<=150_000,"Bluetooth device memory is too large");serde_json::from_slice(&data).context("Cannot read saved Bluetooth devices")?},
                    Err(error) if error.kind()==std::io::ErrorKind::NotFound=>vec![],
                    Err(error)=>return Err(error.into()),
                };
                ensure!(known.len()<=256 && known.iter().all(|k| !k.is_empty() && k.len()<=512),"Invalid saved Bluetooth devices");
                let mut backend=None;
                while !stopped.load(Ordering::SeqCst) {
                    if backend.is_none() {backend=zapp_ble::backend::for_platform(&known);}
                    if let Some(backend)=backend.as_mut() {
                        match backend.sightings() {
                            Ok(sightings)=>{
                                let boards:Vec<_>=sightings.iter().filter_map(zapp_ble::BleBoard::from_sighting)
                                    .filter(|b|b.keyboard==Some(zapp_core::device::ids::Keyboard::WirelessVoyager)).collect();
                                let mut updated=known.clone();
                                for board in &boards {if updated.len()<256 && sightings.iter().any(|s|s.key==board.key && s.paired) && !updated.contains(&board.key) {updated.push(board.key.clone());}}
                                let mut error=None;
                                if updated!=known {
                                    let saved=(||->Result<()> {std::fs::write(path.with_extension("pending"),serde_json::to_vec(&updated)?)?;std::fs::rename(path.with_extension("pending"),&path)?;Ok(())})();
                                    match saved {Ok(())=>known=updated,Err(e)=>error=Some(format!("Could not remember Bluetooth keyboards: {e}"))}
                                }
                                *output.lock().unwrap()=DiscoveryState{boards,error};
                            }
                            Err(error)=>output.lock().unwrap().error=Some(error.to_string()),
                        }
                        backend.wait_for_change(Duration::from_secs(3));
                    } else {
                        output.lock().unwrap().error=Some("No Bluetooth adapter is available. Check Bluetooth in System Settings.".into());
                        std::thread::sleep(Duration::from_secs(3));
                    }
                }
                Ok(())
            })();
            if let Err(error)=result {output.lock().unwrap().error=Some(error.to_string());}
        })?;
        Ok(Self { state, stop })
    }
}
impl Drop for Discovery {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Battery {
    pub level: Option<u8>,
    pub charging: Option<bool>,
    pub usb: Option<bool>,
}
impl From<zapp_hid_proto::BatteryReading> for Battery {
    fn from(value: zapp_hid_proto::BatteryReading) -> Self {
        Self {
            level: value.level,
            charging: value.charging,
            usb: value.usb,
        }
    }
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct Batteries {
    pub left: Battery,
    pub right: Battery,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_codec_handshakes_protocol_six_over_either_transport() {
        let packet = zapp_hid_proto::encode_packet(0, b"layout/revision");
        let (event, replies) = zapp_hid_proto::process_packet(&packet);
        assert!(matches!(event, Some(HidEvent::FirmwareVersion { .. })));
        assert_eq!(replies, vec![(1, vec![0; 6]), (0xfe, vec![])]);
        for opcode in [0xfd, 0xfe] {
            let packet = zapp_hid_proto::encode_packet(opcode, &[6]);
            assert_eq!(
                zapp_hid_proto::process_packet(&packet).0,
                Some(HidEvent::ProtocolVersion(6))
            );
        }
        let ble = zapp_hid_proto::encode_packet(4, &[1, 7]);
        assert_eq!(&protocol::report(4, &[1, 7])[1..], &ble);
    }
    #[test]
    fn unknown_batteries_are_not_reported_as_empty_or_charging() {
        let unknown =
            serde_json::to_value(Battery::from(zapp_hid_proto::BatteryReading::default())).unwrap();
        assert!(unknown["level"].is_null());
        assert!(unknown["charging"].is_null());
        let empty = Battery::from(zapp_hid_proto::BatteryReading {
            level: Some(0),
            charging: Some(false),
            ..Default::default()
        });
        assert_eq!(empty.level, Some(0));
        assert_eq!(empty.charging, Some(false));
    }
}
