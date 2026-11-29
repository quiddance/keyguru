# Keyboard rendering references

Voyager, Wireless Voyager, Moonlander, and ErgoDox EZ use measured vector contours from ZSA's printable drawings. Case boundaries, cap contours, key centers, non-square spacing, and rotations retain the source coordinates. The original PDFs and photographs are not bundled in the app.

| Model | Source | Calibration |
| --- | --- | --- |
| Voyager | [ZSA printable drawing](https://www.zsa.io/assets/voyager/1-1.pdf), pages 3–4 | Exact outer case Béziers and all 52 cap contours. Thumb rotations are approximately ±28.568°, preserving the measured 18.27 mm thumb width and 27.67 mm long cap. |
| Wireless Voyager | [ZSA printable drawing](https://www.zsa.io/assets/wireless-voyager/1-1.pdf), pages 3–4 | Both measured battery housings and all 52 cap contours. The battery cover joins the base plate at its shared edge. Independent model selection keeps the wired housing separate. |
| Moonlander | [ZSA printable drawing](https://www.zsa.io/1-1.pdf), pages 4/3 | All 72 outer cap contours, including the asymmetric orange keys at approximately ±40.032°. Outer wall, LED windows, and inner tenting leg follow the drawing. Intentional closures described below. |
| ErgoDox EZ | [ZSA printable drawing](https://ergodox-ez.com/static/1-1-ergodox.pdf), pages 3–4 | Exact outer case curves and all 76 cap contours, preserving rectangular caps, non-square pitch, and approximately ±23.483° thumbs. |
| Planck EZ | [Original ZSA page, archived](https://web.archive.org/web/20230628015551id_/https://www.zsa.io/planck), [retirement notice](https://blog.zsa.io/2307-goodbye-planck-ez/) | Published 234 × 82 mm body dimensions; nominal 47-key geometry. No manufacturer blueprint found. Corner profile and cap placement remain approximations. |

Every keyboard is shown without palm rests. Moonlander's thumb wings form one continuous body on each side, as requested: the two hinge gaps are bridged and the palm-rest attachment seam is closed. These small intentional deviations are recorded in the profile; they are not claimed as matching the manufacturing outline. The separate halves use a presentation split, not a measured distance between hands. Physical tenting and hinge adjustments are not tracked.

## Geometry and mappings

`macos/Sources/KeyGuru/Resources/KeyboardBlueprints.json` holds the measured geometry, exact world and normalized local paths, source URLs and SHA-256 digests, and per-half PDF registration transforms. Coordinates use 19.05 mm units (54 PDF points). Measured spacing is not rounded to nominal key units; both source halves are retained.

`scripts/generate-keyboard-geometry.py` copies the calibrated geometry into the shared core and normalized native fixture. Its `--check` mode runs during app and preview builds. Array order, matrix row/column identities, and QMK indexes are preserved, including the orange Moonlander keys at indexes 32 and 63. Layout bindings and saved user drafts are not rewritten. Firmware Chordal Hold hand/thumb classification uses stable model and matrix identities (QMK argument order for Planck), independently of drawing coordinates.

The native renderer resolves known matrix identities to the bundled measured geometry, so an older independent service cannot combine stale key positions with new case outlines. Unknown matrix identities retain their supplied positions and do not receive an unrelated case profile. Keyboard, Heatmap, Layout, and lighting-effect previews share the same contours. Calibrated caps have their physical gap built into their measured dimensions, with no extra fixed screen-space gutter. The tactile ledge stays within that footprint; shadows, lighting glow, and selection strokes may extend beyond it. Hit testing follows the exact cap contour.

## Overlay verification

The development preview exports the actual SwiftUI `KeyboardView` with blank caps, without opening a window:

```sh
scripts/render-previews.sh
build/KeyGuruPreviews.app/Contents/MacOS/KeyGuru --export-blueprints build/blueprint-verification/native
python3 scripts/verify-keyboard-blueprints.py \
  --pdf-dir /path/to/downloaded-drawings \
  --native-dir build/blueprint-verification/native \
  --output-dir .impeccable/review/blueprints
```

The verifier needs Pillow, NumPy, and PDFium in the development Python environment. Name the downloaded source files `voyager.pdf`, `wireless_voyager.pdf`, `moonlander.pdf`, and `ergodox.pdf`; their hashes must match the recorded sources. It renders the PDFs independently at 216 dpi and projects the native image onto each half at 45% opacity using the recorded registration, without fitting or stretching the result. The output includes all eight overlays and `metrics.json`. `scripts/calibrate-wireless-voyager.py /path/to/wireless_voyager.pdf` reproduces the wireless measurements from the public PDF; regenerate shared geometry afterward.

Raster checks compare filled native caps and case silhouettes against source paths, excluding translucent shadows and antialiased edges. At 162 pixels per unit, one pixel is approximately 0.118 mm. All cap and case comparisons pass the 98% intersection-over-union floor and the one-pixel boundary tolerance; ErgoDox's case has less than 0.003% unmatched raster pixels, below the 0.01% allowance. Native tests independently reproject every local path through its dimensions, rotation, and center at four scales, and check stale-service fallback, counts, and matrix identity handling.

This verifies fidelity to the published drawings, not a hardware measurement. For example, ErgoDox's printed 100 mm ruler measures about 99.913 mm in its own vector coordinates. Planck is explicitly excluded from blueprint verification.

## Readability

Interactive keyboard canvases keep at least a 64-point key pitch. Compound shortcuts request at least 88 points, three/four action stages 112 points, and five/six stages 144 points. Compound shortcuts with multiple stages receive at least 112 points, with extra width for more than four modifiers. Transparent keys use the inherited actions when calculating this size. Heatmaps reserve an additional 12 points for the count. Larger windows can expand the canvas; smaller windows scroll horizontally instead of shrinking below that minimum. Studio scrolls vertically and keeps its shared build/status bar fixed.

All assigned action stages appear on the keycap. Multi-action legends use compact stage labels (`Tap`, `Hold`, `2×`, `1×H`, `3×`, `2×H`); the accessible help gives their full names. Modifier symbols include L/R markers, including nested shortcuts and explicit modifier flags. Ordinary letter keycodes are never interpreted as modifier-wrapper aliases.

## Navigator accessories

The layout's left/right Navigator assignments appear beside the inner key columns. Both devices are circular: the [trackball](https://www.zsa.io/navigator/trackball) uses a raised ball, while the [trackpad](https://www.zsa.io/navigator/trackpad) uses a flat touch surface. These native vector representations follow ZSA's product references; no product photos are bundled. Configured accessories appear for Voyager, Moonlander, and ErgoDox geometries. Unused Voyager mounts offer setup directly on the layout.

Keyboard, Heatmap, and Studio Layout controls open a native popover anchored to the clicked accessory. Empty Voyager mounts offer Trackball/Trackpad setup. Trackballs expose pointer sensitivity, scrolling speed, and the global mouse layer; trackpads expose the mouse layer and a shortcut to the installed macOS companion app. Advanced settings are an explicit link that opens the Navigator group with the same side selected. Changes use the existing local editor commands and require a build and flash. A live keyboard canvas cannot edit a different open draft. Layer changes do not change the devices. Rendered assignments describe the saved or loaded layout, not hardware detection. Combo selection canvases show the configured accessories without navigating away from unsaved combo edits. Placement tests check that both sides stay inside the canvas and do not overlap key bounds.
