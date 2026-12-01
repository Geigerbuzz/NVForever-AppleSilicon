#!/usr/bin/env python3
"""resolve-hunks.py — resolve a file's merge-conflict hunks one by one.

  python3 resolve-hunks.py FILE CHOICE [CHOICE ...]

One CHOICE per hunk, in order: o (ours/HEAD), t (theirs), ot (ours then theirs),
to (theirs then ours), k (keep the markers, for a hand edit). Fails if the count is wrong.
"""
import sys

path, choices = sys.argv[1], sys.argv[2:]
lines = open(path, encoding="utf-8").read().split("\n")
out, i, hunk = [], 0, 0
while i < len(lines):
    l = lines[i]
    if l.startswith("<<<<<<< "):
        ours, theirs, j = [], [], i + 1
        while not lines[j].startswith("======="):
            if lines[j].startswith("||||||| "):  # diff3 base: skip it
                j += 1
                while not lines[j].startswith("======="):
                    j += 1
                break
            ours.append(lines[j]); j += 1
        j += 1
        while not lines[j].startswith(">>>>>>> "):
            theirs.append(lines[j]); j += 1
        if hunk >= len(choices):
            sys.exit(f"{path}: more hunks than choices ({len(choices)})")
        c = choices[hunk]
        if c == "k":
            out.extend(lines[i:j + 1])
        else:
            out.extend({"o": ours, "t": theirs, "ot": ours + theirs, "to": theirs + ours}[c])
        hunk += 1
        i = j + 1
        continue
    out.append(l)
    i += 1
if hunk != len(choices):
    sys.exit(f"{path}: {hunk} hunks, {len(choices)} choices")
open(path, "w", encoding="utf-8").write("\n".join(out))
print(f"{path}: {hunk} hunk(s) resolved")
