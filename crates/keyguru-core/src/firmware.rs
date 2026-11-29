use crate::{protocol::Model, workbench::Workbench};
use anyhow::{Result, ensure};
use nusb::MaybeFuture;
use std::time::{Duration, Instant};
use zapp_core::{
    FlashProgress,
    device::{BootloaderDevice, ids},
    firmware::Firmware,
};

pub enum Image {
    Keyboard(Firmware),
    Radio(zapp_update::Bundle),
}
impl Image {
    pub fn parse(
        bytes: &[u8],
        extension: &str,
        model: Model,
        pid: u16,
        transport: crate::Transport,
    ) -> Result<Self> {
        ensure!(
            transport == crate::Transport::Usb || model == Model::WirelessVoyager,
            "Bluetooth flashing requires a Wireless Voyager"
        );
        if extension.eq_ignore_ascii_case("zsab") || bytes.starts_with(b"ZSAB") {
            ensure!(
                model == Model::WirelessVoyager,
                "Radio bundles are only supported for Wireless Voyager"
            );
            return Ok(Self::Radio(zapp_update::parse_bundle(
                bytes,
                "selected radio firmware",
            )?));
        }
        let firmware = zapp_core::firmware::load_firmware_from_bytes(bytes)?;
        validate_target(&firmware, model, pid)?;
        ensure!(
            transport == crate::Transport::Usb || matches!(firmware, Firmware::DfuBinary { .. }),
            "Bluetooth flashing needs a single ZSA-suffixed BIN file"
        );
        Ok(Self::Keyboard(firmware))
    }
    pub fn install(
        self,
        workbench: &Workbench,
        model: Model,
        pid: u16,
        transport: crate::Transport,
        device: Option<String>,
    ) -> Result<()> {
        if let Self::Keyboard(firmware) = self {
            if transport == crate::Transport::Usb {
                return flash(workbench, firmware, model, pid);
            }
            let Firmware::DfuBinary { data, .. } = firmware else {
                unreachable!()
            };
            workbench.progress("writing",0.0,"Connecting over Bluetooth. Keep the Mac awake and both halves powered on until the update finishes.".into())?;
            let options = zapp_update::Options {
                device,
                ..Default::default()
            };
            zapp_update::ble::flash_stm32(&data, &options, &mut |event| {
                update_progress(workbench, event)
            })?;
        } else if let Self::Radio(bundle) = self {
            // The paired update includes rollback and confirmation; don't interrupt that transaction.
            workbench.progress("writing",0.0,"Updating the radio firmware on both halves. Keep the Mac awake and both halves powered on.".into())?;
            let options = zapp_update::Options {
                device,
                ..Default::default()
            };
            let mut events = |event| update_progress(workbench, event);
            match transport {
                crate::Transport::Usb => {
                    zapp_update::wired::update_bundle(&bundle, &options, &mut events)?
                }
                crate::Transport::Bluetooth => {
                    zapp_update::ble::update_bundle(&bundle, &options, &mut events)?
                }
            };
        }
        workbench.progress(
            "resetting",
            1.0,
            "Firmware installed. Waiting for the keyboard to reconnect.".into(),
        )
    }
}

