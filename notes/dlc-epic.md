# Fallout: New Vegas DLC from Epic on macOS — findings + runbook

**TL;DR** — the five story DLCs and the four pre-order packs are six separate Epic add-on
apps (all owned by this account). `legendary` currently has **no install record** for the
base game, so the one prerequisite is a download-free `legendary import`; then install each
add-on with `--platform Windows --install-tag ''`. That writes 32 files (2.45 GiB) into
`.../FalloutNewVegas/Fallout New Vegas English/Data/` — the same `Data` the base game uses —
and never a second base copy. Courier's Stash is where all four pre-order pack masters come
from.

Research date: 2026-11-16. Scope: read-only inspection of the local Epic/legendary/Heroic
caches plus manifest metadata. **No game data was downloaded and nothing under
`/Users/dora/Games` was written.** All legendary experiments that could write (login
refresh, manifest cache, `import`) were run against a throwaway copy of the config at
`/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/lgd-probe/conf`
(`LEGENDARY_CONFIG_PATH`), never against Heroic's real config. That copy was deleted after
the research because it contained a copy of the login token. The only network traffic was
Epic manifest fetches (tens of KiB each) and the legendary version check.

---

## 1. What the DLC actually is on Epic

They are **six separate Epic add-on apps** ("DLC" entries), each with its own `app_name`,
`catalogItemId`, build and manifest, attached to the base game through the metadata field
`mainGameItem.releaseInfo[0].appId = 5daeb974a22a435988892319b3a4f476`. They are **not**
install tags of the base app, and they are **not** separate base games.

All six live in the same Epic namespace as the base: `3428aaab2c674c98b3acb789dcfaa548`.

| DLC | Epic app name | Version | English files | Disk (EN only) | Download (EN only) |
|---|---|---|---|---|---|
| Dead Money | `b290229eb58045cbab9501640f3278f3` | 0.0.0.2 | 4 | 448.48 MiB | 307.40 MiB |
| Honest Hearts | `562d4a2c1b3147b089a7c453e3ddbcbe` | 0.0.0.4 | 4 | 405.41 MiB | 251.28 MiB |
| Old World Blues | `c8dae1ab0570475a8b38a9041e614840` | 0.0.0.3 | 4 | 728.82 MiB | 417.38 MiB |
| Lonesome Road | `4fa3d8d9b2cb4714a19a38d1a598be8f` | 0.0.0.2 | 4 | 783.63 MiB | 405.69 MiB |
| Gun Runners' Arsenal | `7dcfb9cd9d134728b2646466c34c7b3b` | 0.0.0.2 | 4 | 126.40 MiB | 78.38 MiB |
| Courier's Stash (4 pre-order packs) | `ee9a44b4530942499ef1c8c390731fce` | 0.0.0.3 | 12 | 19.43 MiB | 13.67 MiB |
| **Total** | | | **32** | **2.45 GiB** | **1.44 GiB** |

