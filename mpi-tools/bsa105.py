import struct, sys
# Lists a BSA (v103/104/105) archive: folder names, file names, sizes, compressed flags.
def read(path):
    f = open(path, 'rb')
    magic, ver, off, flags, nfold, nfile, lfold, lfile, ftype = struct.unpack('<4sIIIIIIIH', f.read(34))
    f.read(2)
    assert magic == b'BSA\0', magic
    comp_default = bool(flags & 0x4); embed = bool(flags & 0x100)
    folders = []
    for _ in range(nfold):
        if ver == 105:
            h, cnt, pad, foff = struct.unpack('<QIIQ', f.read(24))
        else:
            h, cnt, foff = struct.unpack('<QII', f.read(16))
        folders.append(cnt)
    entries = []
    for cnt in folders:
        n = f.read(1)[0]; name = f.read(n)[:-1].decode('latin1')
        for _ in range(cnt):
            h, size, offset = struct.unpack('<QII', f.read(16))
            entries.append([name, size, offset])
    names = f.read(lfile).split(b'\0')
    for e, n in zip(entries, names):
        e.append(n.decode('latin1'))
    return ver, flags, comp_default, embed, entries
ver, flags, comp, embed, entries = read(sys.argv[1])
print('version', ver, 'flags', hex(flags), 'compressed by default', comp, 'embedded names', embed, 'files', len(entries))
for folder, size, off, name in entries[: int(sys.argv[2]) if len(sys.argv) > 2 else 40]:
    print(f'{size & 0x3fffffff:>10}  {"C" if (size & 0x40000000) != 0 else " "}  {folder}\\{name}')
