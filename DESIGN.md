---
name: KeyGuru
description: A playful native macOS keyboard utility with warm actions and tactile keys on teal.
colors:
  action-light: "#bf4009"
  action-dark: "#ffae64"
  action-fill: "rgb(75% 25% 3.5%)"
  apricot: "rgb(100% 68% 39%)"
  ink: "rgb(3.5% 19% 21%)"
  canvas-light: "#f8f7f2"
  canvas-dark: "#10292c"
  sidebar-light: "#e4eeea"
  sidebar-dark: "#092024"
  plate-light: "#dce7e0"
  plate-dark: "#15383b"
  key-face-light: "#fffaed"
  key-face-dark: "#285054"
  key-shade-light: "#f2e9d6"
  key-shade-dark: "#244448"
  key-side-light: "#c5bca8"
  key-side-dark: "#071b1e"
  white: "#ffffff"
typography:
  title:
    fontFamily: "SF Pro Rounded, -apple-system, sans-serif"
    fontSize: "26pt"
    fontWeight: 600
  headline:
    fontFamily: "SF Pro Rounded, -apple-system, sans-serif"
    fontSize: "23pt"
    fontWeight: 600
  brand:
    fontFamily: "SF Pro Rounded, -apple-system, sans-serif"
    fontSize: "18pt"
    fontWeight: 600
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
  code:
    fontFamily: "SFMono-Regular, Menlo, monospace"
  key-label:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
    fontSize: "13pt"
    fontWeight: 400
  key-label-pressed:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
    fontSize: "13pt"
    fontWeight: 600
  key-count:
    fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif"
    fontSize: "10pt"
rounded:
  keycap: "6pt"
  plate: "20pt"
spacing:
  key-inset: "3pt"
  row: "4pt"
  inline: "8pt"
  control-group: "12pt"
  sidebar-inset: "16pt"
  plate-inset: "22pt"
  section: "24pt"
  page-inset: "28pt"
components:
  button-primary:
    backgroundColor: "{colors.action-fill}"
    textColor: "{colors.white}"
    typography: "{typography.body}"
  button-secondary:
    typography: "{typography.body}"
  menu-light:
    textColor: "{colors.action-light}"
  menu-dark:
    textColor: "{colors.action-dark}"
  input-code:
    typography: "{typography.code}"
  navigation-light:
    backgroundColor: "{colors.sidebar-light}"
    typography: "{typography.body}"
  navigation-dark:
    backgroundColor: "{colors.sidebar-dark}"
    typography: "{typography.body}"
  inspector:
    padding: "{spacing.control-group}"
  keyboard-plate-light:
    backgroundColor: "{colors.plate-light}"
    rounded: "{rounded.plate}"
    padding: "{spacing.plate-inset}"
  keyboard-plate-dark:
    backgroundColor: "{colors.plate-dark}"
    rounded: "{rounded.plate}"
    padding: "{spacing.plate-inset}"
  keycap-light:
    backgroundColor: "{colors.key-face-light}"
    typography: "{typography.key-label}"
    rounded: "{rounded.keycap}"
    padding: "{spacing.key-inset}"
  keycap-dark:
    backgroundColor: "{colors.key-face-dark}"
    typography: "{typography.key-label}"
    rounded: "{rounded.keycap}"
    padding: "{spacing.key-inset}"
  keycap-pressed:
    backgroundColor: "{colors.apricot}"
    textColor: "{colors.ink}"
    typography: "{typography.key-label-pressed}"
    rounded: "{rounded.keycap}"
    padding: "{spacing.key-inset}"
---

# Design System: KeyGuru

## Overview

**Creative North Star: "The Playful Keycap"**

The orange/apricot keycap on deep teal is the app's visual anchor. Rounded headings and sculpted keyboard surfaces bring the icon's warmth into a familiar macOS utility. The personality is playful and tactile; navigation, forms and control behavior remain native.

Light appearance pairs a warm paper canvas with pale teal structure and cream key faces. Dark appearance turns the same structure into deep teal layers. Color marks actions, selection and keyboard state without competing with labels. Operational content stays compact and readable, with room around the keyboard and clear grouping around controls.