Sizes were computed from the real manifests with legendary's own `prepare_download()` using
`file_install_tag=['']` (English only). All six manifests contain five language copies
(20 files each; 60 for Courier's Stash) — the non-English ones carry the install tags
`french`, `german`, `italian`, `spanish`. The English files are untagged.

### Ownership

The account owns all six. Confirmed from three independent local sources:

1. `legendary list-games --platform Windows` lists them as owned add-ons under
   "Fallout: New Vegas" (output in §3 step 1).
2. Heroic's cached Epic library (`~/Library/Application Support/heroic/store_cache/legendary_library.json`)
   contains each app as a separate library item with `"is_dlc": true`.
3. Epic's own catalog metadata in `.../legendaryConfig/legendary/metadata/*.json` has each
   app with `categories: addons/applications` and a `mainGameItem` pointing at the base.

Epic granted a single `AUDIENCE` entitlement in the FNV namespace
(`catalogItemId 1ad391af75c944539be55bf6b7ce69da`, granted 2023-05-25T22:12:14Z), which is
what grants the whole set (base + six add-ons). That date matches the base game's grant
date. The "Ultimate Edition" label is the store bundle; the entitlement itself does not
carry that name.

### The base manifest really has no DLC

Parsing the cached base manifest
(`manifests/5daeb974a22a435988892319b3a4f476_Windows_0.0.0.15.manifest`): 1464 files, only
the language folders + launcher, **zero** `DeadMoney/HonestHearts/OldWorldBlues/LonesomeRoad/
GunRunnersArsenal/ClassicPack/MercenaryPack/TribalPack/CaravanPack` files. So no
`--install-tag` or base re-install can produce the DLC.

### Pre-order packs (Classic / Mercenary / Tribal / Caravan)

**Obtainable on Epic — inside Courier's Stash, not as four separate store entries.** The
Courier's Stash manifest contains exactly:

```
Fallout New Vegas English/Data/ClassicPack.esm        + ClassicPack - Main.bsa   + ClassicPack.nam
Fallout New Vegas English/Data/MercenaryPack.esm      + MercenaryPack - Main.bsa + MercenaryPack.nam
Fallout New Vegas English/Data/TribalPack.esm         + TribalPack - Main.bsa    + TribalPack.nam
Fallout New Vegas English/Data/CaravanPack.esm        + CaravanPack - Main.bsa   + CaravanPack.nam
```

There is no separate "Classic Pack" app in Epic's catalog or in the account's library. If an
account owned only the base game (not Ultimate Edition), Courier's Stash would be the one
thing missing; with this account it is already owned.

---

## 2. The one blocker that must be fixed first

`legendary list-installed` currently says **`Total: 0`**. The directory
`~/Library/Application Support/heroic/legendaryConfig/legendary/` has `installed.json.lock`
but **no `installed.json`** — the previous base-game download never left an install record
(or it was removed). heroic's own cache does not substitute for it.

Legendary's DLC install path begins with:

```python
if game.is_dlc:
    app_name = game.metadata['mainGameItem']['releaseInfo'][0]['appId']
    if not self.core.is_installed(app_name):
        logger.fatal(f'Base game "{app_name}" is not installed!')
        exit(1)
```

So **`legendary install <DLC>` will abort** until the base install is registered. The
supported, download-free fix is `legendary import` (step 2 below). It reads the folder,
counts existing files, downloads only the 1.4 MB base manifest, and writes `installed.json`.
It does not hash or re-download the 6.7 GB.

Two consequences worth knowing:

* `import` warns "Some files are missing" because four language copies (27.7 GiB of the
  34.40 GiB manifest) were deliberately excluded. That is expected; it still succeeds.
* The recorded `install_size` is the full multi-language 34.40 GiB. Purely cosmetic; the
  DLC free-space checks use the DLC's own size.

---

## 3. Runbook (copy-paste, in order)

### Setup

```bash
export HEROIC_LGD="$HOME/Library/Application Support/heroic/legendaryConfig"
export LGD="$HEROIC_LGD/legendary"
export VENV="/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/venv"
export LGLI="$VENV/bin/legendary"
export XDG_CONFIG_HOME="$HEROIC_LGD"          # legendary reads $XDG_CONFIG_HOME/legendary

export GAME_ROOT="/Users/dora/Games/Heroic/FalloutNewVegas"
export GAME_DIR="$GAME_ROOT/Fallout New Vegas English"   # holds FalloutNV.exe + Data
export DATA="$GAME_DIR/Data"

"$LGLI" --version        # expect: legendary version "0.21.1", codename "Lowlife"
```

Quit Heroic while doing this so it cannot touch the install database mid-run; it is not
required, but it removes a race. `XDG_CONFIG_HOME` above only affects this shell.

### Step 0 — backup the legendary state and record the baseline

```bash
umask 077
cp -Rp "$LGD" "$LGD.bak-$(date +%Y%m%d-%H%M%S)"    # ~7 MB, includes the login token
du -sh "$GAME_ROOT"                                 # expect ~6.7G now
stat -f '%m %N' "$DATA/FalloutNV.esm"
"$LGLI" list-installed                              # expect Total: 0
```

### Step 1 — list the FNV DLC this account owns

```bash
"$LGLI" list-games --platform Windows | grep -A6 "Fallout: New Vegas"
```

Expected (exact, from this account):

```
 * Fallout: New Vegas (App name: 5daeb974a22a435988892319b3a4f476 | Version: 0.0.0.15)
  + Fallout New Vegas: Courier's Stash (App name: ee9a44b4530942499ef1c8c390731fce | Version: 0.0.0.3)
  + Fallout New Vegas®: Dead Money (App name: b290229eb58045cbab9501640f3278f3 | Version: 0.0.0.2)
  + Fallout New Vegas®: Gun Runners’ Arsenal™ (App name: 7dcfb9cd9d134728b2646466c34c7b3b | Version: 0.0.0.2)
  + Fallout New Vegas®: Honest Hearts (App name: 562d4a2c1b3147b089a7c453e3ddbcbe | Version: 0.0.0.4)
  + Fallout New Vegas®: Lonesome Road™ (App name: 4fa3d8d9b2cb4714a19a38d1a598be8f | Version: 0.0.0.2)
  + Fallout New Vegas®: Old World Blues (App name: c8dae1ab0570475a8b38a9041e614840 | Version: 0.0.0.3)
```

This command may refresh `assets.json`/`metadata/` in `$LGD` (cache only). It installs
nothing.

### Step 2 — register the existing base install (no download)

```bash
"$LGLI" import 5daeb974a22a435988892319b3a4f476 "$GAME_ROOT" \
  --platform Windows --skip-dlcs
```

`$GAME_ROOT` is correct here: the manifest's launch exe is `Launcher.exe`, which sits at
that root. Expected:

```
[Core] INFO: Trying to re-use existing login session...
[Core] INFO: Downloading latest manifest for "5daeb974a22a435988892319b3a4f476"
[cli] WARNING: Some files are missing from the game installation, install may not match latest Epic Games Store version or might be corrupted.
[cli] INFO: NOTE: The Game installation will have to be verified before it can be updated with legendary.
[cli] INFO: Run "legendary repair 5daeb974a22a435988892319b3a4f476" to do so.
[cli] INFO: Game "Fallout: New Vegas" has been imported.
```

The "missing files" warning is the four intentionally excluded languages. Then:

```bash
"$LGLI" list-installed
```

Expected:

```
 * Fallout: New Vegas (App name: 5daeb974a22a435988892319b3a4f476 | Version: 0.0.0.15 | Platform: Windows | 34.40 GiB)
```

`--skip-dlcs` matters here: without it, import offers to import all DLCs, which would fail
harmlessly (0 files found) but is noise.

### Step 3 — install the DLC, English only, into the existing Data folder

Run them one at a time (they share `installed.json`; do not parallelise). `-y` is a global
flag, so it goes before `install`.

```bash
for APP in \
  b290229eb58045cbab9501640f3278f3 \
  562d4a2c1b3147b089a7c453e3ddbcbe \
  c8dae1ab0570475a8b38a9041e614840 \
  4fa3d8d9b2cb4714a19a38d1a598be8f \
  7dcfb9cd9d134728b2646466c34c7b3b \
  ee9a44b4530942499ef1c8c390731fce
do
  "$LGLI" -y install "$APP" --platform Windows --install-tag ''
done
```

`--install-tag ''` = "only files with no tag" = the English copy. This is exactly how the
base game was installed (the old log shows 1165 tagged files skipped, 299 untagged files
remaining, 291 written after resume). Without it each app downloads all five languages
(Dead Money alone becomes 2.21 GiB instead of 448 MiB).

`--base-path` is **not** used: for a DLC, legendary takes the install path from the base
game's `installed.json` entry. Verified with `prepare_download()`: all six resolve to
`/Users/dora/Games/Heroic/FalloutNewVegas`. `--platform Windows` is still required because
all six assets exist only for Windows.

Expected per app (Dead Money shown):

```
[cli] INFO: Preparing download for "Fallout New Vegas®: Dead Money" (b290229eb58045cbab9501640f3278f3)...
[Core] INFO: Install path: /Users/dora/Games/Heroic/FalloutNewVegas
[cli] INFO: Install size: 448.48 MiB
[cli] INFO: Download size: 307.40 MiB (Compression savings: ...)
...
[cli] INFO: Finished installation process in ...
```

Downloads are resumable: if interrupted, rerun the same command.

Optional belt-and-braces: add `--prefix "Fallout New Vegas English/"` to each install. It is
a case-insensitive path-prefix filter, and it makes the intent explicit even if Epic ever
retags the English files.

### Step 4 — verify

```bash
ls "$DATA"/*.esm | wc -l          # expect 10 (FalloutNV + 9 add-on masters)
ls -1 "$DATA"/*.esm
```

Expected (alphabetical, the order `ls` prints):

```
CaravanPack.esm
ClassicPack.esm
DeadMoney.esm
FalloutNV.esm
GunRunnersArsenal.esm
HonestHearts.esm
LonesomeRoad.esm
MercenaryPack.esm
OldWorldBlues.esm
TribalPack.esm
```

Exact file check with sizes (bytes are from the manifest; mismatch = wrong/truncated file):

```bash
check() { f="$DATA/$1"; want="$2";
  if [ ! -f "$f" ]; then printf 'MISSING  %s\n' "$1";
  else got=$(stat -f%z "$f"); [ "$got" = "$want" ] && printf 'OK       %-24s %s\n' "$1" "$got" \
       || printf 'SIZE??   %-24s got %s want %s\n' "$1" "$got" "$want"; fi; }

check DeadMoney.esm          6274851
check HonestHearts.esm      17308500
check OldWorldBlues.esm     16202800
check LonesomeRoad.esm      25676818
check GunRunnersArsenal.esm   252445
check ClassicPack.esm           6523
check MercenaryPack.esm         3064
check TribalPack.esm            2323
check CaravanPack.esm           3007
```

Confirm nothing base-game-sized was added twice and the total grew by ~2.5 GiB:

```bash
du -sh "$GAME_ROOT"                                   # expect ~9.2G (6.7G + 2.45G)
find "$GAME_ROOT" -name 'FalloutNV.esm'               # expect exactly ONE path
[ -e "$GAME_ROOT/FalloutNewVegas" ] && echo 'DUPLICATE? see rollback'
"$LGLI" list-installed                                 # expect 7 entries (base + 6 DLC)
```

The DLC manifests contain **only** these 4 or 12 files each; none contains `FalloutNV.esm`
or a base archive. Combined with the resolved install path above, a second base copy is not
downloaded.

### Step 5 — point NVForever at the right folder and confirm it sees the masters

The Epic install root `/Users/dora/Games/Heroic/FalloutNewVegas` is **not** itself a valid
NVForever install: it has no `Data` and no `FalloutNV.esm`. NVForever must be given the
English subfolder (the one holding `FalloutNV.exe` and `Data`):

```
/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English
```

Either persist it with `fnvtool setup` (no `fnvtool` binary exists in the worktree right
now — build it with `cargo build -p fnvtool --release`, then run the binary from
`target/release/`):

```bash
fnvtool setup --game "$GAME_DIR"
```

or write the INI by hand:

```ini
# ~/Library/Application Support/NVForever/NVForever.ini
[Game]
Path=/Users/dora/Games/Heroic/FalloutNewVegas/Fallout New Vegas English
```

or set it for one run with `NVFOREVER_DATA="$GAME_DIR"`.

`fnvtool setup` / `fnvtool paths` print JSON including `"addon_masters"` and
`"missing_game_files"`; after this install they should list all nine:

```json
"addon_masters": ["DeadMoney.esm","HonestHearts.esm","OldWorldBlues.esm","LonesomeRoad.esm",
                  "GunRunnersArsenal.esm","ClassicPack.esm","MercenaryPack.esm",
                  "TribalPack.esm","CaravanPack.esm"],
"missing_game_files": []
```

What NVForever does with them (`crates/fnv-install/src/lib.rs`,
`crates/fnv-install/src/plugins.rs`, `crates/fnv-vfs/src/lib.rs`):

* `ADDON_MASTERS` (9 names) is exactly the list above; `GameInstall::addon_masters()` returns
  whichever exist in `Data`, so all nine appear now and none is required.
* `plugins::sync` writes NVForever's **own** `plugins.txt` in its home
  (`~/Library/Application Support/NVForever/plugins.txt` on macOS), never the game's
  `%LOCALAPPDATA%\FalloutNV\plugins.txt`. Every plugin in `Data` gets a line; a newly seen
  master gets `*` (loaded) and is inserted after the last `.esm`, in `ADDON_MASTERS` order.
  So no manual edit is needed — the next engine start enables all nine. Existing off-lines
  stay off, lines are never removed.
* Archives: the DLC `.bsa`s are picked up beside the plugins, in plugin load order
  (`Vfs::open_for_plugins`), so `DeadMoney - Main.bsa` etc. mount above the base archives.

Verification without launching: after the first NVForever start, check that
`~/Library/Application Support/NVForever/plugins.txt` contains `*` lines for the nine
masters, and that `fnvtool paths` shows `separated: true`.

---

## 4. Gotchas

1. **Missing `installed.json` is the real trap.** `legendary install <DLC>` fails with
   `Base game "5daeb974..." is not installed!` until step 2. There is no flag that bypasses
   this safely.
2. **`--with-dlcs` cannot backfill DLC onto an existing install.** In legendary 0.21.1 the
   base install exits at `Download size is 0 ... Exiting...` *before* the DLC loop, so
   `legendary install <base> --with-dlcs` on an already-complete base does nothing. Use the
   per-DLC commands. If you ever re-install/repair the base for another reason, pass
   `--skip-dlcs` (otherwise, on a base that actually has work to do, it offers — and with
   `-y` auto-accepts — installing all DLCs; without `--install-tag ''` that pulls all five
   languages).
3. **`--skip-dlcs` on a DLC app is meaningless** (DLC has no DLC); on the base it just
   suppresses the prompt. It does not skip the base's own files.
4. **`--base-path` is ignored for DLC** when the base is registered; the path comes from
   `installed.json`. Don't try to override it. If the base were *not* registered, legendary
   refuses rather than writing to a new folder — that is why a duplicate cannot appear
   silently.
5. **`--platform Windows` should always be explicit** (all six apps have Windows assets
   only; the CLI default is "installed or Windows", and a Mac selection would fail).
6. **Always pass `--install-tag ''`.** The manifests are five full language copies with
   language tags. Without it the six installs are ~12.3 GiB instead of 2.45 GiB.
7. **Install root vs game root.** Files land under
   `.../FalloutNewVegas/Fallout New Vegas English/Data/`, while `installed.json` records
   `.../FalloutNewVegas`. NVForever needs the `Fallout New Vegas English` folder.
8. **`import` reports 34.40 GiB** because it uses the full manifest; disk usage is still
   6.7 GiB. Cosmetic, but Heroic may display 34.4 GiB.
9. **`.nam` files** (display names for the original launcher) come along; NVForever ignores
   them. Some are uppercase (`DEADMONEY.NAM`). The default macOS filesystem is
   case-insensitive; on a case-sensitive volume the case does not matter to NVForever.
10. **Heroic UI**: it advertises these six as separate library items. If you click Install
    there, Heroic will create a separate app folder (its own legendary invocation has a
    different install path), not merge into `Data`. Do DLC through the CLI commands above.
    Heroic's auto-updates are already disabled in its config (`enableUpdates: false`,
    `autoUpdateGames: false`), so it should not clobber anything.
