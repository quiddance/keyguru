# KeyGuru

Wireless Voyager has a distinct hardware target and measured battery-housing outline. Support USB and opt-in native Bluetooth through the independent service, shared Oryx protocol 6, per-half battery state, wireless keycodes, Oryx builds that reuse the wireless layout ID, and explicit USB/Bluetooth file updates. Layout BIN and paired radio ZSAB are different update types. Keep classic Voyager compatibility and delegate advanced trackpad behavior to ZSA's Navigator companion app. Physical wireless behavior remains hardware-untested until a Wireless Voyager is available.

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

The first native client is macOS. Other platform clients are undecided.

## Stack

User-selected Rust shared keyboard core, background service and ZSA API server; SwiftUI macOS interface. No embedded browser.

## Users

ZSA keyboard owners who want a native alternative to Keymapp. The primary hardware test target is the keyboard connected to the developer's Mac, as confirmed in chat.

## Product Purpose

View and control the keyboard and run keyboard automation with the main application closed.

## Capabilities and Constraints

Mac trackpad cursor and gesture handling stays in ZSA's Navigator companion app until physical trackpad hardware is available for validation. KeyGuru links to that app (or its official setup guide); no replacement gesture engine or kneepad integration is included.

Live layout and layer view, heatmaps, app-specific Smart Layers, lighting and layer controls, and compatibility with ZSA's published KeyboardService API. The app must start, stop and configure its independent service. Layout Studio builds through a connected Oryx account, syncs imported layouts to their existing ID, downloads matching firmware, and changes the bottom CTA to Flash. Local-only drafts create one private Oryx layout and reuse its ID across edits and restarts. Imported layout visibility must be preserved and ownership verified. The separate Flash page uses a file picker. Flashing uses ZSA's published Zapp library in the normal build. QMK compilation remains an optional development backend without GUI setup. Oryx cloud limitations must be explained before upload; unrepresentable actions must never be silently removed. Decompiled sources must never be saved or included. Ship a library inventory and full acknowledgments.

## Brand Commitments

Native macOS controls, typography, keyboard navigation, and system appearance. Working name: KeyGuru, inferred from the repository name.

The user requested a beautiful application matching its playful app icon: a tangerine/apricot Cherry MX keycap on deep teal, viewed directly from the front and above. Native navigation and controls remain; coordinated color, rounded typography and tactile key surfaces carry the identity.

## Evidence on Hand

Installed Keymapp 1.3.7, REA static analysis of the installed executable, ZSA's public API schema, public firmware protocol, and official keyboard geometry. The user subsequently connected a STM32 Voyager: protocol 4 pairing, its six-layer layout, live press/release counting, same-layer control and public gRPC reads were verified. RGB/status writes returned no firmware errors and were restored. A default Voyager layout compiled locally; firmware was not flashed.