**Key Characteristics:**
- Warm orange actions and apricot key feedback against teal structure.
- SF Rounded titles with standard system body text and SF Symbols.
- Physical keycap depth within otherwise restrained native surfaces.
- System appearance, native keyboard navigation and semantic text colors.

This is an initial scan of the native implementation in `macos/Sources/KeyGuru`, principally `Theme.swift`, `KeyboardView.swift`, `ContentView.swift`, `LayoutEditorView.swift`, `AcknowledgmentsView.swift`, `FirmwareView.swift` and `KeyGuruApp.swift`. The frontmatter records authored SwiftUI lengths in points; native text styles and control metrics remain platform-owned. The sidecar's HTML/CSS uses logical pixel approximations for browser previews, rather than replacement native components. Review captures in `.impeccable/review` inform appearance only: labeled design previews use synthetic data. This document makes no hardware, whole-app approval or external reference-board claim.

## Colors

The palette balances warm keycap color with quiet teal layers. The frontmatter is the normative source for authored colors, including separate light and dark values; decimal SwiftUI colors retain their exact percentage channels.

### Primary

- **Burnt Tangerine / Luminous Apricot** (`action-light`, `action-dark`): adaptive action tint, key selection outline, tinted native controls and explicitly tinted editor menus.
- **Burnt Tangerine Fill** (`action-fill`): prominent native action buttons in both appearances, paired with white labels. Keep this distinct from the adaptive action tint.
- **Apricot Keycap** (`apricot`): hardware-pressed key faces and the translucent heatmap wash.

### Neutral

- **Warm Paper / Deep Teal Canvas** (`canvas-light`, `canvas-dark`): the main detail background.
- **Pale Mint / Inky Teal Sidebar** (`sidebar-light`, `sidebar-dark`): the persistent navigation and lower status area.
- **Soft Sage / Teal Keyboard Plate** (`plate-light`, `plate-dark`): the recessed field behind keyboard geometry.
- **Cream / Muted Teal Key Face** (`key-face-light`, `key-face-dark`): the top of a resting key.
- **Warm Cream Shade / Deep Teal Shade** (`key-shade-light`, `key-shade-dark`): the bottom of its vertical face gradient.
- **Putty / Near-Black Teal Key Side** (`key-side-light`, `key-side-dark`): the small physical ledge beneath each key.
- **Deep Teal Ink** (`ink`): labels on apricot pressed keys in both appearances.
- **White** (`white`): labels on prominent buttons.

Primary and secondary prose, field surfaces, dividers, destructive roles, warning orange and native selection use SwiftUI/AppKit semantic colors. Preserve those adaptive roles instead of sampling screenshot pixels into fixed brand tokens. Native selection may retain the system highlight color.

**The State Rule.** A selected key has an action-colored outline; a pressed key has an apricot face and ink label. Selection and pressing remain visually distinct, including when they coincide.

The sidecar's eight-step OKLCH ramps are synthesized swatch previews, not additional production tokens.

## Typography

**Display Font:** the system rounded design, resolved as SF Pro Rounded on macOS.

**Body Font:** the default macOS system face.

**Label/Mono Font:** the system monospaced design for keycode fields, notices, paths and logs where the source requests it; heatmap counts use monospaced digits.

**Character:** friendly rounded headings give the app its voice. Standard body text keeps controls and dense operational information familiar. Use SF Symbols through native image and label APIs.

### Hierarchy

- **Title** (`title`): semibold page introductions, device/layout titles and notice titles.
- **Headline** (`headline`): the wrapping acknowledgments list introduction.
- **Brand** (`brand`): the sidebar app name.
- **Body** (`body`): native `.body`, `.callout`, `.headline`, `.title3` and `.caption` styles as appropriate to content. Their metrics and line heights are system-managed; no custom tracking or global line-height is authored.
- **Code** (`code`): native body or caption sizing with a monospaced design, selected by context.
- **Key label** (`key-label`, `key-label-pressed`): size caps recorded in the frontmatter. Actual size is the smaller of the cap and geometry scale × 0.26; labels allow two lines and shrink to a minimum factor of 0.65. Pressed labels become semibold.
- **Key count** (`key-count`): size cap recorded in the frontmatter; actual size is the smaller of the cap and geometry scale × 0.20.

