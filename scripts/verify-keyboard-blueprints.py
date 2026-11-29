#!/usr/bin/env python3
"""Overlay actual headless SwiftUI renders on the source PDFs, with raster footprint checks."""
import argparse
import hashlib
import json
from pathlib import Path

import numpy as np
import pypdfium2 as pdfium
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[1]


def polygons(commands):
    points = []
    for command in commands:
        op, *p = command
        if op == "m":
            if points:
                yield points
            points = [tuple(p)]
        elif op == "l":
            points.append(tuple(p))
        elif op == "c":
            start = points[-1]
            for step in range(1, 33):
                t = step / 32
                points.append(tuple((1-t)**3*start[i] + 3*(1-t)**2*t*p[i] +
                                    3*(1-t)*t*t*p[i+2] + t**3*p[i+4] for i in [0, 1]))
        elif op == "z":
            if points:
                yield points
            points = []
        else:
            raise ValueError(f"Unknown path command {op}")
    if points:
        yield points


def mask(paths, size, bounds, unit):
    result = Image.new("L", size)
    draw = ImageDraw.Draw(result)
    for commands in paths:
        for poly in polygons(commands):
            draw.polygon([((x-bounds[0])*unit, (y-bounds[1])*unit) for x, y in poly], fill=255)
    return np.asarray(result) > 0


def compare(actual, expected):
    intersection = np.count_nonzero(actual & expected)
    union = np.count_nonzero(actual | expected)
    dilated_expected = np.asarray(Image.fromarray(expected.astype(np.uint8)*255).filter(ImageFilter.MaxFilter(3))) > 0
    dilated_actual = np.asarray(Image.fromarray(actual.astype(np.uint8)*255).filter(ImageFilter.MaxFilter(3))) > 0
    outside = np.count_nonzero(actual & ~dilated_expected)
    missing = np.count_nonzero(expected & ~dilated_actual)
    return {"iou": intersection / max(1, union), "outside_one_pixel": int(outside),
            "missing_one_pixel": int(missing), "area_pixels": int(np.count_nonzero(expected)),
            "unmatched_fraction": (outside+missing) / max(1, np.count_nonzero(expected))}


def registrations(profile):
    if "source_page_to_world" in profile:
        return profile["source_page_to_world"].items()
    source = profile.get("source_pages", profile.get("halves"))
    return [(part["side"], {"page": part.get("page", part.get("source_page")),
                             "affine": part["source_page_to_world"]}) for part in source]


def verify(pdf_directory, native_directory, output_directory):
    profiles = json.loads((ROOT / "macos/Sources/KeyGuru/Resources/KeyboardBlueprints.json").read_text())
    manifest = json.loads((native_directory / "manifest.json").read_text())
    output_directory.mkdir(parents=True, exist_ok=True)
    report = {}
    for model, profile in profiles.items():
        record = manifest[model]
        native = Image.open(native_directory / record["image"]).convert("RGBA")
        rgba = np.asarray(native).astype(np.int16)
        bounds, unit = record["bounds"], record["pixels_per_unit"]
        expected_caps = mask(profile["key_paths"], native.size, bounds, unit)
        expected_case = mask(profile["case_paths"], native.size, bounds, unit)
        # Include the shaded bottom ledge; neutral case/shadow pixels have no warm red/blue difference.
        observed_caps = (rgba[:, :, 3] > 230) & (rgba[:, :, 0] > 150) & (rgba[:, :, 0]-rgba[:, :, 2] > 8)
        observed_case = rgba[:, :, 3] > 230
        cap_metrics, case_metrics = compare(observed_caps, expected_caps), compare(observed_case, expected_case)
        pdf_path = pdf_directory / f"{model}.pdf"
        digest = hashlib.sha256(pdf_path.read_bytes()).hexdigest()
        expected_digest = profile["sources"][0]["sha256"]
        assert digest == expected_digest, f"{model} PDF differs from the calibrated source"
        document = pdfium.PdfDocument(pdf_path)
        overlays = []
        for side, registration in registrations(profile):
            page = document[registration["page"]-1]
            reference = page.render(scale=3).to_pil().convert("RGBA")
            half = native.copy()
            alpha = half.getchannel("A")
            mid = round((profile["mirror_span"]/2-bounds[0])*unit)
            draw = ImageDraw.Draw(alpha)
            draw.rectangle((mid if side == "left" else 0, 0,
                            native.width if side == "left" else mid, native.height), fill=0)
            half.putalpha(alpha)
            a, b, c, d, tx, ty = registration["affine"]
            matrix = (unit*a/3, unit*c/3, unit*(tx-bounds[0]),
                      unit*b/3, unit*d/3, unit*(ty-bounds[1]))
            projected = half.transform(reference.size, Image.Transform.AFFINE, matrix, Image.Resampling.BICUBIC)
            projected.putalpha(projected.getchannel("A").point(lambda value: round(value*0.45)))
            overlay = Image.alpha_composite(reference, projected)
            draw = ImageDraw.Draw(overlay)
            draw.rectangle((10, 8, 970, 37), fill="white")
            draw.text((18, 14), f"{model} {side} — original PDF + actual SwiftUI at 45% opacity (216dpi)", fill="black")
            name = f"{model}-{side}-native-overlay.png"
            overlay.save(output_directory / name)
            overlays.append(name)
        document.close()
        report[model] = {"native_caps": cap_metrics, "native_case": case_metrics,
                         "raster_tolerance_mm": 19.05/unit, "source_sha256": digest,
                         "overlays": overlays,
                         "intentional_deviations": profile.get("intentional_deviations", [])}
        print(model, json.dumps({"caps": cap_metrics, "case": case_metrics}), flush=True)
    (output_directory / "metrics.json").write_text(json.dumps(report, indent=2) + "\n")
    for model, metrics in report.items():
        for name in ["native_caps", "native_case"]:
            assert metrics[name]["iou"] > 0.98, f"{model} {name} silhouette mismatch"
            assert metrics[name]["unmatched_fraction"] < 0.0001, f"{model} {name} exceeds one-pixel tolerance"


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--pdf-dir", type=Path, required=True)
    parser.add_argument("--native-dir", type=Path, required=True)
    parser.add_argument("--output-dir", type=Path, required=True)
    args = parser.parse_args()
    verify(args.pdf_dir, args.native_dir, args.output_dir)