fn update_progress(workbench: &Workbench, event: zapp_update::Event) {
    use zapp_update::{Event, Phase};
    let (progress, message) = match event {
        Event::Wait(wait) => (0.0, wait.message().to_string()),
        Event::Phase(phase) => (
            0.0,
            match phase {
                Phase::Connecting => "Connecting to the keyboard…".into(),
                Phase::Reading => "Checking the firmware and battery levels…".into(),
                Phase::OpeningSession | Phase::Declaring => {
                    "Preparing both halves for the update…".into()
                }
                Phase::Writing(half) => format!("Writing firmware to the {half:?} half…"),
                Phase::Restarting(half) => format!("Restarting the {half:?} half…"),
                Phase::WaitingForRight => "Waiting for the right half to restart…".into(),
                Phase::Verifying => "Verifying both halves…".into(),
                Phase::Confirming | Phase::Confirmed => {
                    "Confirming the firmware on both halves…".into()
                }
                Phase::Reverting => "Restoring the previous radio firmware…".into(),
                Phase::WaitingForKeyboard => "Waiting for the keyboard to reconnect…".into(),
            },
        ),
        Event::Transfer(chip, progress) => {
            let value = match progress {
                FlashProgress::Writing {
                    bytes_written,
                    total_bytes,
                } => bytes_written as f64 / total_bytes.max(1) as f64,
                FlashProgress::Erasing {
                    bytes_erased,
                    total_bytes,
                } => bytes_erased as f64 / total_bytes.max(1) as f64,
                FlashProgress::Resetting | FlashProgress::Complete => 1.0,
            };
            (
                value,
                format!("Updating {chip:?}. Keep both halves powered on."),
            )
        }
        Event::Reverting(half, step) => (0.0, format!("Restoring the {half:?} half: {step:?}")),
        _ => return,
    };
    let _ = workbench.progress("writing", progress, message);
}