**The Native Type Rule.** Keep SF Rounded for the established title roles, system text for controls and prose, and system monospace for technical values. Preserve native text-style metrics where the app has not authored a fixed size.

## Layout

The window uses a native navigation split view: a persistent sidebar and a detail area with a native title and toolbar. The sidebar has minimum, ideal and maximum widths of 190, 220 and 260 points. The default window is 1060 × 720 points, with a 720 × 500-point minimum.

Keyboard and editor content scroll vertically. Their page inset and section gaps use the corresponding frontmatter tokens. Native model-specific housing silhouettes replace the generic rounded plate: Voyager's stepped halves, Moonlander's integrated thumb wings, ErgoDox's angled clusters, and Planck's thin rectangular case. Omit palm rests on every model. Moonlander's body and thumb cluster share one continuous outline without spacers or mount details; its two five-sided orange keycaps rotate with the other thumb keys and retain their accent unless saved lighting overrides it. Reference drawings and geometry notes live in `docs/KEYBOARD_RENDERING.md`. Keep physical key positions, rotations, split, and non-square sizes intact. Voyager, Moonlander, and ErgoDox use exact cap contours, centers, and case boundaries derived from the printable drawings; source gaps are already included in cap dimensions, with no extra screen-space gutter. The tactile ledge stays inside each cap. Planck uses published body dimensions and nominal cap spacing until a blueprint is available. Interactive canvases preserve a 64-point minimum pitch, growing to 88–144 points (or more for eight-modifier shortcuts) for compound shortcuts and multiple action stages; smaller windows scroll horizontally rather than compressing the legends. Heatmaps reserve another 12 points for counts. All action stages remain visible with compact stage labels, and modifier symbols show their left/right side.

Lighting, Smart Layers, Service and firmware controls use native grouped forms with the scroll background hidden over the app canvas. The editor inspector is a native group box with a leading grid: horizontal spacing is 18 points, vertical spacing is 12 points. Use the existing control-group, sidebar-inset, section and page-inset rhythm for adjacent content rather than introducing a second spacing scale.

Acknowledgments adapts to its **detail area's** width. Below 640 points, the library list occupies the top 45% of available height and the notice scrolls below a divider. At wider sizes, a native horizontal split places a 220–300-point library list beside a notice area with a 280-point minimum. Let headings wrap and each pane scroll independently; the 640-point threshold is not a global app breakpoint.

## Elevation & Depth

Depth comes from tonal structure and the keyboard's physical construction. Canvas, sidebar and plate have separate values in both appearances. Resting key faces use a top-to-bottom gradient, a darker side offset down three points, a subtle white stroke and a small black shadow. Grouped forms, fields, buttons, toolbar materials and split dividers retain native rendering; do not infer new global shadow or glass tokens from them.

### Shadow Vocabulary

- **Keycap contact shadow:** SwiftUI black at 10% opacity, blur radius 1 point, vertical offset 3 points. The sidecar approximates this in CSS; the separate key side is a material ledge, not an ornamental offset shadow.
- **Keycap edge:** a white stroke at 12% opacity and 0.5-point width at rest, replaced by a two-point adaptive action stroke for selection.

**The Tactility Rule.** Concentrate custom physical depth on the keycaps. Let native controls and tonal containers provide the rest of the hierarchy.

Keyboard live state has no authored entrance or press animation. Preserve immediate state updates; native controls own their standard feedback. Do not add motion to the keyboard state path.

## Shapes

Small, gently rounded keycaps sit inside a more generously rounded keyboard plate. Their two authored corner radii are recorded in the frontmatter. Geometry rotation belongs to the physical keyboard, while the plate stays aligned with the window.

Buttons, menus, fields, list selection and group boxes keep their macOS shapes. The app does not define a universal pill, control radius or border style. The app icon is an existing raster brand mark: display it proportionally rather than rebuilding it as a glyph or changing its keycap silhouette.

## Components

### Buttons

Familiar native actions, with warmth on the prominent step.

