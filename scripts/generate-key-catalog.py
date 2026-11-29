#!/usr/bin/env python3
"""Extract keycode facts from the public QMK data files; no Oryx source is retained."""
import json
import pathlib
import sys
import re
import hjson

root = pathlib.Path(__file__).resolve().parents[1]
qmk = pathlib.Path(sys.argv[1])
constants = qmk / 'data/constants/keycodes'
codes = {}
for path in sorted(constants.glob('keycodes_*.hjson')):
    data = hjson.loads(path.read_text()) if path.stat().st_size else {}
    for address, item in data.get('keycodes', {}).items():
        if not isinstance(item, dict):
            continue
        codes[address] = {**codes.get(address, {}), **item}
items = []
for address, item in codes.items():
    if 'key' not in item or item['key'] == 'SAFE_RANGE':
        continue
    code = item['key']
    items.append(dict(code=code, label=item.get('label') or code.removeprefix('KC_').replace('_', ' ').title(),
                      category=item.get('group', 'System').replace('_', ' ').title(), aliases=item.get('aliases', []), basic=int(address, 16) <= 255))
for path in sorted((constants / 'extras').glob('*.hjson')):
    locale = path.name.removeprefix('keycodes_').split('_0.')[0]
    data = hjson.loads(path.read_text()) if path.stat().st_size else {}
    for item in data.get('aliases', {}).values():
        items.append(dict(code=item['key'], label=item.get('label') or item['key'], category=locale.replace('_', ' ').title(), aliases=item.get('aliases', []), basic=True, header='keymap_' + locale + '.h'))
for path in sorted((qmk / 'modules/zsa').glob('*/qmk_module.json')):
    data = hjson.loads(path.read_text())
    for item in data.get('keycodes', []):
        items.append(dict(code=item['key'], label=item['key'].replace('_', ' ').title(), category=data['module_name'], aliases=item.get('aliases', [])))
unique = {item['code']: item for item in items}
for alias, target in re.findall(r'^#define ([A-Z_0-9]+) ([A-Z_0-9]+)\s*$', (qmk / 'quantum/quantum_keycodes_legacy.h').read_text(), re.M):
    if target in unique:
        unique[target]['aliases'].append(alias)
for item in unique.values():
    item['aliases'] = sorted(set(item['aliases']) - {'!reset!'})
    unsupported = {
        'Kb': 'Reserved for custom firmware code.', 'User': 'Reserved for custom firmware code.',
        'Macro': 'This reserved macro slot has no recorded macro. Use the Macro editor instead.',
        'Midi': 'MIDI is not supported by the local firmware builder yet.',
        'Audio': 'Audio requires firmware and speaker support that the local builder does not configure.',
        'Sequencer': 'The audio sequencer is not supported by the local builder yet.',
        'Joystick': 'Joystick output is not supported by the local builder yet.',
        'Programmable Button': 'Programmable-button reports are not configured by the local builder.',
        'Connection': 'Wireless connection controls are unavailable on these wired keyboards.',
        'Mouse Jiggler': 'The mouse-jiggler firmware module is not enabled by this builder.'}
    if item['category'] in unsupported:
        item['unavailable_reason'] = unsupported[item['category']]
    code = item['code']
    if item['category'] == 'Steno':
        item['requires_setting'] = 'stenography'
        item['setting_label'] = 'Stenography'
    if code.startswith('QK_DYNAMIC_MACRO_'):
        item['requires_setting'] = 'enableDynamicMacros'
        item['setting_label'] = 'Dynamic macro recording'
    if code.startswith('QK_AUTO_SHIFT_'):
        item['requires_setting'] = 'autoshift'
        item['setting_label'] = 'Auto Shift'
    if code.startswith('QK_SPACE_CADET_'):
        item['requires_setting'] = 'enableSpaceCadet'
        item['setting_label'] = 'Space Cadet keys'
unique['KG_CONSUMER_019E'] = dict(code='KG_CONSUMER_019E',label='Lock screen (macOS)',category='System',aliases=['MAC_LOCK'],basic=False)
# ZSA's wireless module is newer than some local QMK checkouts.
unique['BLE_MENU'] = dict(code='BLE_MENU',label='Bluetooth connections',category='ZSA Wireless',aliases=['BT_MENU'],basic=False)
unique['ZSA_SHIP_MODE'] = dict(code='ZSA_SHIP_MODE',label='Power off keyboard',category='ZSA Wireless',aliases=['ZSA_SHP'],basic=False)
assert 'KC_A' in unique and 'KC_MS_DBL_CLICK' in unique and len(unique) > 1000
assert 'KC_MS_BTN1' in unique['QK_MOUSE_BUTTON_1']['aliases']
destination = root / 'crates/keyguru-core/src/key-catalog.json'
destination.write_text(json.dumps(sorted(unique.values(), key=lambda x: x['code']), ensure_ascii=False, separators=(',', ':')) + '\n')
print(f'{len(unique)} keycodes → {destination}')
