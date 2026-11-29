# Protocol evidence and compatibility

## Installed artifact

Analyzed `/Applications/Keymapp.app/Contents/MacOS/keymapp`, version 1.3.7, using REA with Hopper on the arm64 slice of the universal Mach-O.

SHA-256: `9679ae48a112510464d4979feec1d5239ff749747c90b2967a59333f9f551ad7`.

REA observations:

- Overview: `ev_da6a4ba6188bca7a350cfa36dd713f47dee4100f6f2a50455021656264e31b3d`.
- Native procedures: `ev_c7a8b2ee7aedaf7a4c0c1cef3d944595eef37a604fc110856cf0fe7c13b2fd7c` and `ev_eec8ccf8a02f26bfb6ef9a3d03894eb660b3780e6e526c0c21d0877392403ab3`. These establish Go/Objective-C, Wails, a C++ USB bridge, HIDAPI, and IOKit symbols. The installed app uses WebKit, not Electron.
- USB-interest procedure: `ev_4f8d770ef698719ef719fcef7a0100cf924f37f0302c000eb7963cb4964630ac`, corroborating vendor IDs `3297` and legacy `feed` alongside bootloader vendors.
- Smart Layer storage string: `ev_2379967a05132cc928a07224d016d72098b38465ede18d234fad93c59dc868a1`, establishing application/layer rules scoped to layout and revision identifiers.

These are static observations, not execution traces. REA was closed without exporting a source, pseudocode, or analysis snapshot. Only these findings were retained. No Keymapp code was copied into the implementation.

## Public contracts

