# Navigator controls and macOS companion research

## Inline layout controls

The Navigator on Keyboard, Heatmap, and Layout Studio opens a native popover anchored to the device. Empty Voyager mounts offer Trackball or Trackpad; a type already assigned to the other side is disabled with an explanation. Trackball quick controls cover pointer sensitivity, scrolling speed, and the global mouse layer. The scrolling control reverses the firmware's divider so moving it higher increases scrolling speed. Unknown and advanced fields remain intact when a quick control changes.

Trackpads offer mouse-layer activation and a shortcut to ZSA's installed companion app for macOS cursor and gesture tuning. The actions menu changes device type or removes it. Advanced opens the full Navigator settings with the clicked side selected. These are local layout edits; firmware settings take effect after building and flashing. Live keyboard views cannot modify an unrelated open draft.

The same companion handoff appears in advanced trackpad settings and the Navigator monitor. If Navigator is installed, the button opens it; otherwise it opens ZSA's official setup guide. Settings live under All Settings in Navigator's menu-bar icon. Native Mac trackpad handling is explicitly deferred until there is physical test hardware; kneepad is not integrated.

## Installed app inspected

- `/Applications/Navigator.app`, bundle `io.zsa.navigator`, version **1.0.9**.
- Executable SHA-256: `ca0c453780cf138ff5c7ea8708521e40b22a0c27a91581fdbf46e79cc238d0af`.
- Both x86-64 and ARM64 slices are present; ARM64 was inspected with REA.
- Observed welcome screen describes pointer movement, one/two-finger tapping, and momentum scrolling. Full settings-window automation was unavailable.

Static inspection identifies an HID input-report callback, a gesture engine, event posting, and persisted host preferences. Controls and state include cursor acceleration, tap timing and movement limits, multi-tap recognition, horizontal/vertical scroll inversion, momentum, tap-and-hold dragging, and drag re-grip timing. Those names describe capabilities in this build; static inspection does not prove every runtime path or gesture's compatibility with every application.

The inspected mode-switch routine calls `IOHIDDeviceSetReport` with feature report ID `0x04` and a two-byte buffer. Its enabled branch sends `04 03`; the disabled branch sends `04 00`. The touch path registers `IOHIDDeviceRegisterInputReportCallback`. These are protocol observations, not commands sent to the user's keyboard. The public QMK touchpad descriptor also declares report 4 as the Digitizers configuration input-mode feature, with a separate fallback mouse report.

Event-poster diagnostics distinguish relative `IOHIDPostEvent` from an absolute-pointer fallback, and the engine contains scroll/momentum and drag state. These observations support a host-side gesture pipeline, rather than firmware settings alone. No live input reports or generated pointer events were traced during this work.

## Public reference and implementation boundary

[ZSA's setup guide](https://www.zsa.io/navigator/trackpad/getting-started) explains that the companion provides macOS gestures and smooth scrolling, while the keyboard alone provides basic mouse movement. Its menu-bar settings include cursor speed and acceleration. [ZSA's update notes](https://blog.zsa.io/navigator-trackpad-feature-update/) describe drag re-grip, multi-tap improvements, and limitations of some two-finger swipe gestures.

KeyGuru's current tracking remains a read-only pointing-report monitor. This change does not enable a touch mode, inject macOS gestures, change Navigator preferences, or replace its host gesture engine. The inline trackpad controls make that boundary visible and open the companion explicitly. Any future native gesture implementation needs its own input-report, timing, permissions, cleanup, and physical-device validation.

REA was closed without an analysis snapshot. No decompiled sources are retained or bundled; this document contains independently written behavior and protocol notes.
