#!/usr/bin/env python3
"""Keep the Rust geometry and native fixture in step with the measured blueprint data."""
import argparse
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CORE = ROOT / "crates/keyguru-core/src/geometry.json"
PROFILES = ROOT / "macos/Sources/KeyGuru/Resources/KeyboardBlueprints.json"
FIXTURE = ROOT / "macos/Tests/Fixtures/geometry.json"
COUNTS = {"voyager": 52, "wireless_voyager": 52, "moonlander": 72, "ergodox": 76}


def generate():
    profiles = json.loads(PROFILES.read_text())
    geometry = json.loads(CORE.read_text())
    assert set(profiles) == set(COUNTS), "Unexpected keyboard blueprint models"
    for model, count in COUNTS.items():
        profile = profiles[model]
        keys = profile["geometry"]
        assert len(keys) == len(profile["key_paths_local"]) == len(profile["key_paths"]) == count
        assert len(profile["case_paths"]) == 2
        identities = lambda rows: [(k["row"], k["col"], k["qmk_index"]) for k in rows]
        assert identities(keys) == identities(geometry.get(model, geometry["voyager"])), f"{model} logical key order changed"
        assert sorted(k["qmk_index"] for k in keys) == list(range(count))
        for key in keys:
            assert all(math.isfinite(key[k]) for k in ["x", "y", "w", "h", "r", "rx", "ry"])
            assert key["w"] > 0 and key["h"] > 0
        geometry[model] = keys
    fixture = {model: [dict({"w": 1, "h": 1, "r": 0}, **key) for key in keys]
               for model, keys in geometry.items()}
    return {CORE: geometry, FIXTURE: fixture}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    options = parser.parse_args()
    for path, value in generate().items():
        if options.check:
            assert json.loads(path.read_text()) == value, f"Regenerate {path}"
        else:
            path.write_text(json.dumps(value, separators=(",", ":")) + "\n")
    print("Blueprint geometry and native fixtures verified; logical key identities preserved.")
