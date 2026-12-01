#!/usr/bin/env python3
"""Which SunnierSmiles INFO records are a re-save of vanilla plus an IsPS3 condition?

For each INFO it overrides: response text identical to vanilla?  Is a condition with function 523
(IsPS3) present that vanilla does not have?  Those records carry no feature and can never play on
PC, so they are candidates for deletion from the mod's plugin (letting vanilla/FPGE win).
"""
import json, subprocess, os

FT = os.path.expanduser('~/Games/NVForever-native/fnvtool')
SCH = os.path.expanduser('~/Games/NVForever-native/schemas/fnv')
MOD = os.path.expanduser('~/Library/Application Support/NVForever/mods/SunnierSmiles/SunnierSmiles.esp')
VAN = os.path.expanduser('~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data/FalloutNV.esm')


def rec(plugin, fid):
    out = subprocess.run([FT, 'esm', 'decode', '--schema', SCH, '--formid', fid, plugin],
                         capture_output=True, text=True)
    if out.returncode != 0:
        return None
    rs = json.loads(out.stdout).get('records') or []
    return rs[0] if rs else None


def sub(r):
    d = {}
    for s in r.get('subrecords') or []:
        d.setdefault(s['sig'], []).append(s.get('value'))
    return d


inv = json.loads(subprocess.run([FT, 'esm', 'inventory', MOD],
                                capture_output=True, text=True).stdout)
infos = [r['formid'] for r in inv['records'] if r['type'] == 'INFO']
rows = []
for fid in infos:
    a, b = rec(VAN, fid), rec(MOD, fid)
    if a is None or b is None:
        rows.append((fid, 'undecodable', '', '', ''))
        continue
    sa, sb = sub(a), sub(b)
    text_same = sa.get('NAM1') == sb.get('NAM1')
    def fnset(s):
        return sorted(json.dumps(c, sort_keys=True) for c in s.get('CTDA', []))
    conds_same = fnset(sa) == fnset(sb)
    def isps3(s):
        return sum(1 for c in s.get('CTDA', []) if isinstance(c, dict) and c.get('function') == 523)
    added = isps3(sb) - isps3(sa)
    rows.append((fid, 'same' if text_same else 'TEXT', 'same' if conds_same else 'COND',
                 f"+{added}", 'DELETABLE' if (text_same and added > 0 and isps3(sb) > 0) else ''))

print(f"{len(infos)} INFO records")
print(f"  text identical to vanilla: {sum(1 for r in rows if r[1] == 'same')}")
print(f"  conditions differ:        {sum(1 for r in rows if r[2] == 'COND')}")
print(f"  IsPS3 added:              {sum(1 for r in rows if r[3].startswith('+') and r[3] != '+0')}")
print(f"  DELETABLE (no feature, broken on PC): {sum(1 for r in rows if r[4] == 'DELETABLE')}")
print()
for r in rows:
    if r[4] == 'DELETABLE':
        print("  ", r[0], r[1], r[2], 'isps3', r[3])
print("\nother records whose conditions differ from vanilla:")
for r in rows:
    if r[2] == 'COND' and r[4] != 'DELETABLE':
        print("  ", r[0], 'text', r[1], 'isps3', r[3])
