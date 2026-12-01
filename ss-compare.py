#!/usr/bin/env python3
"""Is SunnierSmiles' dialogue override set its feature, or a re-save of vanilla?

For every DIAL/INFO SunnierSmiles.esp overrides, decode it from vanilla and from the mod and
compare what a player would hear:
  INFO: the NAM1 response lines and the TRDT emotion/response metadata.
  DIAL: the FULL name and the DATA type/flags.
and what the game would evaluate: CTDA conditions and QSTI quest links.
"""
import json, subprocess, sys, os, collections

FT = os.path.expanduser('~/Games/NVForever-native/fnvtool')
SCH = os.path.expanduser('~/Games/NVForever-native/schemas/fnv')
MOD = os.path.expanduser('~/Library/Application Support/NVForever/mods/SunnierSmiles/SunnierSmiles.esp')
VAN = os.path.expanduser('~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data/FalloutNV.esm')


def decode(plugin, formid):
    out = subprocess.run([FT, 'esm', 'decode', '--schema', SCH, '--formid', formid, plugin],
                         capture_output=True, text=True)
    if out.returncode != 0:
        return None
    try:
        d = json.loads(out.stdout)
    except Exception:
        return None
    rs = d.get('records') or []
    return rs[0] if rs else None


def sigs(rec):
    """subrecord signature -> list of values (NAM1/TRDT/CTDA/QSTI/DATA/FULL/PNAM)."""
    m = collections.defaultdict(list)
    for s in rec.get('subrecords') or []:
        m[s['sig']].append(s.get('value'))
    return m


def text_of(rec):
    m = sigs(rec)
    return [v for v in m.get('NAM1', [])]


def emotions(rec):
    m = sigs(rec)
    return [(t.get('emotion_type'), t.get('emotion_value'), t.get('response_number'))
            for t in m.get('TRDT', []) if isinstance(t, dict)]


def conds(rec):
    m = sigs(rec)
    return sorted(json.dumps(c, sort_keys=True) for c in m.get('CTDA', []))


def quests(rec):
    m = sigs(rec)
    return [q for q in m.get('QSTI', [])]


inv = subprocess.run([FT, 'esm', 'inventory', MOD], capture_output=True, text=True)
recs = [r for r in json.loads(inv.stdout)['records'] if r['type'] in ('DIAL', 'INFO')]
print(f"{len(recs)} DIAL/INFO records in SunnierSmiles.esp")

rows = []
for r in recs:
    fid, typ = r['formid'], r['type']
    a = decode(VAN, fid)   # vanilla
    b = decode(MOD, fid)   # the mod
    if a is None or b is None:
        rows.append((fid, typ, 'undecodable', '', '', '', ''))
        continue
    if typ == 'INFO':
        ta, tb = text_of(a), text_of(b)
        ea, eb = emotions(a), emotions(b)
        ca, cb = conds(a), conds(b)
        qa, qb = quests(a), quests(b)
        text_state = 'same' if ta == tb else ('changed' if len(ta) == len(tb) else f'{len(ta)}->{len(tb)}')
        emo_state = 'same' if ea == eb else 'changed'
        cond_state = 'same' if ca == cb else ('+' + str(len(set(cb) - set(ca))) + '/-' + str(len(set(ca) - set(cb))))
        q_state = 'same' if qa == qb else f'{len(qa)}->{len(qb)}'
        rows.append((fid, typ, text_state, emo_state, cond_state, q_state, 'PNAM' if 'PNAM' in sigs(b) else ''))
    else:
        fa = sigs(a).get('FULL')
        fb = sigs(b).get('FULL')
        da, db = sigs(a).get('DATA'), sigs(b).get('DATA')
        qa, qb = quests(a), quests(b)
        rows.append((fid, typ,
                     'same' if fa == fb else 'FULL-changed',
                     'same' if da == db else 'DATA-changed',
                     'same' if qa == qb else f'{len(qa)}->{len(qb)}', '', ''))

c = collections.Counter(r[2] for r in rows)
print("\nINFO response-text state (vs vanilla):")
for k, n in c.most_common():
    print(f"  {k:12} {n}")

print("\nper record:")
print(f"  {'formid':12} {'type':5} {'text':10} {'emotion':8} {'conds':10} {'quest':8} pnam")
for r in rows:
    print(f"  {r[0]:12} {r[1]:5} {r[2]:10} {r[3]:8} {r[4]:10} {r[5]:8} {r[6]}")

# The decisive count: does any of them change what is said or how it is said?
feature = [r for r in rows if r[2] in ('changed',) or r[3] == 'changed' or r[2] == 'FULL-changed']
print(f"\nrecords where the player-visible text/emotion differs from vanilla: {len(feature)}")
for r in feature:
    print("  ", r)