pub fn validate_target(firmware: &Firmware, model: Model, pid: u16) -> Result<()> {
    let valid = |vid: u16, fw_pid: u16| {
        let identified =
            Model::identify(vid, fw_pid).or_else(|| {
                match ids::keyboard_for_bootloader(vid, fw_pid) {
                    Some(ids::Keyboard::Voyager) => Some(Model::Voyager),
                    Some(ids::Keyboard::WirelessVoyager) => Some(Model::WirelessVoyager),
                    Some(ids::Keyboard::Moonlander) => Some(Model::Moonlander),
                    Some(ids::Keyboard::ErgodoxEz) => Some(Model::Ergodox),
                    Some(ids::Keyboard::PlanckEz) => Some(Model::Planck),
                    None => None,
                }
            });
        identified == Some(model)
            && (fw_pid == pid
                || matches!(
                    (pid, fw_pid),
                    (0x1977, 0x0791)
                        | (0x1978, 0x0792)
                        | (0x1972, 0x2003)
                        | (0x2010, 0x2000)
                        | (0x2020, 0x2001)
                        | (0x2030, 0x2002)
                ))
    };
    match firmware {
        Firmware::DfuBinary {
            vid, pid: fw_pid, ..
        } => ensure!(
            valid(*vid, *fw_pid),
            "Firmware suffix does not identify the selected keyboard and revision. Use a ZSA-suffixed firmware file."
        ),
        Firmware::IgnitionDual { primary, alternate } => ensure!(
            valid(primary.vid, primary.pid) || valid(alternate.vid, alternate.pid),
            "Neither firmware image matches this keyboard revision"
        ),
        Firmware::IntelHex { .. } => ensure!(
            model == Model::Ergodox && matches!(pid, 0x1307 | 0x4974..=0x4976),
            "HEX files are only supported for the original Teensy ErgoDox EZ. Verify the firmware was built for your exact variant."
        ),
    }
    Ok(())
}
pub fn flash(workbench: &Workbench, firmware: Firmware, model: Model, pid: u16) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        ensure!(!workbench.cancelled(), "Flash cancelled before writing");
        ensure!(
            Instant::now() < deadline,
            "No matching bootloader appeared within 60 seconds. Press the physical reset button, then try again."
        );
        let candidates: Vec<_> = nusb::list_devices()
            .wait()?
            .filter(|d| ids::identify_bootloader(d.vendor_id(), d.product_id()).is_some())
            .collect();
        // Generic DFU devices carry no model identity. Require the sole bootloader plus an exact firmware suffix.
        ensure!(
            candidates.len() <= 1,
            "More than one bootloader is connected. Disconnect the others before flashing."
        );
        if let Some(info) = candidates.into_iter().next() {
            let vid = info.vendor_id();
            let boot_pid = info.product_id();
            let kind = ids::identify_bootloader(vid, boot_pid).unwrap();
            let expected = match pid {
                0x1977 => Some(0x0791),
                0x1978 => Some(0x0792),
                0x1972 => Some(0x2003),
                0x2010 => Some(0x2000),
                0x2020 => Some(0x2001),
                0x2030 => Some(0x2002),
                _ => None,
            };
            if let Some(expected) = expected {
                ensure!(
                    vid == 0x3297 && boot_pid == expected,
                    "The bootloader does not match the selected hardware revision"
                );
            } else if model == Model::Ergodox {
                ensure!(
                    vid == 0x16c0 && boot_pid == 0x0478,
                    "Expected the original ErgoDox EZ HALFKAY bootloader"
                );
            } else {
                ensure!(
                    vid == 0x0483 && boot_pid == 0xdf11,
                    "Expected the selected keyboard’s STM32 DFU bootloader"
                );
            }
            let device = BootloaderDevice {
                device: info.open().wait()?,
                vid,
                pid: boot_pid,
                kind,
                keyboard: ids::keyboard_for_bootloader(vid, boot_pid),
            };
            workbench.progress(
                "erasing",
                0.0,
                "Writing firmware. Keep the keyboard connected.".into(),
            )?;
            zapp_core::flash::flash_device(&device, &firmware, &|progress| {
                let (phase, value) = match progress {
                    FlashProgress::Erasing {
                        bytes_erased,
                        total_bytes,
                    } => ("erasing", bytes_erased as f64 / total_bytes.max(1) as f64),
                    FlashProgress::Writing {
                        bytes_written,
                        total_bytes,
                    } => ("writing", bytes_written as f64 / total_bytes.max(1) as f64),
                    FlashProgress::Resetting => ("resetting", 1.0),
                    FlashProgress::Complete => ("complete", 1.0),
                };
                let _ = workbench.progress(
                    phase,
                    value,
                    if phase == "complete" {
                        "Firmware installed. Reconnect the keyboard."
                    } else {
                        "Keep the keyboard connected until flashing finishes."
                    }
                    .into(),
                );
            })?;
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_cross_model_and_cross_revision_images() {
        let fw = Firmware::DfuBinary {
            data: vec![0; 16],
            vid: 0x3297,
            pid: 0x0791,
        };
        assert!(validate_target(&fw, Model::Voyager, 0x1977).is_ok());
        assert!(validate_target(&fw, Model::Voyager, 0x1978).is_err());
        assert!(validate_target(&fw, Model::Moonlander, 0x1969).is_err());
        let generic = Firmware::DfuBinary {
            data: vec![0; 16],
            vid: 0x0483,
            pid: 0xdf11,
        };
        assert!(validate_target(&generic, Model::Moonlander, 0x1969).is_err());
        let wireless = Firmware::DfuBinary {
            data: vec![0; 32],
            vid: 0x3297,
            pid: 0x0792,
        };
        assert!(validate_target(&wireless, Model::WirelessVoyager, 0x1978).is_ok());
        assert!(validate_target(&wireless, Model::Voyager, 0x1977).is_err());
        assert!(validate_target(&fw, Model::WirelessVoyager, 0x1978).is_err());
    }
    #[test]
    fn wireless_flash_validation_runs_before_opening_any_transport() {
        use crate::Transport;
        assert!(
            Image::parse(
                b"ZSABinvalid",
                "zsab",
                Model::Voyager,
                0x1977,
                Transport::Usb
            )
            .is_err()
        );
        assert!(
            Image::parse(
                b"ZSABinvalid",
                "zsab",
                Model::WirelessVoyager,
                0x1978,
                Transport::Bluetooth
            )
            .is_err()
        );
        assert!(
            Image::parse(
                &[0; 32],
                "bin",
                Model::WirelessVoyager,
                0x1978,
                Transport::Bluetooth
            )
            .is_err()
        );
        let mut bytes = vec![0xaa; 32];
        bytes.extend_from_slice(&[
            0, 0, 0x92, 7, 0x97, 0x32, 0, 0, b'U', b'F', b'D', 16, 0, 0, 0, 0,
        ]);
        assert!(
            Image::parse(
                &bytes,
                "bin",
                Model::WirelessVoyager,
                0x1978,
                Transport::Bluetooth
            )
            .is_ok()
        );
        assert!(Image::parse(&bytes, "bin", Model::Voyager, 0x1977, Transport::Usb).is_err());
    }
}
