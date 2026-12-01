# Rebuilding this exact modlist — what is recorded, and what is gone

The owner's rule is "delete each archive after install", so most archives are no longer on disk.
That is fine for playing and recoverable for rebuilding, **as long as these four records survive**:

## 1. What is installed, and from which Nexus file

| record | covers |
|---|---|
| `queue-small.tsv` | the 97 wishlist mods under 5 MiB, with `mod_id`, `file_id`, file name, byte size and SHA-256 |
| `queue-large.tsv` | the 59 larger ones, same columns |
| `large-urls.tsv` | the signed CDN URL captured for each fetched large mod (the `md5`/`expires` are per-session, so these expire; the `mod_id`/`file_id` do not) |
| `IMPORT.md` | ten batches: which folder name each archive was installed as, and which mods the gate removed and why |
| `mods-provenance.tsv` | archive → SHA-256 → installed folder, where an archive still exists (its coverage is now partial by design) |
| `plugins.txt` + `mods/mods.txt` | the load order and the overlay precedence, as the game reads them |

Re-fetching is mechanical: for each row of the two queue files, open
`https://www.nexusmods.com/newvegas/mods/<mod_id>?tab=files&file_id=<file_id>`, click the widget's
"Slow download", read the signed URL from the tab's network log and `curl` it — then compare the
SHA-256 with the queue. `fetch-large.sh` does the fetch/verify half; the URL capture is the manual
half (one line per mod into `large-urls.tsv`).

## 2. What cannot be reconstructed from the files alone

- **Two plugins were edited in place** (with backups):
  - `SunnierSmiles.esp`: four `INFO` records deleted (vanilla text + an unplayable `IsPS3 == 1`
    guard). Backup `backups/SunnierSmiles.esp.orig`; the edit is `ss-remove-info.py` and it is
    reproducible — **verified at 16:05**: running it on a copy of the backup produced
    `sha256 36f85fa5c3ce82f0…`, byte-identical to the installed plugin.
- **FOMOD trees were reorganised** (no data changed, files copied up to the mod root and the
  duplicated originals deleted): Lively Joe, FPS Weapon Lowering, Bullet Tracers, Iron Sights
  Aligned, JSRS, Helmet Overlay, Clean Vanilla HUD. `IMPORT.md` §"Layout sweep" lists each.
  A fresh install of those archives would land back in its FOMOD layout and would need the same
  promotion.
- **One plugin was deliberately switched off**: `Bullet Tracers NV.esp` (its 20 `PROJ` records are a
  strict subset of `Bullet Tracers NV Shotgun.esp`'s 21).
- **The five missing prerequisites** (`DECISIONS.md` D9) are not in either queue: YUP,
  BraveNewWorld, CookCookTwo, SomeguySeries, Th3OverseerCore. Their absence is what keeps six
  installed/downloaded mods off.

## 3. Order of operations for a rebuild

1. Game data in place; `./nvf-env.sh` finds it.
2. Fetch the two queues (small first: they contain the frameworks and the small content mods).
3. Install in the order `IMPORT.md` records, running `./import-batch.sh "<label>" "<archive>|<Folder>" …`
   for each batch — it installs, gates, and removes anything whose plugin cannot mount.
4. Apply the precedence file `mods/mods.txt` (it is checked in beside the tools; the reasons are
   written next to each entry).
5. Add the in-place edit (`ss-remove-info.py`) and the plugin switches (`plugins.txt`).
6. `./gate.sh`, `./verify-loader.sh`, `./soak.sh 10`, `./conflicts.sh && python3 conflict-diff.py`.

## 4. What is still not reproducible

- **The 10 unfetched large mods** (15.6 GB): their `queue-large.tsv` rows are intact but the files
  were never downloaded — a disk decision (D10), not a lost record.
- **The mini's build trees** are not part of this; builds are reproducible from the branch.

## 5. Sanity numbers a rebuild should hit

| | value |
|---|---|
| mod folders | 187 |
| plugin lines in `plugins.txt` | 105 (96 on, 9 comment/off) |
| load order | 96 (10 base masters + 86 from mods) |
| overlay size | ~13 GB |
| script units from source | 546 / 546, 0 kept |
| gate | PASS, 0 plugins left out |
| soak (10 min) | ~35.5k frames, 25 cells, 0 dropped, 0 swap-outs |