- **Primary:** native bordered-prominent style with `action-fill` and white text. The same fill is used in light and dark appearance; the platform owns padding, radius, hover, focus and disabled rendering.
- **Secondary:** ordinary native buttons for supporting actions; keep native keyboard focus, disabled states and destructive roles.
- **Toolbar:** native labeled controls for refresh and window pinning, with accessible names and the existing pin help text.
- **Menus:** editor menus use native borderless buttons, adaptive action-colored labels and fixed intrinsic sizing. Preserve readable labels in dark appearance.

### Cards / Containers

Quiet grouping around the tactile instrument.

- **Keyboard plate:** the corresponding appearance's plate color, plate radius and plate inset.
- **Inspector:** native group box with the control-group inset; labels and fields align in the existing grid.
- **Forms:** native grouped sections over the canvas. Their material, boundaries and control spacing remain native rather than a custom card library.

### Inputs / Fields

Standard macOS editing with technical content where necessary.

- **Style:** use the existing native rounded-border text field for layout titles, layer names, imports, search and key bindings; forms may use their platform-default field style.
- **Type:** key binding fields use the system monospaced body style. Give every field a persistent native label or accessibility label; placeholder text is not the accessible name.
- **Focus / Disabled:** retain native focus rings, keyboard editing and disabled behavior. Errors are readable text or labeled warnings rather than color-only field decoration.
- **Picker / Toggle:** keep native pickers, steppers and switches. Color editing uses the shared InlineColorPicker requested by the user. Values remain accompanied by labels. Controls inherit the adaptive action tint where macOS honors it; native sidebar selection may retain the system highlight.

### Navigation

A native sidebar list with SF Symbol labels, vertical row inset and native selected, inactive-selected, hover and keyboard-focus states. A compact brand block sits above it; device and service status sit below. Keep native split-view resizing, navigation title and toolbar behavior. Do not recolor every selected sidebar row to match the keycap.

The primary order is Keyboard, Layout Studio, Heatmap, Lighting, Smart Layers, Flash, Service. Acknowledgments is a secondary text button beneath device status. Keyboard contains Keys and Navigator views; Navigator monitoring is not a separate primary destination. Its Configure action opens the Navigator category in Studio Settings.

Main Lighting controls the connected keyboard immediately. Its temporary overrides are distinct from saved firmware colors in Studio Layout and firmware effects in Studio Settings. Link to the saved settings directly and state which scope each screen controls.

Navigator accessories sit between the keyboard halves in Keys, Heatmap, and Studio Layout. A shaded coral sphere identifies a trackball; a flat circular touch surface with an etched gesture symbol identifies a trackpad. Keep their type labels visible and expose the side in accessible names. A quiet plus target on an unused Voyager mount opens setup. Clicking a device opens an anchored native popover with its type, side, and a short set of controls. Empty mounts offer two physical device choices. Trackball controls cover pointer sensitivity, scroll speed, and mouse-layer activation; trackpads offer mouse-layer activation and a link to the macOS companion for host gestures. A compact actions menu changes type or removes the accessory. Advanced settings are an explicit link to the global Navigator category with the same side selected; these settings apply to the whole layout. A canvas showing a different layout from the current draft remains read-only. Render assignments from layout metadata, without implying that an accessory is physically connected. Selection-only combo canvases retain configured accessories as decoration.

### Keyboard Keycap

The signature component is a physical-looking key that remains an accessible button.

- **Rest:** gradient from key face to key shade, visible key side, contact shadow, subtle white edge and system primary text.
- **Pressed:** flat apricot face, deep teal ink and semibold label; this is hardware state, independent of pointer or inspector selection.
- **Selected:** adaptive action outline while preserving the current resting or pressed face; illuminated keys use their contrasting ink for the outline. Clicking the selected key clears selection.
- **Saved lighting:** Studio illuminates the whole key face and casts a bounded colored glow. Individual key colors override the current layer color. Black or white ink is chosen by relative luminance; inherited transparent keys desaturate the face and soften the glow while retaining the inheritance marker and readable legends. This is a saved-color preview, not a simulation of firmware animations.
- **Heatmap:** a count beneath the label and an apricot overlay only when the count is positive. Overlay opacity is 0.08 + normalized intensity × 0.20. Keep the numeric count visible so hue is not the only indicator.
- **Accessibility:** native button semantics, key label, row, column, pressed state and count in the accessible name; tap/hold actions in the native help tooltip.

