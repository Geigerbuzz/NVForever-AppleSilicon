import struct, sys, os, subprocess
# Extracts files from a BSA v105 (LZ4 frames): bsa105x.py <archive> <outdir> [name-substring]
sys.path.insert(0, os.path.dirname(__file__))
def entries(path):
    f = open(path, 'rb')
    magic, ver, off, flags, nfold, nfile, lfold, lfile, ftype = struct.unpack('<4sIIIIIIIH', f.read(34)); f.read(2)
    counts = []
    for _ in range(nfold):
        h, cnt, pad, foff = struct.unpack('<QIIQ', f.read(24)); counts.append(cnt)
    out = []
    for cnt in counts:
        n = f.read(1)[0]; folder = f.read(n)[:-1].decode('latin1')
        for _ in range(cnt):
            h, size, offset = struct.unpack('<QII', f.read(16)); out.append([folder, size, offset])
    names = f.read(lfile).split(b'\0')
    for e, n in zip(out, names): e.append(n.decode('latin1'))
    return flags, out
arch, outdir = sys.argv[1], sys.argv[2]
want = sys.argv[3] if len(sys.argv) > 3 else ''
flags, es = entries(arch)
default_comp = bool(flags & 0x4)
data = open(arch, 'rb')
n = 0
for folder, size, offset, name in es:
    full = folder + '\\' + name
    if want and want not in full: continue
    comp = default_comp ^ bool(size & 0x40000000)
    size &= 0x3fffffff
    data.seek(offset); blob = data.read(size)
    dest = os.path.join(outdir, *full.split('\\'))
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    if comp:
        orig = struct.unpack('<I', blob[:4])[0]
        raw = subprocess.run(['lz4', '-d', '-c'], input=blob[4:], capture_output=True, check=True).stdout
        assert len(raw) == orig, (full, len(raw), orig)
    else:
        raw = blob
    open(dest, 'wb').write(raw); n += 1
print(n, 'files extracted to', outdir)
