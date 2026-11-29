# Wireless Voyager

Implemented against ZSA's public sources checked on 2026-11-29. Wireless Voyager is a distinct target, not a classic Voyager MCU variant.

| Contract | Wireless Voyager |
| --- | --- |
| Runtime VID:PID | `3297:1978` |
| Bootloader VID:PID | `3297:0792`, Ignition V2 |
| STM32 application base | `0x08004000` |
| QMK target | `zsa/wireless_voyager`, with `zsa/wireless` |
| Oryx geometry / URL | `wireless-voyager` |
| KeyGuru JSON model | `wireless_voyager` |
| Matrix | Same 52 logical key positions and QMK argument order as classic Voyager |
| Display | Independently calibrated 1:1 drawing, including battery housings |
| Oryx protocol | 6, with continued support for classic protocols 4 and 5 |

## Connecting

USB works through the existing HID transport. Bluetooth uses ZSA's `zapp-ble` CoreBluetooth backend on macOS, with the same shared Oryx codec and service state. GATT sends 32 protocol bytes; USB writes prepend report ID zero. Connection attempts and discovery run outside the service's command loop.

Pair the keyboard in macOS Bluetooth Settings, then enable **Discover Bluetooth keyboards** in KeyGuru's Service page. Discovery defaults off, including for upgraded service configurations. Both the native app and independently launched daemon declare their Bluetooth usage description; macOS controls access. Bonded ZSA peripheral UUIDs are remembered in the private service directory for discovery after restart. Tokens and typing history are not stored there.

The connection list and CLI distinguish USB and Bluetooth. A physical board may have an entry for each transport; KeyGuru does not guess that two independently enumerated endpoints are the same board. Automatic connection prefers the USB enumeration. Close competing keyboard clients: the firmware allows one live Oryx session, and the newest client can take ownership.

The native live view shows battery percentage and charging state for each half from protocol telemetry, refreshed every 15 seconds. Unavailable readings remain unknown, distinct from 0% and not charging. The CLI's JSON status includes transport and per-half battery state. Existing layer/RGB/Smart Layer commands and the optional original KeyboardService API use the selected connection. Heatmap counts still clear on disconnect, including sleep or loss of range. Automatic reconnection requires the existing Auto-connect preference.

## Layouts and Oryx

Select Wireless Voyager when creating/importing a layout. Imports, account-library matching, build uploads, firmware downloads and Oryx links use `wireless-voyager`. Owned imported layouts retain their ID. Use Oryx's **Migrate to Wireless** once for a wired layout, then import the resulting wireless layout; KeyGuru refuses a geometry mismatch instead of copying or overwriting it. Legacy drafts that incorrectly called PID `1978` a Voyager variant are migrated in place while retaining their layout identity, keys and metadata. Any incompatible prepared firmware is invalidated.

The key picker exposes `BLE_MENU` / `BT_MENU` and `ZSA_SHIP_MODE` / `ZSA_SHP` for Wireless Voyager, with Bluetooth/power icons. These keys are unavailable with an explanation on wired targets. Local generation includes the wireless module and accepts Oryx's firmware-generation metadata. Imported configuration is preserved for cloud builds; the wireless target sets the current-generation `qmk24` flag used by ZSA’s public default. No guessed Oryx power-setting fields are added; firmware sleep defaults and advanced radio tuning remain with ZSA's firmware/Oryx controls.

Classic and wireless default layouts can both identify themselves as `default/latest`. Their live caches are separate, and an asynchronous layout result must still match the connected model and PID before it is applied.

## Updating firmware

Layout Studio downloads the Oryx-built layout BIN after checksum and exact-target validation. Its Flash action uses Bluetooth when the matching active keyboard is connected over Bluetooth; otherwise it uses USB boot mode. The separate Flash page accepts explicit firmware files and, for Wireless Voyager, a USB/Bluetooth choice and a specific discovered Bluetooth device.

- **BIN** updates the STM32 keyboard/layout firmware. A ZSA suffix must identify the selected runtime PID or bootloader PID. Classic Voyager images, unsuffixed binaries, and ambiguous dual images over Bluetooth are rejected before starting the update.
- **ZSAB** updates the paired radio firmware on both halves. Parsing, minimum 30% charge checks, sequencing, verification and rollback use `zapp-update`; it is not interpreted as a layout BIN. Obtain the bundle from ZSA. KeyGuru does not automatically fetch or install radio releases.

USB layout updates retain the cancellable 60-second wait for the physical reset button. Bluetooth and paired radio transactions are non-cancellable after admission, including their connection/verification stages, because the upstream Bluetooth update path does not support cancellation. Keep both halves powered on and the Mac awake. The service releases the live connection and blocks reconnection throughout every update. No changes to physical firmware are performed by the automated tests.

Navigator assignments work with the wireless layout and its existing firmware modules. Advanced macOS trackpad behavior remains delegated to ZSA's Navigator companion app; no untested gesture engine was enabled.

## Evidence and limits

- [Zapp transport, shared codec and update implementation at the pinned commit](https://github.com/zsa/zapp/tree/b05dc121c9028b30cb5c30177f45e50ec083f0dc).
- [Wireless keyboard metadata](https://github.com/zsa/qmk_firmware/tree/firmware25/keyboards/zsa/wireless_voyager), [wireless keycodes and power configuration](https://github.com/zsa/qmk_modules/tree/main/wireless), and [Oryx protocol](https://github.com/zsa/qmk_modules/tree/main/oryx).
- A public read-only Oryx GraphQL query confirmed default layout `lBoXe`, revision `40VDPq`, geometry `wireless-voyager` and config `qmk24: true`. Its revision `model: v1` describes the revision schema, not the keyboard model. No account mutations were used for this verification.
- [Official 1:1 drawing](https://www.zsa.io/assets/wireless-voyager/1-1.pdf), pages 3–4, with source SHA-256 and per-half registrations in the bundled blueprint profile. Native overlays pass the same one-pixel boundary tolerance as the other measured boards.

Tests cover USB/BLE framing, protocol 6, unknown versus empty batteries, target separation, draft migration, wireless keycodes/module generation, wireless Oryx geometry and ID reuse, native decoding/shape reprojection, and independent daemon/API compatibility. Minimal and optional local-build configurations compile. A signed macOS release is built. Bluetooth pairing, sleep/wake, battery accuracy, radio rollback and actual flashing remain unverified on physical Wireless Voyager hardware. A live native interaction pass was unavailable because the Mac was locked; offscreen native rendering was verified.