### Layout Layers

The editor's horizontal layer strip keeps compact numbered capsules in the existing teal palette. Native AppKit buttons provide context menus for rename, move left/right, and delete, with the same actions available through Manage Layers. Rename uses a focused native text field; deletion confirms its scope and remains undoable.

Studio has Layout, Combos, and Settings workspaces. The tabs use their intrinsic width and align with the layout title and content at the 20-point leading inset. Scope badges are omitted: Layout owns the layer strip, key assignments, individual key colors, and layer lighting above the keyboard; Combos and Settings apply across the layout and do not display the layer strip. Each combo can still choose its own trigger and enabled layers. Preserve the current layer when moving between workspaces.

The combo editor centers its scrollable keyboard on the selected trigger keys' bounding area, using calibrated positions and rotations. Native scrolling clamps the offset at the keyboard's edges. Selection and viewport-size changes recenter it; ordinary form edits leave manual scrolling intact. An empty selection does not move the viewport.

Dragging uses a pixel snapshot of the original button at its original size. The source slot collapses and siblings reposition over 200 ms with a decelerating curve. A dashed action-colored capsule reserves exactly the dragged button's dimensions at the destination; changing that destination requests the system alignment haptic. A stable placeholder zone prevents repeated feedback from moving siblings. Escape and outside drops restore the original order. Reduce Motion removes spatial animation while retaining the placeholder and system feedback. Reordering remaps local and imported layer actions and combos; referenced deletions explain which binding or combo needs changing.

### Studio Settings

Settings has its own category sidebar and an independently scrolling detail pane. The sidebar uses native List selection, SF Symbols, and a search field; it stays 164 points wide in a compact detail area and 198 points otherwise. Search matches setting titles, groups, descriptions, and lighting-effect names, selecting a matching group when necessary. An empty result uses the native search empty state.

The detail pane opens with its category title and a concise description. Setting rows pair a readable explanation with a native switch or a numeric control, show numeric limits and defaults, and provide an individually labeled reset action. Continuous tuning uses a native slider with an adjacent exact-value field and unit; tap counts retain a stepper. Slider values stay local during dragging and commit once on release. Keyboard and accessibility adjustments commit after a short quiet period, and pending adjustments flush when leaving the control. Typed values save on submission or loss of focus after integer/range validation; duplicate callbacks do not create another edit. Reset and undo resynchronize the displayed value. Navigator tuning shares the same numeric control and captures the edited side when saving. Lighting effects use adaptive checkbox columns, a selected count, and All/None actions. Navigator configuration belongs in the settings sidebar; Keyboard's Navigator view monitors live pointing reports. Changes remain local until a firmware build and flash.

Lighting effects opens with a keyboard preview using the shared physical geometry, including rotated thumb keys. A native effect picker, play/pause button, inline color picker and speed slider are local audition controls. They never save settings or send keyboard commands. Included/excluded status refers to the existing firmware checkboxes; each effect’s eye button selects it and brings the preview into view without changing inclusion. Reactive effects show simulated typing and support clicking a key or using the accessible Simulate Press button.

### Inline Colors

Live lighting, saved layer colors, individual key colors and effect previews share one embedded color component. It has a saturation/brightness pad, a hue rail, a named palette of nine swatches, a current-color sample and a hex field. No native color panel opens. Three- and six-digit RGB hex inputs are accepted; incomplete or invalid values never change the selection and are restored to the last valid value when focus leaves the field. There is no opacity control because keyboard lighting is RGB.

The pad supports left/right arrows for saturation and up/down for brightness. The hue rail supports arrow adjustment. Both have visible focus and expose separately labeled sliders to accessibility clients. Disabled editors dim the entire component and reject gesture changes as well as keyboard changes. Hue is retained through white, gray and black so editing brightness or saturation does not unexpectedly change the chosen hue. A single Appearance action in the key inspector opens label and color editing, with the current color as a small icon badge. Per-key appearance keeps a fixed padded footer and scrollable content to accommodate the inline controls.

