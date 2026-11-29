#!/usr/bin/env python3
"""Measure ZSA's public 1:1 Wireless Voyager drawing; retain numeric paths only."""
import hashlib
import json
import math
import sys
from pathlib import Path

import pypdfium2 as pdfium
from pypdfium2 import raw

ROOT = Path(__file__).resolve().parents[1]
PDF = Path(sys.argv[1])
UNIT = 54  # PDF points per 19.05 mm; the printed 10 cm ruler verifies this scale.
SPAN = 16
document = pdfium.PdfDocument(PDF)
profiles_path = ROOT / "macos/Sources/KeyGuru/Resources/KeyboardBlueprints.json"
profiles = json.loads(profiles_path.read_text())
logical = profiles["voyager"]["geometry"]


def points(obj):
    result = []
    for i in range(raw.FPDFPath_CountSegments(obj)):
        segment = raw.FPDFPath_GetPathSegment(obj, i)
        assert raw.FPDFPathSegment_GetType(segment) in [raw.FPDF_SEGMENT_MOVETO, raw.FPDF_SEGMENT_LINETO]
        x, y = raw.c_float(), raw.c_float()
        assert raw.FPDFPathSegment_GetPoint(segment, x, y)
        px, py = obj.get_matrix().on_point(x.value, y.value)
        result.append((px, 792 - py))
    return result


def commands(vertices):
    return [["m" if i == 0 else "l", *[round(v, 10) for v in p]] for i, p in enumerate(vertices)] + [["z"]]


geometry, caps, local_caps, cases, details, registrations = [], [], [], [], [], {}
for side, page_number in [("left", 3), ("right", 4)]:
    page = document[page_number - 1]
    assert page.get_size() == (612, 792)
    objects = list(page.get_objects(filter=[raw.FPDF_PAGEOBJ_PATH]))
    assert len(objects) == 296, "The drawing changed; recalibrate object selection."
    fingers = [points(objects[20 + i * 11]) for i in range(24)]
    center = lambda p: ((min(x for x, y in p) + max(x for x, y in p)) / 2,
                        (min(y for x, y in p) + max(y for x, y in p)) / 2)
    # Column stagger makes a global y sort incorrect; order within each physical column.
    fingers.sort(key=lambda p: center(p)[0])
    columns = [sorted(fingers[i:i+4], key=lambda p: center(p)[1]) for i in range(0, 24, 4)]
    outer_top = center(columns[0 if side == "left" else 5][0])
    top_y = min(center(p)[1] for p in fingers)
    origin = (outer_top[0] - (0.5 if side == "left" else 15.5) * UNIT, top_y - UNIT / 2)
    world = lambda p: ((p[0] - origin[0]) / UNIT, (p[1] - origin[1]) / UNIT)
    registrations[side] = {"page": page_number, "affine": [1/UNIT, 0, 0, 1/UNIT, -origin[0]/UNIT, -origin[1]/UNIT]}
    ordered = [columns[col][row] for row in range(4) for col in range(6)]
    ordered += [points(objects[i]) for i in ([284, 14] if side == "left" else [14, 284])]
    for index, vertices in enumerate(ordered):
        vertices = [world(p) for p in vertices]
        edges = [(math.dist(a, b), a, b) for a, b in zip(vertices, vertices[1:])]
        _, a, b = max(edges)
        angle = (math.degrees(math.atan2(b[1]-a[1], b[0]-a[0])) + 45) % 90 - 45
        if index < 24:
            assert abs(angle) < 0.001
            angle = 0
        theta = math.radians(angle)
        rotate = lambda p: (p[0]*math.cos(theta)+p[1]*math.sin(theta), -p[0]*math.sin(theta)+p[1]*math.cos(theta))
        flat = [rotate(p) for p in vertices]
        minx, maxx = min(p[0] for p in flat), max(p[0] for p in flat)
        miny, maxy = min(p[1] for p in flat), max(p[1] for p in flat)
        width, height = maxx-minx, maxy-miny
        cx, cy = (minx+maxx)/2, (miny+maxy)/2
        x, y = cx*math.cos(theta)-cy*math.sin(theta), cx*math.sin(theta)+cy*math.cos(theta)
        identity = logical[index + (0 if side == "left" else 26)]
        geometry.append({**identity, "x": x-width/2, "y": y-height/2, "w": width, "h": height, "rx": x, "ry": y, "r": angle})
        caps.append(commands(vertices))
        local_caps.append(commands([((p[0]-minx)/width, (p[1]-miny)/height) for p in flat]))
    body, battery = points(objects[11]), points(objects[18])
    # The manufacturer draws the battery cover across the top edge of the base plate.
    # Join their shared edge, preserving its measured curves instead of inventing a box.
    if side == "left":
        assert math.dist(body[117], battery[0]) < 0.01
        assert math.dist(body[126], battery[41]) < 0.01
        outline = body[:118] + battery[1:42] + body[126:]
    else:
        assert abs(body[161][0] - battery[9][0]) < 0.01
        assert math.dist(body[170], battery[45]) < 0.015
        outline = body[:162] + battery[9:46] + body[170:]
    cases.append(commands([world(p) for p in outline]))
    details.append(commands([world(p) for p in battery]))

profiles["wireless_voyager"] = {
    "model": "wireless_voyager", "unit_pdf": UNIT, "unit_mm": 19.05, "mirror_span": SPAN,
    "sources": [{"url": "https://www.zsa.io/assets/wireless-voyager/1-1.pdf", "pages": [3, 4], "sha256": hashlib.sha256(PDF.read_bytes()).hexdigest()}],
    "source_page_to_world": registrations, "geometry": geometry,
    "case_paths": cases, "detail_paths": details, "key_paths": caps, "key_paths_local": local_caps,
}
assert len(geometry) == 52
assert [(k["row"], k["col"], k["qmk_index"]) for k in geometry] == [(k["row"], k["col"], k["qmk_index"]) for k in logical]
profiles_path.write_text(json.dumps(profiles, separators=(",", ":")) + "\n")
print("Measured 52 keycaps and both battery housings from ZSA’s Wireless Voyager drawing.")
