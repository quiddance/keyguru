# KeyGuru

A native macOS companion for ZSA keyboards: SwiftUI interface, Rust keyboard core, and an independent Rust service. The orange keycap icon and teal interface share a tactile visual style. No web view or Electron runtime.

KeyGuru provides live key and layer display, Oryx labels with offline caching, session heatmaps, RGB and status-light control, app-specific Smart Layers, and ZSA's published `api.KeyboardService` gRPC interface. Layout Studio edits saved local layouts and builds firmware through a connected Oryx account. Firmware flashing uses Zapp.

Wireless Voyager is a separate supported target, with USB and opt-in Bluetooth connections, Oryx protocol 6, per-half battery/charging status, Bluetooth/power keycodes, and its own measured battery-housing outline. Enable **Discover Bluetooth keyboards** in Service after pairing the board in macOS Bluetooth Settings. See [wireless setup and verification limits](docs/WIRELESS_VOYAGER.md).

## Build and run

Requires macOS 14+, Xcode's Swift toolchain, and Rust/Cargo. Protobuf tooling is fetched by Cargo; no separate `protoc` install is required.

```sh
./scripts/build-macos.sh
open build/KeyGuru.app
```

The script builds for the current Mac's architecture and reuses the first available Apple Development signing identity so Keychain approvals survive rebuilds. Set `KEYGURU_SIGN_IDENTITY` to select a specific identity (use a Developer ID identity for distribution), or `-` to force ad-hoc signing. If no development identity is available, the script falls back to ad-hoc signing and warns that changed builds require renewed Keychain approval. Notarization and universal binaries are not configured.

The normal app includes Oryx builds and file flashing. For development only, the service can also compile against a ZSA QMK checkout; its optional backend is enabled with:

```sh
KEYGURU_LOCAL_BUILDS=1 ./scripts/build-macos.sh
```

In **Layout Studio**, import an Oryx URL or `layout/revision`, choose a layout from your account, copy the connected board's public layout, or create a blank layout for an exact keyboard revision. Select keys to edit their actions and macros. Right-click a layer to rename, move, or delete it; Manage Layers also offers these actions plus add and duplicate. Drag layers to rearrange them: the source gap closes with animation, a dashed placeholder keeps the dragged button's size, and macOS alignment haptics mark new drop positions on supported input devices. Escape or an outside drop cancels the move; Reduce Motion removes spatial animation. Reordering updates key and combo layer references. Deleting removes that layer's own combos and renumbers the remaining layers; references from other keys or combos block deletion with an explanation. Keep at least one layer. Every successful edit is saved atomically and can be undone; export JSON to keep additional layouts. Original Oryx key data remains in the draft alongside explicit local overrides.

The bottom of **Layout Studio** offers **Build on Oryx** after connecting an account. Imported layouts sync to their existing Oryx ID after checking ownership and keyboard geometry. Their title and public/private visibility are preserved unless you edit the title locally. Local-only drafts create one private account layout and retain its ID across edits, retries and restarts. Editable revisions are reused; compiled revisions get a new editable revision before uploading layers, keys, labels, lighting, configuration, macros and combos. Oryx compiles it, then KeyGuru downloads and checks the firmware’s checksum and hardware target. The button becomes **Flash…**. Readiness survives app/service restarts and clears on the next draft edit. The completed revision has a link in Studio. Cancellation leaves changes already synced in Oryx; it does not roll them back.

**Flash** selects a BIN, HEX or DFU file and its exact keyboard revision. Wireless Voyager also accepts ZSAB radio bundles and offers USB/Bluetooth selection. There is no QMK folder setup in the interface. USB layout updates wait up to 60 seconds for the physical reset and can be cancelled before writing. Bluetooth and paired radio updates cannot be cancelled once started; keep the Mac awake and both halves powered on until verification finishes. Closing the app leaves active jobs running in the service. Cancelling a cloud build waits for its current Oryx request, up to three minutes during compilation.

