#!/usr/bin/env python3
"""plugin-overlap.py — which records two (or more) plugins both touch, and what each does there.

  python3 plugin-overlap.py A.esp B.esp [C.esp …]

Reads the plugins from NVForever's overlay (~/Library/Application Support/NVForever/mods/*/)
or the game's Data folder. Each record is keyed by the file that DEFINES it (its master, from
the form id's top byte), so an override of FalloutNV.esm's 0x0012ABCD in two plugins is one
key. Prints, per plugin: records new / overridden / deleted, by type; then every record two
plugins both override (only the later one in the load order wins it in NVForever and in the
original), with the cell or worldspace block each sits in.
"""
import os, struct, sys, zlib, collections

HOME = os.path.expanduser("~/Library/Application Support/NVForever")
DATA = os.path.expanduser("~/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data")

def find(name):
    for root in [os.path.join(HOME, "mods", m) for m in sorted(os.listdir(os.path.join(HOME, "mods")))] + [DATA]:
        p = os.path.join(root, name)
        if os.path.isfile(p):
            return p
    sys.exit(f"not found: {name}")

def subrecords(data):
    i = 0
    while i + 6 <= len(data):
        t, n = data[i:i + 4], struct.unpack_from("<H", data, i + 4)[0]
        yield t, data[i + 6:i + 6 + n]
        i += 6 + n

def read(path):
    """-> (masters, {(type, raw formid): (flags, edid, cell_context)})"""
    buf = open(path, "rb").read()
    size = struct.unpack_from("<I", buf, 4)[0]
    masters = [s[:-1].decode("latin-1") for t, s in subrecords(buf[24:24 + size]) if t == b"MAST"]
    recs = {}

    def walk(off, end, ctx):
        while off < end:
            typ = buf[off:off + 4]
            size = struct.unpack_from("<I", buf, off + 4)[0]
            if typ == b"GRUP":
                label, gtype = buf[off + 8:off + 12], struct.unpack_from("<i", buf, off + 12)[0]
                c = ctx
                if gtype in (1, 6, 8, 9, 10):   # world/cell children: label is the parent's form id
                    c = f"{ {1:'world',6:'cell',8:'persist',9:'temp',10:'vwd'}[gtype]} {struct.unpack('<I', label)[0]:08X}"
                walk(off + 24, off + size, c if gtype in (1, 6) else ctx)
                off += size
                continue
            flags, fid = struct.unpack_from("<II", buf, off + 8)
            body = buf[off + 24:off + 24 + size]
            edid = ""
            if not flags & 0x20:   # not deleted
                if flags & 0x40000:
                    try:
                        body = zlib.decompress(body[4:])
                    except zlib.error:
                        body = b""
                for t, s in subrecords(body):
                    if t == b"EDID":
                        edid = s[:-1].decode("latin-1", "replace")
                        break
            recs[(typ.decode(), fid)] = (flags, edid, ctx)
            off += 24 + size

    walk(24 + size, len(buf), "")
    return masters, recs

def owner(fid, masters, me):
    i = fid >> 24
    return (masters[i] if i < len(masters) else me), fid & 0xFFFFFF

names = sys.argv[1:]
data = {}
for n in names:
    masters, recs = read(find(n))
    keyed = {}
    for (typ, fid), (flags, edid, ctx) in recs.items():
        own, local = owner(fid, masters, n)
        keyed[(own.lower(), local, typ)] = (flags, edid, ctx, own)
    data[n] = (masters, keyed)
    new = collections.Counter(t for (o, _, t), v in keyed.items() if o == n.lower())
    over = collections.Counter(t for (o, _, t), v in keyed.items() if o != n.lower())
    dele = sum(1 for (o, _, t), v in keyed.items() if v[0] & 0x20)
    print(f"## {n}\n  masters: {', '.join(masters)}")
    print(f"  new: {sum(new.values())} {dict(new.most_common(8))}")
    print(f"  overrides: {sum(over.values())} {dict(over.most_common(8))}  deleted-flag: {dele}")

for a in range(len(names)):
    for b in range(a + 1, len(names)):
        A, B = data[names[a]][1], data[names[b]][1]
        both = sorted(k for k in A.keys() & B.keys() if k[2] not in ("CELL", "WRLD"))
        cells = sorted(k for k in A.keys() & B.keys() if k[2] in ("CELL", "WRLD"))
        print(f"\n## {names[a]} x {names[b]}: {len(both)} shared records (+{len(cells)} shared CELL/WRLD headers)")
        for k in both[:80]:
            fa, ea, ca, own = A[k]
            fb, eb, cb, _ = B[k]
            da = "DELETED" if fa & 0x20 else ("disabled" if fa & 0x800 else "edit")
            db = "DELETED" if fb & 0x20 else ("disabled" if fb & 0x800 else "edit")
            print(f"  {k[2]} {own}:{k[1]:06X} {ea or eb:<28} {ca or cb:<22} {names[a][:12]}={da:<8} {names[b][:12]}={db}")
        for k in cells[:20]:
            print(f"  {k[2]} {A[k][3]}:{k[1]:06X} {A[k][1] or B[k][1]}")
