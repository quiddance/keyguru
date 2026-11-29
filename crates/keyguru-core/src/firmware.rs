use crate::{protocol::Model, workbench::Workbench};
use anyhow::{Result, ensure};
use nusb::MaybeFuture;
use std::time::{Duration, Instant};
use zapp_core::{
    FlashProgress,
    device::{BootloaderDevice, ids},
    firmware::Firmware,
};

pub fn validate_target(firmware: &Firmware, model: Model, pid: u16) -> Result<()> {
    let valid = |vid: u16, fw_pid: u16| {
        let identified =
            Model::identify(vid, fw_pid).or_else(|| {
                match ids::keyboard_for_bootloader(vid, fw_pid) {
                    Some(ids::Keyboard::Voyager) => Some(Model::Voyager),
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
                        | (0x1978, 0x1791)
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
                0x1978 => Some(0x1791),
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
    }
}
