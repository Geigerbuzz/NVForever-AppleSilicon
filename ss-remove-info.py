#!/usr/bin/env python3
"""Remove the four SunnierSmiles INFO records that can never play on PC.

Each of 0x001164D1, 0x0015CB5A, 0x0015EBF0, 0x0015EBEF is vanilla's dialogue text re-saved with an
added `IsPS3 == 1` condition (and a PNAM that means "no previous INFO"). Both conditions must hold,
so on a PC the line is unreachable; the record carries nothing else the mod adds. Deleting the
override lets vanilla (or FPGE, which guards these lines properly) win.

The script parses the plugin's record/group tree, PROVES it can re-emit the input byte-for-byte,
then removes exactly those four records and fixes every enclosing group size. It refuses to write
if the round-trip proof fails or if any target is not an INFO record.
"""
import struct, sys, os, shutil, hashlib

TARGETS = {'001164D1', '0015CB5A', '0015EBF0', '0015EBEF'}
PLUGIN = os.path.expanduser('~/Library/Application Support/NVForever/mods/SunnierSmiles/SunnierSmiles.esp')
BACKUP = os.path.expanduser('~/Games/NVForever-native/backups/SunnierSmiles.esp.orig')


def parse(buf, off, end, depth=0):
    """Return a list of nodes: ('rec', sig, formid, raw) or ('grp', label, gtype, children, raw_header)."""
    nodes = []
    while off < end:
        sig = buf[off:off + 4].decode('latin-1')
        if off + 24 > end:
            raise ValueError(f'truncated header at {off}')
        size = struct.unpack_from('<I', buf, off + 4)[0]
        if sig == 'GRUP':
            label = struct.unpack_from('<I', buf, off + 8)[0]
            gtype = struct.unpack_from('<i', buf, off + 12)[0]
            if size < 24 or off + size > end:
                raise ValueError(f'bad group size {size} at {off} (end {end})')
            children = parse(buf, off + 24, off + size, depth + 1)
            nodes.append(('grp', label, gtype, children, buf[off:off + 24]))
            off += size
        else:
            if size < 0 or off + 24 + size > end:
                raise ValueError(f'bad record size {size} at {off} for {sig}')
            formid = struct.unpack_from('<I', buf, off + 12)[0]
            nodes.append(('rec', sig, formid, buf[off:off + 24 + size]))
            off += 24 + size
    if off != end:
        raise ValueError(f'walk ended at {off}, expected {end}')
    return nodes


def emit(nodes):
    out = bytearray()
    for n in nodes:
        if n[0] == 'rec':
            out += n[3]
        else:
            _, label, gtype, children, hdr = n
            body = emit(children)
            out += hdr[:4] + struct.pack('<I', 24 + len(body)) + hdr[8:]
            out += body
    return bytes(out)


def strip(nodes, removed):
    kept = []
    for n in nodes:
        if n[0] == 'rec':
            fid = f'{n[2] & 0x00FFFFFF:08X}'
            if fid in TARGETS and n[1] == 'INFO':
                removed.append((fid, n[1]))
                continue
            kept.append(n)
        else:
            kept.append((n[0], n[1], n[2], strip(n[3], removed), n[4]))
    return kept


def count(nodes, sig):
    n = 0
    for x in nodes:
        if x[0] == 'rec':
            n += 1 if x[1] == sig else 0
        else:
            n += count(x[3], sig)
    return n


buf = open(PLUGIN, 'rb').read()
print(f'plugin {os.path.getsize(PLUGIN)} bytes, sha256 {hashlib.sha256(buf).hexdigest()[:16]}')

# TES4 header record is the first record; parse the rest as the top-level tree.
size0 = struct.unpack_from('<I', buf, 4)[0]
tes4 = buf[:24 + size0]
tree = parse(buf, 24 + size0, len(buf))

# Proof 1: the tree re-emits the input exactly.
rebuilt = tes4 + emit(tree)
if rebuilt != buf:
    sys.exit('REFUSED: the parser does not reproduce the input byte-for-byte')
print(f'round-trip proof: {len(buf)} bytes reproduced exactly')

before = (count(tree, 'INFO'), count(tree, 'DIAL'))
removed = []
new_tree = strip(tree, removed)
after = (count(new_tree, 'INFO'), count(new_tree, 'DIAL'))
print(f'INFO {before[0]} -> {after[0]}, DIAL {before[1]} -> {after[1]}')
if sorted(r[0] for r in removed) != sorted(TARGETS):
    sys.exit(f'REFUSED: removed {sorted(r[0] for r in removed)}, wanted {sorted(TARGETS)}')

out = tes4 + emit(new_tree)

# Keep HEDR.num_records consistent with the tree (records + groups - 1), which the engine's own
# inventory diagnostic checks and third-party tools expect. HEDR data is version f32, num_records
# i32, next object id u32; the subrecord header is sig(4) + size(u16).
hedr = out.find(b'HEDR')
if hedr < 0:
    sys.exit('REFUSED: no HEDR subrecord')
nr_off = hedr + 4 + 2 + 4
nr = struct.unpack_from('<i', out, nr_off)[0]
groups = sum(1 for _ in TARGETS)  # placeholder, replaced below
def count_groups(nodes):
    n = 0
    for x in nodes:
        if x[0] == 'grp':
            n += 1 + count_groups(x[3])
    return n
groups = count_groups(new_tree)
want = count(new_tree, 'INFO') + count(new_tree, 'DIAL') + count(new_tree, 'QUST') + 1 + groups - 1
out = bytearray(out)
struct.pack_into('<i', out, nr_off, want)
out = bytes(out)
print(f'HEDR.num_records {nr} -> {want}')
os.makedirs(os.path.dirname(BACKUP), exist_ok=True)
if not os.path.exists(BACKUP):
    shutil.copy2(PLUGIN, BACKUP)
    print(f'backup: {BACKUP}')
open(PLUGIN, 'wb').write(out)
print(f'wrote {len(out)} bytes (-{len(buf) - len(out)}), sha256 {hashlib.sha256(out).hexdigest()[:16]}')

# Proof 2: re-parse the written file, and re-emit it again.
buf2 = open(PLUGIN, 'rb').read()
size0 = struct.unpack_from('<I', buf2, 4)[0]
tree2 = parse(buf2, 24 + size0, len(buf2))
if buf2[:24 + size0] + emit(tree2) != buf2:
    sys.exit('FAILED: the written file does not re-emit identically')
print(f'written file re-parses and re-emits exactly; INFO now {count(tree2, "INFO")}')
