# Libraries and acknowledgments

The app's **Acknowledgments** page provides a searchable inventory with versions, project links and full license notices. [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) contains the same inventory and texts for distribution. Both files cover all locked packages, including build, test, optional and other-platform dependencies; they are deliberately broader than any single compiled binary.

| Main component | Purpose | License |
| --- | --- | --- |
| HIDAPI / hidapi-rs | Native USB HID transport | HIDAPI BSD option; Rust wrapper MIT |
| Tokio | Service runtime and sockets | MIT |
| Tonic / Prost | Published ZSA gRPC API and Protobuf messages | MIT / Apache-2.0 |
| Serde / serde_json | Settings, control messages and lossless Oryx key data | MIT OR Apache-2.0 |
| Reqwest / Rustls | Oryx imports, private build uploads and firmware downloads over HTTPS | MIT OR Apache-2.0; Rustls Apache-2.0 OR ISC OR MIT |
| md5 | Verify firmware against Oryx’s download checksum | MIT OR Apache-2.0 |
| fs2 / libc | Single service instance and system calls | MIT OR Apache-2.0 |
| nusb | Bootloader discovery for flashing | MIT OR Apache-2.0 |
| ZSA Zapp crates | Shared Oryx codec, CoreBluetooth transport, firmware parsing and paired updates | MIT + Commons Clause; source available with a sale restriction |
| objc2 / CoreBluetooth bindings | Native macOS Bluetooth discovery and GATT | MIT option; Apple system framework |
| ZSA Kontroll protocol | Compatible KeyboardService definition | MIT |
| ZSA QMK metadata | Logical key order and matrix mapping | GPL-2.0; source references below |
| QMK / ZSA firmware | External local firmware build tool, not linked into the app | GPL-2.0; its own dependencies retain their licenses |

SwiftUI, AppKit, ServiceManagement and SF Symbols are Apple platform resources. The app has no third-party Swift packages, embedded web runtime, or bundled Keymapp implementation. The icon was generated for KeyGuru; its prompt and provenance are beside the source PNG.

Measured display geometry and vector contours reference ZSA's published printable drawings. [Keyboard rendering references](KEYBOARD_RENDERING.md) records their provenance, registration, verification, and intentional omissions; original PDFs are not bundled.

## Updating the inventory

After changing Cargo dependencies:

```sh
cargo fetch --locked
python3 scripts/generate-acknowledgments.py
python3 scripts/generate-acknowledgments.py --check
```

The generator fails when a dependency has no notice text and the build script rejects stale output. It collects nested vendor notices as well as crate-level licenses. The distribution bundle includes both the native screen's JSON and the Markdown notices. Versions and available license expressions are retained; listing alternative license texts does not require using every alternative.

`licenses/upstream` supplies notices omitted from some package archives, including Zapp's pinned license, the objc2 workspace license index and MIT terms, JNI/JNI-sys, rustls-platform-verifier's Android helper, rust-protoc-bin-vendored, Protocol Buffers, WinAPI, and QMK. Package-supplied notices come directly from the locked source archives. Rust source files named `copying.rs` are excluded from license discovery.

## Source references

- [Zapp license at the pinned commit](https://github.com/zsa/zapp/blob/b05dc121c9028b30cb5c30177f45e50ec083f0dc/LICENSE.md)
- [objc2 workspace license index](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md)
- [JNI MIT notice](https://github.com/jni-rs/jni-rs/blob/5ae9458a4ec44c5318f37ddc7569c1d4ae8a69e7/LICENSE-MIT)
- [JNI-sys MIT notice](https://github.com/jni-rs/jni-sys/blob/64d77b7a5f119d7b55b4e2c169a4668067ff59e6/LICENSE-MIT)
- [rustls-platform-verifier MIT notice](https://github.com/rustls/rustls-platform-verifier/blob/252e25161a91af476cbea620e29d277592d27ec7/LICENSE-MIT)
- [Protocol Buffers 36.2](https://github.com/protocolbuffers/protobuf/blob/v36.2/LICENSE)
- [rust-protoc-bin-vendored](https://github.com/stepancheg/rust-protoc-bin-vendored/blob/master/LICENSE.txt)
- [WinAPI](https://github.com/retep998/winapi-rs/blob/0.3/LICENSE-MIT)
- [ZSA firmware25 keyboard metadata](https://github.com/zsa/qmk_firmware/tree/firmware25/keyboards/zsa)
- [ZSA Kontroll](https://github.com/zsa/kontroll)

No project-wide license for KeyGuru's original code has been chosen yet. Choose one before publishing; third-party notices do not license the app's own code.
