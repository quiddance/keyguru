#!/usr/bin/env python3
"""Include all locked dependencies, including optional/build/test/other-platform packages."""
import argparse
import json
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
UPSTREAM = ROOT / "licenses/upstream"


def generate():
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--all-features", "--format-version", "1"], cwd=ROOT))
    entries = []
    for p in metadata["packages"]:
        if p["source"] is None:
            continue
        directory = pathlib.Path(p["manifest_path"]).parent
        files = sorted(f for f in directory.rglob("*") if f.is_file() and
                       f.name.lower().startswith(("license", "licence", "copying", "copyright", "notice", "unlicense")) and
                       f.suffix.lower() not in {".rs", ".c", ".h", ".py", ".toml", ".json"})
        if p.get("license_file"):
            files.append(directory / p["license_file"])
        name, license_name, repository, note = p["name"], p["license"], p["repository"] or "", ""
        if name.startswith("protoc-bin-vendored"):
            files += [UPSTREAM / "protoc-bin-vendored-MIT.txt", UPSTREAM / "protobuf-BSD.txt"]
            note = "Build tool. The vendored protoc 36.2 executable also carries the Protocol Buffers BSD notice."
        if name.startswith("winapi-") and not files:
            files = [UPSTREAM / "winapi-MIT.txt"]
        if name == "r-efi":
            files.append(directory / "AUTHORS")
        if repository == "https://github.com/madsmtm/objc2":
            files = [UPSTREAM / "objc2-license.md", UPSTREAM / "MIT.txt"]
            note = "Used under the MIT license option. Upstream authors: " + ", ".join(p["authors"]) + ". The upstream license index and MIT terms follow."
        if name in {"jni", "jni-macros", "jni-sys-macros", "rustls-platform-verifier-android"}:
            notice = "jni" if name in {"jni", "jni-macros"} else "jni-sys" if name == "jni-sys-macros" else "rustls-platform-verifier"
            files = [UPSTREAM / (notice + "-MIT.txt")]
            note = "Used under the MIT license option; notice from the package's exact upstream source commit."
        if name.startswith("zapp-"):
            files = [UPSTREAM / "zapp-LICENSE.md"]
            license_name, repository = "MIT + Commons Clause", "https://github.com/zsa/zapp"
            note = "ZSA protocol, USB/Bluetooth transport, firmware parsing and updates. Source available with an additional sale restriction; not an unrestricted open-source license. Pinned commit b05dc121c9028b30cb5c30177f45e50ec083f0dc."
        assert files, f"Missing license text: {name} {p['version']}"
        texts = []
        for file in dict.fromkeys(files):
            value = "\n".join(line.rstrip() for line in file.read_text(encoding="utf-8").splitlines()).strip()
            assert value, f"Empty license: {file}"
            if value not in [v[1] for v in texts]:
                texts.append((str(file.relative_to(directory)) if file.is_relative_to(directory) else file.name, value))
        entries.append(dict(id=f"{name}@{p['version']}", name=name, version=p["version"],
                            license=license_name, repository=repository, note=note,
                            text="\n\n".join(f"{title}\n\n{value}" for title, value in texts)))
        if name == "hidapi":
            vendor = directory / "etc/hidapi"
            header = (vendor / "hidapi/hidapi.h").read_text()
            version = ".".join(re.search(r"#define HID_API_VERSION_" + part + r"\s+(\d+)", header)[1]
                               for part in ["MAJOR", "MINOR", "PATCH"])
            entries.append(dict(id="HIDAPI@" + version, name="HIDAPI (native library)", version=version,
                                license="BSD-3-Clause", repository="https://github.com/libusb/hidapi",
                                note="Native HIDAPI code vendored by hidapi-rs; used under its BSD license option.",
                                text=(vendor / "LICENSE-bsd.txt").read_text().strip()))
    for name, version, license_name, repository, note, file in [
        ("ZSA Keyboard API schema", "upstream", "MIT", "https://github.com/zsa/kontroll",
         "The published protocol definition is included in proto/keymapp.proto.", ROOT / "proto/LICENSE"),
        ("ZSA QMK keyboard data", "firmware25", "GPL-2.0", "https://github.com/zsa/qmk_firmware",
         "Logical key mappings and the searchable keycode catalog are derived from public QMK data files. QMK and ZSA community modules are external firmware build tools, not linked into KeyGuru.", UPSTREAM / "qmk-GPL-2.0.txt")]:
        entries.append(dict(id=name, name=name, version=version, license=license_name, repository=repository,
                            note=note, text=file.read_text().strip()))
    entries.sort(key=lambda p: (p["name"].lower(), p["version"]))
    assert len({p["id"] for p in entries}) == len(entries)
    assert len(entries) == len([p for p in metadata["packages"] if p["source"]]) + 3
    introduction = ("KeyGuru thanks these projects and their contributors. This inventory covers all locked Cargo dependencies, "
                    "including firmware, development, build and other-platform packages; not every package is linked "
                    "into every app build. SwiftUI, AppKit and ServiceManagement are Apple system frameworks. No Keymapp "
                    "implementation source is included. Physical case and keycap outlines use ZSA's published dimensional drawings, "
                    "with source links and provenance in docs/KEYBOARD_RENDERING.md; the original drawings are not bundled.\n\nZapp is source available under MIT plus the Commons Clause, which restricts "
                    "sale. Other components retain their respective licenses.")
    document = "# Third-party acknowledgments\n\n" + introduction + "\n\n| Library | Version | License |\n| --- | --- | --- |\n"
    document += "".join(f"| [{p['name']}]({p['repository']}) | {p['version']} | {p['license']} |\n" for p in entries)
    for p in entries:
        document += f"\n## {p['name']} {p['version']}\n\nLicense: {p['license']}\n\nSource: {p['repository']}\n\n"
        document += (p["note"] + "\n\n" if p["note"] else "") + "```text\n" + p["text"] + "\n```\n"
    return {ROOT / "THIRD_PARTY_NOTICES.md": document,
            ROOT / "macos/Resources/Acknowledgments.json": json.dumps(dict(introduction=introduction, libraries=entries), indent=2, ensure_ascii=False) + "\n"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="fail if generated notices are stale")
    options = parser.parse_args()
    for path, content in generate().items():
        if options.check:
            assert path.exists() and path.read_text() == content, f"Regenerate {path.name}"
        else:
            path.write_text(content)
    print("Third-party inventory and full license notices verified.")