- [ZSA Keymapp features](https://www.zsa.io/keymapp): live layouts, layer changes, overlay use, heatmaps and Smart Layers.
- [Official KeyboardService schema](https://github.com/zsa/kontroll/blob/main/proto/keymapp.proto), retained under its MIT notice in `proto/`.
- [Official Kontroll client](https://github.com/zsa/kontroll/blob/main/src/api.rs) and [CLI defaults](https://github.com/zsa/kontroll/blob/main/src/cli.rs): Unix socket discovery, restoration sentinel `sustain=1`, and default sustain `0`.
- [Oryx protocol 4 header](https://github.com/zsa/qmk_firmware/blob/firmware24/keyboards/zsa/common/oryx.h) and [receiver](https://github.com/zsa/qmk_firmware/blob/firmware24/keyboards/zsa/common/oryx.c).
- [Current Oryx protocol header](https://github.com/zsa/qmk_modules/blob/main/oryx/oryx.h) and [receiver](https://github.com/zsa/qmk_modules/blob/main/oryx/oryx.c); protocol 6 as checked on 2026-11-29.
- Geometry: ZSA `qmk_firmware`, branch `firmware25`, `keyboards/zsa/{voyager,moonlander/reva,ergodox_ez,planck_ez}` keyboard/info JSON. Split-board geometry is ordered left half then right half to match Oryx arrays; QMK's interleaved macro order cannot be used directly. The Voyager mapping is regression-tested against the public default layout.

## Transport

Only known ZSA models on HID usage page `FF60`, usage `61`, are opened. Vendor/product matching is in `protocol::Model`. HID reports contain 32 protocol bytes; HIDAPI writes prepend report ID zero, yielding 33 bytes. Input reports contain 32 bytes. Unrecognized protocol versions and malformed lengths are rejected.

ZSA's shared `zapp-hid-proto` codec handles firmware/layout identity (`00`), pairing (`01`, with six zero bytes), and protocol version (`FE`). Protocols 4–6 are accepted; physical challenge responses use the upstream codec and remain hardware-untested. The `FE` version-report quirk and normalized `FD` event are both handled. This does not change the firmware's command opcode. Protocol 4 may not report an initial layer, so layer state remains unknown until a layer report arrives. Custom firmware without an Oryx identity can still finish pairing and show the matrix view.

| Host command | Byte | Parameters |
| --- | --- | --- |
| Read firmware identity | `00` | none |
| Pair | `01` | none |
| Disconnect | `03` | none |
| Layer | `04` | enabled, layer |
| RGB ownership | `05` | enabled |
| One RGB LED | `06` | LED, red, green, blue |
| Status LED | `07` | LED, on |
| Brightness step | `08` | increase |
| All RGB LEDs | `09` | red, green, blue |
| Status ownership | `0A` | enabled |
| Read protocol | `FE` | none |

Events include firmware (`00`), pairing (`01`–`04`), active layer (`05`), key down/up (`06`/`07`, column then row), RGB ownership (`08`), Smart Layer toggle/trigger (`09`/`0A`), status ownership (`0B`), protocol (`FE`), and error (`FF`). String termination uses zero or `FE`. Key positions are validated against model geometry before being displayed or counted.

## API and service semantics

All 12 RPCs in `api.KeyboardService` are implemented using the published protobuf names/field numbers. API, CLI, UI and Smart Layers share one USB/Bluetooth owner. Inputs are range checked. LED indices are additionally checked against the model's LED count. A successful USB write RPC means the HID write was accepted; Bluetooth commands enter the upstream connection queue. Firmware rejection events appear in the native service state. Some firmware commands provide no acknowledgement. This is compatibility with Kontroll's original service API; Kontroll 2 connects directly over USB/Bluetooth and should not run a competing live session.

Sustain `0` holds the override, `1` restores firmware ownership, and larger values schedule a host-side restore. KeyGuru interprets those larger values as milliseconds, bounded at one day; `-1` is also accepted as a hold alias. A newer override supersedes that group's previous timer. Positive timing equivalence to the installed Keymapp and per-model lighting capabilities have not been measured on hardware.

Settings are stored in a private per-user directory. Local socket files use mode `0600`; directories use `0700`. A file lock prevents multiple service instances from sharing a control directory. Socket cleanup checks ownership/type/inode and does not unlink another active listener. There are no TCP ports, browser-origin access, or keystroke logs.

## Local editor, build and flash

The editor stores a lossless copy of fetched Oryx key objects and revision metadata: configuration, Navigator assignments, combos, swatches, and layer colors. Explicit local bindings live alongside those objects. It imports four Oryx action stages, modifier chords, RGB actions, one-shot modifiers, and key-sequence macros. Local bindings additionally support triple tap and double-tap-then-hold. Unsupported actions or settings block compilation rather than being silently omitted. Expression parsing accepts bounded QMK identifiers and a limited set of key/layer functions; C statements, directives and arbitrary function calls are rejected. Firmware generation reorders Oryx's left-half/right-half key arrays into each QMK layout macro's order using the original matrix positions.

The default `flashing` feature enables ZSA's [published Zapp libraries](https://github.com/zsa/zapp/tree/b05dc121c9028b30cb5c30177f45e50ec083f0dc), pinned to that commit and used under their license notice. No installed Keymapp flashing implementation was copied. Optional `local-builds` adds compilation against a user-selected ZSA QMK source checkout. Generated files use unique keymap directories; saved drafts, generated source, logs and artifacts are retained. The native account library can list layouts, import authenticated revisions, and check the current upstream revision. Studio syncs local changes to the existing owned Oryx layout and compiles through Oryx. [Wireless Voyager](WIRELESS_VOYAGER.md) uses the current transport and update libraries.

Flash jobs validate the parsed firmware suffix against the selected keyboard/revision before USB access. Ambiguous generic DFU firmware is rejected; legacy HEX requires a selected Teensy ErgoDox variant because HEX has no target identity. The controller disconnects and blocks reconnection while flashing. A bounded polling loop waits 60 seconds for the physical reset, requires a single matching bootloader, then delegates flashing to Zapp. Cancellation is accepted only before erasing/writing. Service shutdown waits for active writes. None of these flash operations have been tested on a physical keyboard.

## Verification limits

Tests cover report framing, malformed input, model filtering, geometry uniqueness and Voyager key order, JSON state decoding across Rust/Swift, real gRPC/status/validation calls, API toggling, persistence, ownership-safe socket handling and daemon shutdown. SwiftUI start/stop and API toggle were also exercised through the native app.

A STM32 Voyager (PID `1977`) was connected later in the session. After releasing Keymapp's exclusive USB connection, KeyGuru paired under Oryx protocol 4 and loaded the user's six-layer layout. Its initial layer report was known. A temporary heatmap counted 16 presses across six matrix positions and showed no remaining held keys; disabling it cleared the counts. A same-layer command was accepted, and a real gRPC client successfully read the paired keyboard and device list. A single RGB LED and status LED 0 accepted brief overrides without firmware error events; firmware ownership was restored. Physical color accuracy and precise sustain timing were not measured.

The complete default Voyager layout compiled locally to a 59,762-byte BIN with ZSA's firmware25 fork and passed Zapp firmware parsing and target validation. No keyboard firmware was written. Other models/revisions, bootloader recovery, actual flashing, foreground-triggered Smart Layers and Developer ID login registration remain unverified. This is a functional development build, not a claim of complete hardware parity or a notarized release.


## Oryx API observation and native editing

Read-only browser observation used REA with an owned temporary Chromium profile. The signed-in user tab established account ownership and the available controls; its cookies and tokens were not extracted. The public UI's network requests and API declarations established the following protocol facts. No web implementation sources were exported into the repository.

- Endpoint: `https://oryx.zsa.io/graphql`, JSON POST. An authenticated session uses `Authorization: Bearer <token>`.
- `loginWithEmail(email, password)` returns a token and user. `otpChallenge(otp)` handles an existing two-factor challenge. Native sign-in with real credentials remains unverified.
- `currentUser` identifies a session. `myLayouts` returns layout IDs, geometry, titles, and revision IDs.
- `layout(hashId, revisionId, geometry)` returns immutable revision IDs and JSON configuration, Navigator data, and key arrays. KeyGuru pins imported drafts to the returned revision ID; live keyboard lookups retain the firmware's original identity, including `default/latest`.
- Upload mutations exist, including `forkRevision`, `updateKey`, and `saveLayoutSnapshot`. Their write behavior and snapshot schema were not exercised against the user's account. KeyGuru does not expose a publish operation.

The account token stays in the native app's memory unless the user chooses Keychain storage. It is sent to the Rust service only for authenticated imports or cloud builds through the private control socket, and is not saved in drafts, configuration, or logs. The native network client uses ephemeral URL sessions. No passwords are stored. Automatic Keychain restoration runs once per app session without interaction; a denied read requires the explicit Restore Saved Connection action to retry. Legacy login-Keychain interaction is disabled only around that synchronous read and restored afterward. Builds reuse an available Apple Development identity instead of changing their Keychain identity with every ad-hoc signature.

Automatic dual-role bindings generate native QMK `MT`/`LT` where representable. Other staged bindings generate tap-dance callbacks with six stages and explicit interrupted/overflow fallbacks. A C execution test checks all six stages, reset/release, interrupted double/triple presses, and overflow. Sequence playback runs one sequence at a time using QMK housekeeping rather than sleeping through the entire sequence. Per-key timing is generated for both native dual-role and tap-dance keys. Color indicators resolve physical matrix positions through QMK's own LED mapping and yield to the host's lighting ownership.

An Oryx key with all four actions null compiles to `KC_TRANSPARENT`, inheriting on layers above zero and resolving to no action on the base layer; explicit `KC_NO` remains unassigned. The native display resolves a transparent key against layer zero, with muted legends and an inheritance marker. This is a base-layer preview: the protocol exposes the highest layer, not the full active layer stack needed to determine every intermediate fallthrough.

Local macro names use the optional `macro_labels` map beside `macros`, indexed by action stage. Copy/swap transfers the original key JSON rather than reconstructing it, retaining unknown imported fields. `transfer_key`, `set_key_appearance`, `set_combo`, and `remove_combo` use the workbench's atomic edit path. `undo_edit` restores one in-memory prior draft and persists that restoration atomically; failed edits do not replace its undo state. Source-layer combo keycodes and their allowed-layer guards are compiled with QMK's combo mechanism; international output keycodes include their language headers even when used only in a combo.

Imported combos compile when their triggers are single tap actions; their physical key indices resolve against the generated keycodes and their allowed layers are checked. A native combo authoring interface and arbitrary custom firmware callbacks are not implemented. Unrecognized configuration or unsupported compound actions remain in exports and produce explicit build issues.

Navigator configuration uses the public `zsa/navigator_trackball`, `zsa/navigator_trackpad`, and `zsa/automouse` QMK modules. Host tracking uses a separate opt-in, nonexclusive macOS HID manager filtered by ZSA vendor, selected product/serial, and mouse or touchpad usage. It reads element values, not global pointer events. Multiple indistinguishable keyboards of the same model are rejected for tracking. The trace is limited to 120 positions and clears on stop/disconnect. The interfaces alone do not prove an accessory is physically present. Raw movement and contact interpretation have not been calibrated on a physical Navigator; macOS trackpad gesture support is not reimplemented.


## Oryx cloud builds

Observed the published Oryx client in memory on 2026-11-19; no website sources were saved. On 2026-11-21, public, deliberately invalid GraphQL probes confirmed the `forkRevision(hashId: String!) { hashId }` signature and `myLayouts { hashId geometry }` fields without executing mutations or using credentials. A read-only query confirmed the public default's canonical layout ID and revision `md5` build marker. Existing imported IDs come from `oryxLayoutId` or the layout identity. They must agree and appear in the connected account's `myLayouts` for the same geometry. Missing ownership fails without creating another layout or changing visibility. An existing uncompiled revision is reused; for a compiled revision, `forkRevision` prepares a revision within the selected account layout and its returned ID is checked against that layout's latest revision before draft data is uploaded.

For local-only/default drafts, `createLayout` copies the public default once. Its ID is saved immediately, before the privacy step, so failed uploads reuse it. `updateLayoutPrivacy` and a read-back must confirm privacy before local data is uploaded. The upload registry maps account, keyboard and stable draft identity to layout ID, independently of mutable titles or key definitions; the old single-copy cache is migrated. New local drafts receive unique identities. A damaged registry fails rather than silently creating copies. No credentials are stored. Workbench status advertises `oryx_sync: true`; the UI requires a service restart when talking to the older copy-per-edit backend.

Layers are all present before bindings reference them. Empty layers use the website’s complete nullable key schema. Excess layers are deleted only after key and combo references have been replaced. Combo lists may be null. New combos append without an index; existing combos update by index. A failed append is read back before any indexed retry, avoiding duplicate appends. Repeated setters and read queries use bounded retries for 429/502/503/504; creation/deletion calls are not blindly repeated.

`compileRevision` is one awaited mutation. A build error blocks readiness. The firmware download uses the revision-specific route, with `alt=true` for Moonlander Rev B. MD5 verifies the returned bytes against the compiler’s checksum, then Zapp parsing and the existing exact-target checks run. An archived local layout uses the selected Oryx layout ID and built revision, so keyboard labels remain available without account credentials after flashing. Prepared firmware survives app/service restarts only while its draft still matches and its file exists. No physical firmware write has been performed.

Production verification of the original copy flow: a real native Oryx session uploaded the user’s six-layer, six-combo Voyager draft into a private copy, compiled it, downloaded a 66,080-byte BIN and passed checksum plus STM32 Voyager target validation. The Studio bottom action changed to Flash and its confirmation was opened and cancelled. Legacy combo trigger history/tour fields remain in the local draft but are omitted from the current wire model. Account credentials were not copied into build state. Earlier private build copies remain in the account and are not deleted automatically. The existing-layout revision flow is covered by mock-server tests, including changed drafts, legacy cache migration, public visibility, ownership rejection and damaged-cache rejection; it has not been run against the account. Physical flashing remains untested.

The development update exposed a stale Launch Services registration: macOS reported EX_CONFIG while resolving the bundle-relative helper path. Targeted `lsregister -f` for KeyGuru followed by registration restored the launch-managed service, API socket and prepared firmware. The packaging script now refreshes only this app’s record after signing. No global background-item database was reset. Login-managed launch was verified; an actual logout/reboot was not performed.
