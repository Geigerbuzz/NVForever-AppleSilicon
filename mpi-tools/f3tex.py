# Textures the F3 meshes need that the game cannot find, copied out of the F3 archives.
import os, re, struct, sys, zlib, glob
DATA = sys.argv[1]; MODS = sys.argv[2]; F3 = sys.argv[3]; LOG = sys.argv[4]; OUT = sys.argv[5]; DRY = '--dry' in sys.argv
def index(path):
    f = open(path, 'rb')
    magic, ver, off, flags, nfold, nfile, lfold, lfile, ftype = struct.unpack('<4sIIIIIIIH', f.read(34)); f.read(2)
    if magic != b'BSA\0' or ver not in (103, 104): return f, 0, {}
    counts = []
    for _ in range(nfold):
        h, cnt, foff = struct.unpack('<QII', f.read(16)); counts.append(cnt)
    ents = []
    for cnt in counts:
        n = f.read(1)[0]; folder = f.read(n)[:-1].decode('latin1').lower()
        for _ in range(cnt):
            h, size, offset = struct.unpack('<QII', f.read(16)); ents.append((folder, size, offset))
    names = f.read(lfile).split(b'\0')
    return f, flags, {fo + '\\' + n.decode('latin1').lower(): (s, o) for (fo, s, o), n in zip(ents, names)}
def read(arch, key):
    f, flags, t = arch; size, off = t[key]
    comp = bool(flags & 4) ^ bool(size & 0x40000000); size &= 0x3fffffff
    f.seek(off); b = f.read(size)
    if flags & 0x100: b = b[1 + b[0]:]
    return zlib.decompress(b[4:]) if comp else b
# Archives the game mounts (from its log line), plus loose files.
line = [l for l in open(LOG, errors='ignore') if 'archives: ' in l][-1].split('archives: ', 1)[1].strip()
paths = [p.strip().replace('~', os.path.expanduser('~'), 1) for p in line.split(', ')]
have = set()
for p in paths:
    full = p if os.path.isabs(p) else os.path.join(DATA, p)
    if os.path.exists(full): have |= set(index(full)[2])
for root in [DATA] + glob.glob(os.path.join(MODS, '*')):
    for d, _, fs in os.walk(root):
        for x in fs:
            rel = os.path.relpath(os.path.join(d, x), root).replace('/', '\\').lower()
            have.add(rel)
# Textures referenced by the F3 meshes (loose MAC10F3Meshes) and Revised Mojave's archive meshes.
refs = set()
pat = re.compile(rb'(?i)textures\\[ -~]{1,200}?\.dds')
for d, _, fs in os.walk(os.path.join(MODS, 'MAC10F3Meshes')):
    for x in fs:
        if x.lower().endswith('.nif'): refs |= {m.decode('latin1').lower() for m in pat.findall(open(os.path.join(d, x), 'rb').read())}
rm = index(os.path.join(MODS, 'RevisedMojave', 'Revised Mojave.bsa'))
for k in rm[2]:
    if k.endswith('.nif'): refs |= {m.decode('latin1').lower() for m in pat.findall(read(rm, k))}
missing = sorted(r for r in refs if r not in have)
f3 = [index(os.path.join(F3, n)) for n in ['Fallout - Textures.bsa', 'Anchorage - Main.bsa', 'ThePitt - Main.bsa', 'BrokenSteel - Main.bsa', 'PointLookout - Main.bsa', 'Zeta - Main.bsa']]
found = 0; notf3 = []
for r in missing:
    src = next((a for a in f3 if r in a[2]), None)
    if src is None: notf3.append(r); continue
    found += 1
    if not DRY:
        dest = os.path.join(OUT, *r.split('\\')); os.makedirs(os.path.dirname(dest), exist_ok=True)
        open(dest, 'wb').write(read(src, r))
print(f'referenced {len(refs)}, missing {len(missing)}, in the F3 archives {found}, nowhere {len(notf3)}')
for r in notf3: print('  not in F3 either:', r)