Studio’s compact 32-point icon controls form two groups: copy, swap, and layer lighting above the keyboard; appearance, macros, and timing options beside the selected key. Copy and swap retain an active outline and explicit destination instructions. Tooltips show an action name and short explanation after a 400 ms hover or native keyboard focus, stay inside the workspace, and never intercept clicks. Native menus dismiss the tooltip. Each control also exposes its full name and explanation to accessibility clients.

The preview draws one Canvas at up to 24 frames per second, separate from the editable keyboard’s native button hierarchy. It pauses when inactive, honors Reduce Motion with a still frame, and keeps static effects still. Its original, illustrative patterns follow the families described in [QMK’s RGB Matrix documentation](https://docs.qmk.fm/features/rgb_matrix); they do not execute firmware or reproduce LED wiring, calibration or timing exactly. Explain that approximation beside the controls. No third-party animation implementation or dependency is included.

The sidecar previews primary and secondary buttons, a menu, a technical text field, navigation, an inspector, keycaps and a toggle. These self-contained browser approximations expose hover, focus and applicable active/checked states without adding application behavior or dependencies.

## Do's and Don'ts

### Do:

- Do match each authored light surface to its dark counterpart and keep semantic system text adaptive.
- Do distinguish the fixed prominent-button fill from the adaptive action tint and apricot pressed-key face.
- Do preserve SF Rounded title roles, native body styles and readable monospaced technical values.
- Do preserve physical keyboard geometry, immediate live feedback and numeric heatmap counts.
- Do let acknowledgments headings wrap and switch its detail panes at the source-defined threshold.
- Do retain native control semantics, focus, disabled states, destructive roles and accessible labels.

### Don't:

- Don't treat key selection, hardware pressing and heatmap intensity as the same visual state.
- Don't replace native navigation, menus and form controls with a custom web-style control system.
- Don't spread the keycap's physical ledge and contact shadow across unrelated containers.
- Don't add a global fixed text color, control radius, motion scale or app breakpoint that the source does not define.
- Don't use synthetic preview data, screenshot chrome or browser approximation metrics as new production design tokens.


## Studio builds and file flashing

Studio shares one fixed bottom bar across Layout, Combos, and Settings. It owns the Saved locally status, Updating state, and build/flash guidance; key inspectors, setting groups, and lighting popovers do not repeat those reminders. The Build on Oryx action sits beside a short description of the private copy upload. Connect Oryx opens the existing account library. During a job, the bar shows the current phase and cancellation control. After download and exact-target validation, it shows Firmware ready, the private Oryx copy link and Flash. Any draft edit returns it to Build. Cloud export limitations appear above the action with a key-specific explanation. Failed jobs remain visible and can be retried. The separate Flash page contains only a firmware picker, exact hardware revision, boot-mode instructions, confirmation and progress. QMK checkout setup is outside the product flow.

The service avoids publishing identical snapshots to SwiftUI. Decode off the main thread, reduce polling outside live pages, and avoid repeating keyboard-wide calculations per key.


## Action editor sheets

The action composer owns one 640 × 540-point sheet for keys and macros. Its stage title and native segmented action-type picker share a single header over the canvas, with 24-point top and side insets. The key picker uses the same canvas and a clearly separated search field. Its footer reserves its intrinsic height and 24-point padding, keeping controls clear of the rounded sheet edge. Cancel sits beside Use Action or Save Macro at the trailing edge; Escape cancels and Return activates the default action. No custom × close button is used. Standalone combo and macro-step pickers use the same spacing and button placement in a 640 × 520-point sheet.

Add action keeps missing key-action stages first and lists all six macro stages directly under a native Macros section. Opening a macro does not depend on hovering or opening a nested submenu.

Wireless Voyager uses its own measured battery-housing outline while retaining the established keycap treatment. Connection controls name USB or Bluetooth. Battery status belongs below the live layout title, with separate Left/Right labels; missing readings say Unknown rather than showing an empty battery. Bluetooth discovery is an explicit Service preference and is off by default. The Flash page only shows transport/device selection and radio-bundle guidance for Wireless Voyager. Studio follows the matching active connection and names Bluetooth in its Flash action and confirmation. Older services show restart guidance instead of accepting unsupported controls.