Native editing supports six action stages and up to 128 macro steps. Oryx supports four stages, a sole-tap macro of up to 24 steps, and requires its account acknowledgment for more than five macro steps. Cloud export blocks unsupported definitions with a key-specific explanation rather than dropping actions. Oryx decides tap-dance behavior automatically. Built-in Planck layer roles must match the public default; older drafts may need their original metadata restored or reimported. Local compilation remains optional for definitions Oryx cannot represent. Wireless Voyager selects `zsa/wireless_voyager` and its wireless module. HEX firmware cannot identify its exact ErgoDox variant, so flashing requires an explicit hardware selection. DFU firmware must identify the matching keyboard/revision in its suffix; ambiguous generic binaries, including some historical Oryx outputs, are rejected.

Library names, versions and full license texts are available in **Acknowledgments**, [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), and the [dependency guide](docs/DEPENDENCIES.md). Zapp's additional Commons Clause condition is identified separately. The original KeyGuru code still needs a license selected before public release.

Close or disconnect Keymapp before connecting a keyboard. In **Service**, enable the API, automatic connection, independent operation after quitting, or startup at login. Startup uses macOS `SMAppService`; approve the background item in System Settings if requested. Keep the app at a stable installed path when registering its login item. The build script refreshes Launch Services metadata after signing so login-item helper paths resolve to the current build. **Stop Service** also unregisters startup at login; **Restart Service** preserves it.

Heatmap counting starts only after opt-in and after a layer report arrives. Counts stay in memory and clear on disconnect, service stop, or disabling counting. Smart Layer rules and service settings are saved; typing history is not. Smart Layers are scoped to an Oryx layout and application bundle ID, run in the Rust service, and restore the previous layer when leaving a matched app.

## Run the service without the app

```sh
./target/release/keygurud --enable-api
./target/release/keygurud request '{"op":"connect"}'
./target/release/keygurud request '{"op":"snapshot"}'
./target/release/keygurud request '{"op":"shutdown"}'
```

The app's private control socket is `~/Library/Application Support/KeyGuru/control.sock`. By default, the gRPC socket is `~/Library/Application Support/.keymapp/keymapp.sock`, so clients of Kontroll’s original gRPC API can use it. Kontroll 2 connects directly to hardware and should not own a competing live session. Existing active sockets are never replaced. Both sockets are accessible only by their owner. There is no network listener.

For isolated instances or a custom API socket:

```sh
./target/release/keygurud --data-dir /tmp/keyguru-demo --api-socket /tmp/keyguru-demo/api.sock --enable-api
KEYMAPP_SOCKET=/tmp/keyguru-demo/api.sock kontroll status
```

`KEYGURU_DATA_DIR` selects an alternate control directory for the SwiftUI app. Headless service options are shown by `keygurud --help`.

## Keyboard CLI

