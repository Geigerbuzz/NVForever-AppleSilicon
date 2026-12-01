# Apply a TTW-style MPI package's xdelta "patch" assets: for each asset
# [tag, 2, "", 3, srcLoc, dstLoc, path] read `path` from the BSA at Locations[srcLoc],
# apply the package's `path.xd3`, write `path` under the output folder.
import json, os, struct, subprocess, sys, tempfile, zlib, hashlib
pkg_dir, fo3_data, out_dir = sys.argv[1], sys.argv[2], sys.argv[3]
idx = json.load(open(os.path.join(pkg_dir, '_package', 'index.json')))
locs = idx['Locations'][0]

def bsa_index(path):
    f = open(path, 'rb')
    magic, ver, off, flags, nfold, nfile, lfold, lfile, ftype = struct.unpack('<4sIIIIIIIH', f.read(34)); f.read(2)
    assert magic == b'BSA\0' and ver in (103, 104), (path, ver)
    counts = []
    for _ in range(nfold):
        h, cnt, foff = struct.unpack('<QII', f.read(16)); counts.append(cnt)
    ents = []
    for cnt in counts:
        n = f.read(1)[0]; folder = f.read(n)[:-1].decode('latin1').lower()
        for _ in range(cnt):
            h, size, offset = struct.unpack('<QII', f.read(16)); ents.append([folder, size, offset])
    names = f.read(lfile).split(b'\0')
    table = {}
    for (folder, size, offset), n in zip(ents, names):
        table[folder + '\\' + n.decode('latin1').lower()] = (size, offset)
    return f, flags, table

archives = {}
def archive(i):
    if i not in archives:
        name = locs[i]['Value'].split('\\')[-1]
        archives[i] = bsa_index(os.path.join(fo3_data, name))
    return archives[i]

def read_file(i, path):
    f, flags, table = archive(i)
    key = path.lower()
    if key not in table: return None
    size, offset = table[key]
    comp = bool(flags & 0x4) ^ bool(size & 0x40000000)
    size &= 0x3fffffff
    f.seek(offset); blob = f.read(size)
    if flags & 0x100:  # embedded full name before the data
        n = blob[0]; blob = blob[1 + n:]
    if comp:
        orig = struct.unpack('<I', blob[:4])[0]
        raw = zlib.decompress(blob[4:])
        assert len(raw) == orig
        return raw
    return blob

ok = missing = failed = 0
fails = []
for tag, op, params, kind, src, dst, path in idx['Assets']:
    if op != 2:
        fails.append(('op', op, path)); failed += 1; continue
    data = read_file(src, path)
    if data is None:
        missing += 1; fails.append(('missing in ' + locs[src]['Name'], path)); continue
    patch = os.path.join(pkg_dir, *(path + '.xd3').split('\\'))
    out = os.path.join(out_dir, *path.split('\\'))
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with tempfile.NamedTemporaryFile(delete=False) as t:
        t.write(data); srcfile = t.name
    r = subprocess.run(['xdelta3', '-d', '-f', '-s', srcfile, patch, out], capture_output=True, text=True)
    os.unlink(srcfile)
    if r.returncode != 0:
        failed += 1; fails.append(('xdelta: ' + r.stderr.strip()[:120], path))
        if os.path.exists(out): os.unlink(out)
    else:
        ok += 1
print(f'patched {ok}, source missing {missing}, failed {failed} of {len(idx["Assets"])}')
for x in fails[:15]: print('  ', x)
