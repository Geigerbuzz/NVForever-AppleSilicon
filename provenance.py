#!/usr/bin/env python3
"""Map each installed mod folder to the archive it came from, with its checksum."""
import hashlib, os, re, subprocess, zipfile, json
DL='downloads-small'; MODS=os.path.expanduser('~/Library/Application Support/NVForever/mods')
def esps_in(p):
    low=p.lower()
    if low.endswith('.zip'):
        try: names=zipfile.ZipFile(p).namelist()
        except Exception: return []
    elif low.endswith(('.7z','.rar')):
        out=subprocess.run(['7z','l','-slt',p],capture_output=True,text=True).stdout
        names=[l[7:] for l in out.splitlines() if l.startswith('Path = ')]
    else: return []
    return sorted({x.split('/')[-1].split('\\')[-1].lower() for x in names if x.lower().endswith(('.esp','.esm','.esl'))})
# installed folder -> plugins
fol={}
for d in os.listdir(MODS):
    p=os.path.join(MODS,d)
    if not os.path.isdir(p): continue
    mp=os.path.join(p,'.modctl-plugins')
    plugs=[]
    if os.path.exists(mp): plugs=[l.strip().lower() for l in open(mp) if l.strip()]
    fol[d]=plugs
# index installed files by basename, for the archives that carry no plugin
index={}
for d in fol:
    base=os.path.join(MODS,d)
    for root,_,fs in os.walk(base):
        for f in fs:
            index.setdefault(f.lower(), set()).add(d)

rows=[]
for a in sorted(os.listdir(DL)):
    if a=='MANIFEST.tsv': continue
    p=os.path.join(DL,a)
    e=esps_in(p)
    match=None
    if e:
        for d,plugs in fol.items():
            if plugs and set(plugs)==set(e): match=d; break
        if not match:
            for d,plugs in fol.items():
                if plugs and set(plugs)&set(e): match=d; break
    sha=hashlib.sha256(open(p,'rb').read()).hexdigest()
    if not match:
        # asset-only: the folder that holds most of this archive's file names
        low=p.lower()
        try:
            if low.endswith('.zip'):
                names=zipfile.ZipFile(p).namelist()
            else:
                out=subprocess.run(['7z','l','-slt',p],capture_output=True,text=True).stdout
                names=[l[7:] for l in out.splitlines() if l.startswith('Path = ')]
        except Exception:
            names=[]
        files=[x.split('/')[-1].split('\\')[-1].lower() for x in names if x.lower().endswith(('.dds','.nif','.kf','.ogg','.wav','.xml','.ini','.json'))]
        score={}
        for f in files[:200]:
            for d in index.get(f, ()):
                score[d]=score.get(d,0)+1
        if score:
            match=max(score, key=score.get)
    rows.append((a,sha,os.path.getsize(p),','.join(e),match or ''))
with open('mods-provenance.tsv','w') as fh:
    fh.write("archive\tsha256\tbytes\tplugins\tinstalled_folder\n")
    for r in rows: fh.write('\t'.join(map(str,r))+'\n')
print(f"{len(rows)} archives, {sum(1 for r in rows if r[4])} matched to an installed folder")
for r in rows:
    if not r[4]: print(f"  unmatched: {r[0][:70]} (plugins: {r[3][:40]})")