11. **Locale warning** `Getting locale failed: ... falling back to en-US` is harmless; it
    appears on every legendary invocation here.
12. **Resume**: interrupted downloads resume by rerunning the same command. A resume file
    lives in `$LGD/tmp/<app_name>.resume`.

---

## 5. Rollback

Legendary's DLC uninstall is safe by construction: `delete_root_directory=not igame.is_dlc`,
and with `install_tags=['']` it deletes only the untagged (English) files it installed. It
never removes `Data` or base files.

Remove one DLC (files + database entry), e.g. Dead Money:

```bash
"$LGLI" -y uninstall b290229eb58045cbab9501640f3278f3
```

Remove all six DLCs:

```bash
for APP in 4fa3d8d9b2cb4714a19a38d1a598be8f 562d4a2c1b3147b089a7c453e3ddbcbe \
           c8dae1ab0570475a8b38a9041e614840 b290229eb58045cbab9501640f3278f3 \
           7dcfb9cd9d134728b2646466c34c7b3b ee9a44b4530942499ef1c8c390731fce; do
  "$LGLI" -y uninstall "$APP"
done
```

Return to the exact pre-run state (no installed entries, all files kept) — this also drops
the six DLC entries:

```bash
"$LGLI" -y uninstall 5daeb974a22a435988892319b3a4f476 --keep-files
```

