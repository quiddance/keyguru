use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

pub const REPORT_SIZE: usize = 32;
pub const USAGE_PAGE: u16 = 0xff60;
pub const USAGE: u16 = 0x61;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    Voyager,
    WirelessVoyager,
    Moonlander,
    Ergodox,
    Planck,
}

impl Model {
    pub fn identify(vid: u16, pid: u16) -> Option<Self> {
        if vid != 0x3297 && vid != 0xfeed {
            return None;
        }
        match pid {
            0x1977 => Some(Self::Voyager),
            0x1978 => Some(Self::WirelessVoyager),
            0x1969 | 0x1972 => Some(Self::Moonlander),
            0x1307 | 0x4974..=0x4976 | 0x2010 | 0x2020 | 0x2030 => Some(Self::Ergodox),
            0x6060 | 0xc6ce | 0xc6cf => Some(Self::Planck),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Voyager => "Voyager",
            Self::WirelessVoyager => "Wireless Voyager",
            Self::Moonlander => "Moonlander",
            Self::Ergodox => "ErgoDox EZ",
            Self::Planck => "Planck EZ",
        }
    }
    pub fn geometry(self, pid: u16) -> &'static str {
        match self {
            Self::Voyager => "voyager",
            Self::WirelessVoyager => "wireless-voyager",
            Self::Moonlander => "moonlander",
            Self::Ergodox if matches!(pid, 0x2010 | 0x2020 | 0x2030) => "ergodox-ez-st",
            Self::Ergodox => "ergodox-ez",
            Self::Planck => "planck-ez",
        }
    }
    pub fn leds(self) -> u8 {
        match self {
            Self::Voyager | Self::WirelessVoyager => 52,
            Self::Moonlander => 72,
            Self::Ergodox => 76,
            Self::Planck => 47,
        }
    }
}

pub fn report(command: u8, params: &[u8]) -> [u8; 33] {
    assert!(params.len() < REPORT_SIZE);
    let mut report = [0; 33];
    report[1] = command;
    report[2..2 + params.len()].copy_from_slice(params);
    report
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Firmware(String),
    PairingInput(Vec<u8>),
    PairingKey(u8, u8),
    PairingFailed,
    Paired,
    Layer(u8),
    Key { col: u8, row: u8, down: bool },
    RgbControl(bool),
    StatusControl(bool),
    ToggleSmart,
    TriggerSmart,
    Protocol(u8),
    Error(u8),
    Other,
}

pub fn decode(data: &[u8]) -> Result<Event> {
    ensure!(
        data.len() == REPORT_SIZE,
        "Expected a 32-byte HID report, received {}",
        data.len()
    );
    Ok(match data[0] {
        0 => Event::Firmware(
            String::from_utf8_lossy(
                &data[1..]
                    .iter()
                    .copied()
                    .take_while(|b| *b != 0 && *b != 0xfe)
                    .collect::<Vec<_>>(),
            )
            .into(),
        ),
        1 => Event::PairingInput(
            data[1..]
                .iter()
                .copied()
                .take_while(|b| *b != 0xfe)
                .collect(),
        ),
        2 => Event::PairingKey(data[1], data[2]),
        3 => Event::PairingFailed,
        4 => Event::Paired,
        5 => Event::Layer(data[1]),
        6 | 7 => Event::Key {
            col: data[1],
            row: data[2],
            down: data[0] == 6,
        },
        8 => Event::RgbControl(data[1] != 0),
        9 => Event::ToggleSmart,
        10 => Event::TriggerSmart,
        11 => Event::StatusControl(data[1] != 0),
        0xfd | 0xfe => Event::Protocol(data[1]),
        0xff => Event::Error(data[1]),
        _ => Event::Other,
    })
}

pub fn byte(value: i32, field: &str) -> Result<u8> {
    u8::try_from(value).map_err(|_| anyhow::anyhow!("{field} must be between 0 and 255"))
}
pub fn layer(value: i32) -> Result<u8> {
    ensure!((0..32).contains(&value), "Layer must be between 0 and 31");
    Ok(value as u8)
}
pub fn sustain(value: i32) -> Result<Option<std::time::Duration>> {
    match value {
        -1 | 0 => Ok(None),
        1 => Ok(Some(std::time::Duration::ZERO)),
        2..=86_400_000 => Ok(Some(std::time::Duration::from_millis(value as u64))),
        _ => bail!("Sustain must be 0 (hold), 1 (restore), or 2–86400000 milliseconds"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wire_encoding_and_boundaries() {
        assert_eq!(&report(4, &[1, 7])[..5], &[0, 4, 1, 7, 0]);
        assert!(decode(&[6, 3]).is_err());
        let mut packet = [0; 32];
        packet[..4].copy_from_slice(&[6, 3, 5, 0xfe]);
        assert_eq!(
            decode(&packet).unwrap(),
            Event::Key {
                col: 3,
                row: 5,
                down: true
            }
        );
        assert!(layer(-1).is_err());
        assert!(layer(32).is_err());
        assert!(byte(256, "red").is_err());
        assert_eq!(sustain(0).unwrap(), None);
        assert!(sustain(-2).is_err());
        assert_eq!(Model::identify(0x1234, 0x1977), None);
        assert_eq!(Model::identify(0x3297, 0x1977), Some(Model::Voyager));
        assert_eq!(
            Model::identify(0x3297, 0x1978),
            Some(Model::WirelessVoyager)
        );
        assert_eq!(Model::WirelessVoyager.geometry(0x1978), "wireless-voyager");
        assert_eq!(
            serde_json::to_value(Model::WirelessVoyager).unwrap(),
            "wireless_voyager"
        );
        for opcode in [0xfd, 0xfe] {
            packet.fill(0);
            packet[..3].copy_from_slice(&[opcode, 6, 0xfe]);
            assert_eq!(decode(&packet).unwrap(), Event::Protocol(6));
        }
    }
}
