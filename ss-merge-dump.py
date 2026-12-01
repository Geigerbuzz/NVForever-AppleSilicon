#!/usr/bin/env python3
"""Dump the four contested records from every plugin that defines them."""
import json, subprocess, os, collections

FT = os.path.expanduser('~/Games/NVForever-native/fnvtool')
SCH = os.path.expanduser('~/Games/NVForever-native/schemas/fnv')
M = os.path.expanduser('~/Library/Application Support/NVForever/mods')
DATA = os.path.expanduser('~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data')

PLUGINS = [
    ('vanilla', os.path.join(DATA, 'FalloutNV.esm')),
    ('FPGE', os.path.join(M, 'FPGE/Functional Post Game Ending.esm')),
    ('SunnierSmiles', os.path.join(M, 'SunnierSmiles/SunnierSmiles.esp')),
    ('IGotARite', os.path.join(M, 'IGotARite/IGotARite.esp')),
]
RECORDS = ['0x000000C8', '0x000000D2', '0x0015EBEF', '0x0010656E']
FN = {523: 'IsPS3', 72: 'GetIsPlayableRace?', 0: 'GetValue?'}


def decode(plugin, fid):
    out = subprocess.run([FT, 'esm', 'decode', '--schema', SCH, '--formid', fid, plugin],
                         capture_output=True, text=True)
    if out.returncode != 0:
        return None
    try:
        rs = json.loads(out.stdout).get('records') or []
    except Exception:
        return None
    return rs[0] if rs else None


for fid in RECORDS:
    print(f"\n===== {fid} =====")
    for name, plugin in PLUGINS:
        if not os.path.exists(plugin):
            print(f"  {name}: <not installed>")
            continue
        r = decode(plugin, fid)
        if r is None:
            print(f"  {name}: <not defined>")
            continue
        print(f"  {name} ({r['type']}):")
        q = []
        c = []
        texts = []
        for s in r.get('subrecords') or []:
            if s['sig'] == 'QSTI':
                q.append(s.get('value'))
            elif s['sig'] == 'CTDA':
                v = s.get('value') or {}
                c.append(f"fn={v.get('function')}({FN.get(v.get('function'), '?')}) cmp={v.get('comparison')} "
                         f"val={v.get('comparison_value')} param={v.get('param_1')} run={v.get('run_on')}")
            elif s['sig'] == 'NAM1':
                texts.append(s.get('value'))
            elif s['sig'] in ('PNAM', 'DATA', 'FULL'):
                texts.append(f"{s['sig']}={json.dumps(s.get('value'))[:40]}")
        if q:
            print(f"    QSTI x{len(q)}: {q}")
        for line in c:
            print(f"    CTDA: {line}")
        for t in texts:
            print(f"    {t[:100]}")
