"""Compare record winners: NVForever's order (masters_first over plugins.txt order)
vs the original game's order (ESM-flagged files first, then ESPs, each in list order)."""
import os, struct, sys, collections

HOME = os.path.expanduser("~/Library/Application Support/NVForever")
DATA = os.path.expanduser("~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data")

active = [l[1:].strip() for l in open(os.path.join(HOME, "plugins.txt"), encoding="utf-8", errors="replace")
          if l.startswith("*")]

# index plugin files: mods/<mod>/<plugin> then Data
idx = {}
for f in os.listdir(DATA):
    idx.setdefault(f.lower(), os.path.join(DATA, f))
mods = os.path.join(HOME, "mods")
for m in sorted(os.listdir(mods)):
    d = os.path.join(mods, m)
    if os.path.isdir(d):
        for f in os.listdir(d):
            if f.lower().endswith((".esm", ".esp")):
                idx[f.lower()] = os.path.join(d, f)   # later mod folder wins (approximation)

def header(path):
    with open(path, "rb") as fh:
        h = fh.read(24)
        assert h[:4] == b"TES4"
        size, flags = struct.unpack_from("<II", h, 4)
        body = fh.read(size)
    masters, i = [], 0
    while i < len(body):
        t, n = body[i:i+4], struct.unpack_from("<H", body, i+4)[0]
        if t == b"MAST":
            masters.append(body[i+6:i+6+n].rstrip(b"\0").decode("latin-1"))
        i += 6 + n
    return flags, masters

def formids(path):
    out = []
    with open(path, "rb") as fh:
        data = fh.read()
    i = 0
    L = len(data)
    while i < L:
        t = data[i:i+4]
        size = struct.unpack_from("<I", data, i+4)[0]
        if t == b"GRUP":
            i += 24          # descend into group contents
        else:
            fid = struct.unpack_from("<I", data, i+12)[0]
            if t != b"TES4":
                out.append((t.decode("latin-1"), fid))
            i += 24 + size
    return out

info, missing = {}, []
for n in active:
    p = idx.get(n.lower())
    if not p:
        missing.append(n); continue
    flags, masters = header(p)
    info[n] = (p, bool(flags & 1), masters)
names = [n for n in active if n in info]

def masters_first(order):
    lower = [n.lower() for n in order]
    placed, out = [False]*len(order), []
    while len(out) < len(order):
        prog = False
        for i, n in enumerate(order):
            if placed[i]: continue
            blocked = any(any(lower[j] == m.lower() and not placed[j] for j in range(len(order)))
                          for m in info[n][2])
            if not blocked:
                placed[i] = True; out.append(n); prog = True
        if not prog:
            i = placed.index(False); placed[i] = True; out.append(order[i])
    return out

def engine_order():
    o = masters_first(names)
    # fnv-install forces FalloutNV.esm first
    o.remove("FalloutNV.esm"); return ["FalloutNV.esm"] + o

def game_order():
    esm = [n for n in names if info[n][1]]
    esp = [n for n in names if not info[n][1]]
    return masters_first(esm + esp)

eng, game = engine_order(), game_order()

# global FormID: owner = master named by top byte (or self)
recs = {}
for n in names:
    ms = info[n][2]
    for t, fid in formids(info[n][0]):
        hi = fid >> 24
        owner = ms[hi] if hi < len(ms) else n
        recs.setdefault(n, []).append((t, owner.lower(), fid & 0xFFFFFF))

def winners(order):
    w = {}
    for n in order:
        for t, owner, low in recs.get(n, []):
            w[(owner, low)] = (n, t)
    return w

we, wg = winners(eng), winners(game)
diff = [(k, wg[k], we[k]) for k in wg if we.get(k, (None,))[0] != wg[k][0]]
print(f"active plugins: {len(active)}, found: {len(names)}, not found: {missing}")
print(f"ESM-flagged files that the engine loads after an ESP: "
      f"{sum(1 for i,n in enumerate(eng) if info[n][1] and any(not info[m][1] for m in eng[:i]))}")
print(f"overridden records total: {len(wg)}; records whose WINNER differs: {len(diff)}")
pairs = collections.Counter((g[0], e[0]) for _, g, e in diff)
types = collections.Counter(g[1] for _, g, e in diff)
print("by record type:", types.most_common(12))
print("top (game winner -> NVForever winner) pairs:")
for (g, e), c in pairs.most_common(25):
    print(f"  {c:6d}  {g}  ->  {e}")