If a **duplicate base copy** ever appears (only possible if the install record pointed at a
wrong path), it would be at `"$GAME_ROOT/FalloutNewVegas"` — note the doubled folder name.
Verify before deleting anything:

```bash
STRAY="$GAME_ROOT/FalloutNewVegas"
ls "$STRAY/Fallout New Vegas English/Data/FalloutNV.esm"   # must exist for it to be a copy
ls "$DATA/FalloutNV.esm"                                   # the real one must still exist
```

Then stop legendary (`Ctrl-C`), delete the stray tree (`rm -rf "$STRAY"`), and re-import the
correct root:

```bash
"$LGLI" -y uninstall 5daeb974a22a435988892319b3a4f476 --keep-files
"$LGLI" import 5daeb974a22a435988892319b3a4f476 "$GAME_ROOT" --platform Windows --skip-dlcs
```

If instead a base re-install added the four other language folders (~27.7 GiB), remove them
without re-downloading by re-running the base install with the English tag; the
install-tag change makes legendary delete the now-untagged files:

```bash
"$LGLI" -y install 5daeb974a22a435988892319b3a4f476 --platform Windows --install-tag '' --skip-dlcs
```

(It should print `Download size is 0` and then `Deleting now untagged files.`)

---

## 6. If this fails

| Symptom | Meaning / fix |
|---|---|
| `Base game "5daeb974..." is not installed!` | Step 2 was skipped or used the wrong `XDG_CONFIG_HOME`. Run `"$LGLI" list-installed`; if empty, repeat the import. Check `installed.json` exists in `$LGD`. |
| `Game "..." is already installed!` on import | Already registered; skip to step 3. `list-installed` should show it at the right path. |
| `Could not fetch metadata ... check spelling/account ownership` | Session expired or wrong config. Re-login through Heroic, or `"$LGLI" auth`; confirm `XDG_CONFIG_HOME` points at `heroic/legendaryConfig` (not at `.../legendary`). |
| `401 Unauthorized` from `launcher-public-service...` | Same as above — no auth header because login failed. Do not retry in a loop. |
| Install starts downloading tens of GiB | `--install-tag ''` was not passed (or was passed after `--`). Stop with `Ctrl-C`; the resume file makes a corrected rerun cheap. |
| Install writes into `.../FalloutNewVegas/FalloutNewVegas/...` | Something changed the base install path in `installed.json`. Stop, follow the duplicate-rollback in §5, re-import the correct root. |
| `Not enough free space` | Need ~3 GiB free for all six. Free space; do not use `--ignore-free-space` on a nearly full disk. |
| Files exist but NVForever says `not a Fallout: New Vegas install` | It was pointed at `.../FalloutNewVegas` instead of `.../Fallout New Vegas English`. Fix `[Game] Path` or `NVFOREVER_DATA`. |
| `fnvtool setup` reports `missing_game_files` | Base install is incomplete (should be empty now); check the eight `REQUIRED_DATA_FILES` in `Data`. |
| DLC masters present but not loaded in NVForever | Check `~/Library/Application Support/NVForever/plugins.txt` after one start; new masters are auto-added with `*`. If the list was hand-edited to remove them, delete their lines and restart to re-add. |
| `legendary uninstall <dlc>` says manifest missing | The DLC manifest in `$LGD/manifests` was deleted. Delete that DLC's 4 (or 12) files by hand — its `.esm`, `*.bsa`, `.nam` under `Data` — then `uninstall --keep-files` to drop the entry. |

---

## 7. Not verified (marked)

* No install was executed (constraint). Download/disk figures come from Epic's manifests via
  legendary's `prepare_download()`, not from an actual transfer.
* Heroic's UI behaviour after CLI-installed DLC (whether it shows base as installed, whether
  it offers a separate DLC install) was not exercised.
* Whether a future Epic manifest repack changes the `Fallout New Vegas English/` prefix is
  unknown; step 4's path check catches it.
* `fnvtool` is not built in the worktree; step 5's `fnvtool` command needs
  `cargo build -p fnvtool --release` first. The INI route is exact.