`keyguru` controls the running Rust service without opening the UI or enabling the optional gRPC API. Its command names and flags follow [Kontroll](https://github.com/zsa/kontroll/blob/main/src/cli.rs), with an additional `unset-layer` command:

```sh
keyguru status --json
keyguru list
keyguru connect-any
keyguru connect --index 0
keyguru set-layer --index 1
keyguru unset-layer --index 1
keyguru set-rgb --led 2 --color '#FFAE64' --sustain 2500
keyguru set-rgb-all --color '#FFAE64'
keyguru restore-rgb-leds
keyguru set-status-led --led 0 --off
keyguru restore-status-leds
keyguru increase-brightness --steps 2
keyguru decrease-brightness
keyguru disconnect
```

Build the standalone CLI with `cargo build --release -p keygurud --bin keyguru`. The macOS build script also bundles it at `build/KeyGuru.app/Contents/MacOS/keyguru-cli`, a distinct filename from the GUI on case-insensitive Mac disks. To install it on this Mac's command path:

```sh
mkdir -p "$HOME/.bin"
install -m 755 target/release/keyguru "$HOME/.bin/keyguru"
```

`--json` works with every command. `status --json` retains the scripting shape `keyboard.friendly_name`, `keyboard.firmware_version` and `keyboard.current_layer`; `keyboard` is null until pairing completes, and an unknown layer is `-1`. JSON output also identifies the CLI and service versions. Invalid arguments exit with code 2; service errors and timeouts exit with code 1 and write to stderr. Commands time out after five seconds, and connect commands wait for pairing before reporting success.

`--socket PATH` selects a private control socket. `--data-dir PATH` selects `PATH/control.sock`; these two options are mutually exclusive. Otherwise `KEYGURU_SOCKET`, then `KEYGURU_DATA_DIR`, then the standard service directory determines the socket. `KEYMAPP_SOCKET` and Kontroll's gRPC `--port` option do not apply to this CLI. The service must already be running; enable independent operation in the app to keep scripts working after the window closes.

## Checks and design previews

```sh
cargo test --workspace
cargo test --workspace --all-features
cargo clippy --workspace --all-targets -- -D warnings
swift test --package-path macos --disable-sandbox
./scripts/render-previews.sh
```

The last command builds `build/KeyGuruPreviews.app`, a separate development-only app with labeled synthetic Voyager data. It never connects to the real service. Open it to inspect each screen and switch its light/dark appearance. Its editing controls can use an isolated test service at `build/preview-data`; without one, edits report a connection error. It is not included in the shipping bundle.

Core protocol/geometry checks, actual daemon gRPC/control-socket integration, draft editing/persistence, Swift/Rust state decoding, native service start/stop, and the native API toggle have been verified. A complete default Voyager layout compiled locally to a 59,762-byte BIN and passed firmware target validation. The user's connected STM32 Voyager paired under protocol 4, loaded its six-layer layout, reported 16 presses with all keys released, accepted a same-layer command, and was visible through the published gRPC API. Temporary counts were cleared. RGB/status writes returned no firmware errors and firmware control was restored; physical color accuracy was not measured. Firmware writing, other keyboard models and login-item registration on a Developer ID installation remain unverified.

An optional read-only hardware API check is available after pairing and enabling the API:

```sh
KEYGURU_HARDWARE_SOCKET=/path/to/keymapp.sock cargo test -p keygurud --test hardware -- --ignored
```

## Scope and references

Oryx protocols 4, 5 and 6 use ZSA's shared codec. Historical physical pairing challenges are handled by that codec but remain hardware-untested. Firmware-specific features may be absent, especially RGB control on Teensy ErgoDox boards. Protocol 4 may not report the active layer on connection: change layers once or activate one in the app. Until then the UI marks the state unknown, heatmaps and Smart Layers wait, and gRPC `current_layer` is `-1`.

The keyboard core is separate from the macOS UI. The current service uses Unix sockets, and foreground-app detection is implemented for macOS. Windows/Linux native clients are not part of this implementation.

Read [protocol findings](docs/PROTOCOL.md) for evidence and limitations. The unmodified public API schema and its MIT notice are in [proto](proto). Numeric geometry and the searchable keycode catalog derive from ZSA's public QMK metadata; no Keymapp source or decompiled source is included. The final icon's generation prompt is retained beside its PNG.


## Layout Studio and Oryx

Layout Studio uses a full-width keyboard and an action summary below the selected key. Choose an action to search keys, preview shortcuts, and save the local change; Undo restores the previous assignment. Hold, double tap, tap-then-hold, triple tap, and double-tap-then-hold are available through Add Action. The Macro menu and the action picker's Macro tab open a macro editor with up to 128 key, shortcut or pause steps per stage, bounded delays, reordering and removal. Key options expose timing, labels, and automatic versus tap-dance behavior. Unavailable actions show a lock and the reason they cannot be assigned.

Transparent keys show muted base-layer legends with an inheritance marker. Explicit No Action keys stay empty. The keyboard protocol reports the highest layer rather than the full active layer stack, so inherited legends are labeled as a base-layer preview; firmware itself uses QMK's normal layer fallthrough.

Copy Key and Swap Keys transfer the whole definition, including imported fields, all action stages, macro labels, timing and individual lighting. Select a source, choose the operation, then select its destination; the source can be on another layer. Swaps within the visible layer animate the keycaps to their new positions and honor Reduce Motion. Undo restores the last local edit during the service session.

Label and Key Color beside the selected key open text/emoji labels and individual lighting. The emoji button uses macOS Emoji & Symbols. Macro labels are independent of the key label and are saved with each macro stage. Voyager thumbs use mirrored 30-degree angles with taller inner keys; their matrix positions and firmware ordering are unchanged.

The Combos workspace creates, edits, and removes two-to-eight-key combos with names, output shortcuts, and activation layers. Native combo outputs currently send one key or shortcut. Editing an imported multi-action or macro combo explicitly requires choosing a replacement output; unrelated imported data stays saved. Combos match keycodes from their selected source layer, so trigger keys on other enabled layers must send the same actions.

Studio Settings uses a category sidebar and a separate scrolling detail pane, with search across settings, descriptions, and lighting effect names. Lighting includes all 48 Oryx animation choices, individual toggles, All/None, and reset; excluded effects are omitted from generated firmware. Tapping, dual-function keys, one-shot keys, holding, Auto Shift, combos, mouse keys, debounce, hardware, stenography, Navigator, and international keycodes have their own groups. Numeric edits are checked before saving. Media-key compatibility delay and TX Bolt/GeminiPR stenography are supported; stenography shares keyboard reports to leave USB endpoints for serial and Oryx. International keycodes are available directly in the key picker, so imported Oryx language-picker preferences do not block builds.

Layer and key colors remain in Studio Lighting. Imports preserve the original key JSON, configuration, Navigator assignments, layer colors, swatches, and combos. Older drafts can restore missing metadata from their exact original Oryx revision without replacing local key edits. Unsupported firmware settings produce a build issue rather than being discarded.

The Oryx menu opens the account library and checks for new revisions. Email/password and two-factor sign-in are implemented using Oryx's observed API; saving a session in macOS Keychain is optional. Passwords are not saved. Email/password account sign-in was verified with a real account. Social-provider sign-in remains on the website. Published layouts remain usable without an account. Importing a new revision replaces the local draft only after confirmation; export it first to keep a separate copy. Build on Oryx syncs to the imported layout's existing ID; layouts outside the connected account are rejected instead of silently copied. The original private-copy build flow was verified with a real account: a six-layer, six-combo Voyager draft compiled through Oryx, downloaded as a 66,080-byte BIN, passed checksum and exact-target validation, and reached the native Flash confirmation. The newer existing-layout revision flow has mock-server coverage but has not been exercised against the account. No firmware was written.

Navigator tracking is opt-in and uses macOS HID callbacks filtered to the connected ZSA keyboard's mouse/touchpad interfaces. It shows movement, scrolling, buttons, contacts, and a bounded in-memory trail; mouse-key actions are included. It does not read other pointing devices or typing. Input Monitoring permission may be required for the service. Trackpad gesture interpretation and a replacement for ZSA's macOS trackpad companion are outside this build.

The six-layer Mirror Mini 34 layout, including transparent thumb keys, compiled to a 71,176-byte Voyager BIN and passed firmware target validation. Generated tap-dance callbacks also pass a C execution test covering six stages, interrupted taps, overflow and release. No firmware was flashed.

A test layout with a named macro, individual key lighting and an international shortcut combo compiled to a 65,516-byte Voyager BIN. Copy/swap/Undo and Unicode key, macro and combo labels were also exercised through the isolated native preview. System emoji-picker selection and physical playback of the new firmware remain unverified.

Unchanged service snapshots are compared before decoding and publishing to SwiftUI. Socket reads and JSON decoding run off the UI thread; non-live pages poll more slowly, and login-item status is checked every five seconds. Regression tests cover suppression of duplicate UI updates, lossless Oryx export, private-copy verification before upload, cloud compilation/download against a mock server, and prepared firmware persistence/invalidation.
