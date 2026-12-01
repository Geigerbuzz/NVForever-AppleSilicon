> **SUPERSEDED (2026-11-17 14:00).** This document predates the stated precedence file and the
> large import. The authoritative state is `HANDOFF.md` (plus `NIGHT-REPORT.md` for the summary,
> `IMPORT.md` for the batches, `MOD-AUDIT.md` for what the engine consumes and `DECISIONS.md` for
> the judgement calls). Kept for its history only; do not act on its instructions.

# Mods for NVForever — what is installed, what is confirmed, and how to check it

**Short version:** install with `./modctl.sh install <archive> <Name>`. Nothing is written into
the game folder — NVForever reads `~/Library/Application Support/NVForever/mods/` as an overlay
above `Data`. **Each folder in there is one mod**, and each is its own overlay root: a mod's
`textures/` is the game's `textures/`. When two mods ship the same path, **the folder whose name
sorts later wins** (that is the current precedence rule; there is no order file yet).

## The order mods apply in, and why it matters

Precedence is alphabetical, so a base overhaul can silently hide a specific mod, or an old pack can
hide a newer one. Two renames fixed that in this list:

| Renamed | Why |
|---|---|
| `NMC` → **`00 NMC`** | NMC is the base texture overhaul; it must lose to specific packs, not win by luck. |
| `ConsistentPipBoyIcons` → **`A ConsistentPipBoyIcons v4`** | The v4 pack (1098 files) was shadowing all five v5 packs (783 shared paths). Now the v5 packs win overlaps and v4 supplies its 315 unique files. |

`./overlap-report.py` prints, per mod, how many files it **supplies** to the engine and who takes
the rest. A mod with `supplies 0` contributes nothing to the picture.

## How each mod was confirmed

Two independent instruments, because "installed" is not "seen":

1. **Pixels** — `./verify-mods.sh <scene filter>`: the same scene with the mod present twice (for a
   noise floor) and absent, `--no-overlay`, game time frozen (`--time-scale 0`), so a repeat frame
   is bit-identical. A mod is CONFIRMED only when the effect clears 4x the measured noise.
2. **Texture reads** — `./texture-coverage.sh` with `NVF_TRACE_TEXTURES=1` records every `.dds` the
   engine reads and whether it came from the overlay; `./modtexture-report.py <logs>` counts, per
   mod, how many of its files were exercised. This confirms a 4K pack whose difference is too small
   to see at a wide camera angle.

### Confirmed in pixels

| Mod | Effect (mean / % of pixels) | Noise floor |
|---|---|---|
| **NMC** (Goodsprings, landscape) | 15.8 / 59.5 % | 0.12 / 0.30 |
| **NMC** (Novac, architecture) | 15.5 / 51.2 % | 0.08 / 0.25 |
| **Landscape Texture Improvements** | 1.78 / 2.73 % | 0.09 / 0.28 |
| **Strip Lighting Overhaul** (night) | 3.30 / 4.39 % | 0.00 / 0.00 |
| **Strip Palm Trees** (gated) | 1.10 / 0.14 | 0.00 |
| **Clean Tops Interior** (Tops casino) | 1.81 / 4.86 % | 0.00 |
| **Fabulous New Vegas** (Welcome sign) | 0.94 / 3.56 % | 0.01 / 0.05 |
| **Vanilla UI Plus** (Pip-Boy) | 1.01 / 1.74 % | 0.10 |
| **Papa Khan Armor Restored** | 0.10 / 0.26 % | 0.00 |

### Confirmed by supply: the scene exists only with the mod

- **Restored Nipton Station** — `NiptonTrainStationInterior` is a cell the mod supplies; without it
  there is no cell to photograph (the off-run fails, which is the confirmation).
- **Into The Valley** — same for `HiddenValleySim` (883 refs, 7168 x 6101 units).

### In use, confirmed by texture reads (file counts)

| Mod | files read / shipped | Mod | files read / shipped |
|---|---|---|---|
| NMC | 1317 / 5408 | Clothes HD Workers | **14 / 14** |
| Hall Of Face | 55 / 112 | Clothes HD Great Khans | **6 / 6** |
| Improved Male Body | 22 / 59 | Clothes HD Gamblers | 14 / 16 |
| Creatures HD (75099) | **21 / 24** | Clothes HD Prewar | 20 / 24 |
| Clothes HD Kings | 4 / 8 | Clothes HD Doctors | 6 / 18 |
| Clothes HD Brotherhood | 3 / 19 | Clothes HD Unique | 2 / 24 |
| Clothes HD Kids | 4 / 35 | Robots 4K | 5 / 39 |
| Various Signs HD | 4 / 14 | HD Signs Overhaul Part 2 | 4 / 12 |
| Street Signs HD | 5 / 6 | Billboards HD | 7 / 37 |
| Honest Hearts Signs HD | 8 / 16 | Fabulous New Vegas | **5 / 5** |
| Hectrol Duststorm HD | **1 / 1** | Papa Khan Armor Restored | **2 / 2** |
| Clean Tops Interior | **1 / 1** | Improved LOD Noise | 0 / 1 (see below) |

Pip-Boy run: **PopUpMessageIcons 13**, **Vanilla UI Plus 5/16**, LoadingScreens 2, MAPMO 1,
MapMarkerIcons 2, and **one icon each from CPIIconsItems / Weapons / Apparel** — the icon packs do
supply the icons (only the selected item's icon is drawn, hence one file per pack).

### Not exercised by any scene yet — and why

| Mod | Reason | What would show it |
|---|---|---|
| Improved LOD Noise | **inert**: it replaces `textures\effects\noisemap.dds`, and the engine's LOD noise is procedural — cleared the 1.5 GB LOD cache, forced a rebake, and the file was never read (no reference to it exists in the engine either) | would need the engine to sample that texture when baking LOD |
| Little More Lamplight | **records only**: 17 lamp statics placed in the visited cells (`LampPost01/02GLOW`, `OVStreetLightNewFlicker`), but its 4 textures are Fallout 3 building windows and are never read; the night A/B could not separate the lamps from their own flicker (noise 3.29 vs effect 3.68) | a steady night scene, or ask whether the engine draws a STAT's attached LIGH |
| Random Stuff HD | 9 architecture/clutter textures in buildings not visited | inspect its 9 paths, then go there |
| Tribal Armor Restored | needs the tribal armour visible on someone | equip it, or find an NPC wearing it |
| Vanilla Blood Remastered | needs damage (blood decals) | hit an NPC and photograph the decal |
| Weapon Hotkey Icons | **inert**: it is for JAM's weapon wheel, which is not installed; 0 reads even with the hotkey panel open | needs Just Assorted Mods |
| CPIIcons DLC / Reputation / Extension | need DLC items, the reputation screen, or the framework it extends | browse those screens with such items |
| A ConsistentPipBoyIcons v4 | supplies only the 315 paths v5 does not ship | works silently, no separate confirmation |

## The engine bugs this run found (all fixed)

1. **The overlay was never mounted as an overlay.** One folder per mod was indexed as part of the
   path (`mods/CPIIconsItems/textures/...`), a path no asset asks for. Mod *records* loaded (a
   plugin is found by name) and mod *assets* never did. Commit `dc114e85b`.
2. **`--data` runs ignore `plugins.txt`** — base game + DLC masters only. A verification run must
   pass `--plugins`. (Not a bug for players; a trap for every test.)
3. **An overlay plugin given by path could never load** — the engine kept the path as the plugin's
   name, so its masters looked missing. Commit `c49dd9a5a`.
4. **`find` per plugin in the test harness** walked the 12 GB overlay ~22 times per shot: 7 minutes
   per run instead of 7 seconds.

Test aids added while chasing these: `NVF_TRACE_PICTURES` (which file a picture resolves to, and
whether it is loose) and `NVF_TRACE_TEXTURES` (every `.dds` read and its source).

## Space

The "delete the archive after install" rule is now applied retroactively: **76 archives (1.96 GB)
whose mods are installed were deleted** from `~/Downloads`, leaving the archives of mods that are
*not* installed (the slide packs, Pre-Generated LOD, the DLL-only lighting plugins, Atmospheric
Lighting Tweaks, General Lighting Overhaul, More Consistent Vanilla Rock Textures, the Pip-Boy icon
framework) and ~8.5 GB of non-mod files. Free space went from 1.4 GB to **3.3 GB**.

`mods/` is **15 GB**: NMC LARGE 7.2 GB, the Clothes/Signs/Creatures packs ~3.9 GB, the rest ~1 GB.
The Mac has **~3.5 GB free**, and that is the real limit on this list — not the engine. If more is
needed, the honest options are NMC **Medium** instead of Large (saves ~4.5 GB), or deleting the
archives in `~/Downloads` after install (12 GB there).

## Installing another archive

```sh
cd ~/Games/NVForever-native
./modctl.sh install ~/Downloads/<archive> <Name>   # one folder per mod, plugin registered
./modctl.sh plugins                                # NVForever's plugin list (masters first)
./overlap-report.py                                # does another mod shadow it?
./verify-mods.sh <label>                           # pixel A/B with a noise floor
./texture-coverage.sh                              # or: were its files read at all?
```

`modctl.sh` refuses to flatten an asset root (`textures/`, `meshes/`, `menus/`, …) and warns when
such a folder lands at a mod's root, which is the failure that silently voided six texture mods
before it was fixed. FOMODs still need their variant folder promoted by hand.

## Second batch — installed from Downloads after the first audit

26 archives that had never been installed, ~300 MB: **Lumen 2.0** (125 meshes), **Lumen LLL**,
**Lumen Essence**, eight Lumen patches, **Mojave Nights**, **Alternative high-glow moon**,
**Elegant Sun and Sunglare**, **Freeside Signs**, **Casino Posters and Signs HD**, **Classic Vault
13 Jumpsuit**, **Third Version** (`NeoClassicVaultSuit.esp`), **Windows To The Soul**, **Windows of
the Mojave**, **Lucky 38 Lights Redone**, **Character Kit Remake – Teeth**, **Afterglow Neon**,
**Glowing Ghosts**, **Cowboy Victor**, **Simple Freeside Overhaul**. Load order: **25 plugins, 0
dropped**; `ClassicPack/MercenaryPack/TribalPack/CaravanPack.esm` were added as masters because
`NeoClassicVaultSuit.esp` requires `ClassicPack.esm`.

Confirmed by texture reads (Goodsprings / Freeside / Tops): **Freeside Signs 6/6**,
**Mojave Nights 8/10**, Windows To The Soul 6/12, Elegant Sun 2/4, Casino Posters 2/10,
Character Kit Teeth 3/18.

Redundant under the name-order rule: **Alternative high-glow moon 0/9 — fully shadowed by Mojave
Nights** (so it is inert; keep one or the other), and **LumenPatchBeverages / LumenPatchBottles**
(0/3 each, shadowed by other Lumen patches).

Not yet exercised: **Lucky 38 Lights** (needs the Lucky 38 interior), **Lumen 2.0 / LLL** (mesh-only:
the texture trace counts `.dds`, and Lumen ships 181 `.nif` and 2 `.dds`, so it needs a *mesh* read
trace), **Vault 13 Jumpsuit / Third Version** (need someone wearing one), **Windows of the Mojave**
(needs its window in frame).

## Still not installed

Deliberately: the two slide packs (536 MB, ending-only), TTW's loading screens (TTW-only),
Pre-Generated LOD (the engine bakes its own), 3D Rain (DLL; `--rain-3d` is native). Not installed
for space: **AIO Upscales** 1.26 GB, **Posters Remade 4K** 668 MB, **Creatures HD (82849)** 662 MB,
**MUVAT 2K** 403 MB — 3.0 GB in total, against 3.2 GB free.

## The four big packs — installed, archives deleted

Per the "delete the archive after install" rule (now a flag: `./modctl.sh install <archive> <Name>
--delete`, or `NVF_DELETE_ARCHIVE=1`), these were extracted straight into the overlay to halve the
peak disk use, and each archive was deleted afterwards:

| Mod | Files | Reads seen |
|---|---|---|
| **AIO Upscales** | 249 | **interface art only** — 86 endgame slides, 46 loading screens, DLC interface; needs a loading/pause/ending frame to photograph |
| **MUVAT 2K** | 197 | 45 files in Goodsprings/Novac |
| **Creatures HD (82849)** | 35 | 9 files (creature textures) |
| **Posters Remade 4K** | 36 | 1 file (poster textures are in interiors not yet visited) |

Disk: overlay **15 GB**, free **1.5 GB** — the archives gave back 1.3 GB, the packs cost 3.0 GB.

## Precedence collisions introduced by these four

- **MUVAT 2K shadows 40 clothing textures** from the Clothes HD packs (Khans 3, Kings 3, Gamblers 8,
  Workers 7, Doctors 9, Brotherhood 5, Unique 5) purely because `M…` sorts after `C…`. Rename
  `MUVAT2K` to e.g. `A MUVAT2K` to give the 4K faction packs precedence instead.
- **AIO Upscales loses 53 files** to `LoadingScreens` (47) and `MAPMO` (2) for the same reason; it
  supplies 200 of its 249. Rename it to `Z AIOUpscales` if its upscales should win.

## NMC is out, Medium is the plan

NMC LARGE (7.2 GB) was removed on 2026-11-17: the overlay went **13 → 6.2 GB** and free space
**9.2 → 19 GB**. The owner will download **NMCs Textures NV MEDIUM Pack**; the swap is part of
Phase A6 (texture budget) — delete `mods/00 NMC`, install Medium, re-gate, snapshot. Until then
the game runs on the other texture packs plus vanilla assets.

See **`STABILITY.md`** for which of the community's stability fixes apply to this engine (and
which are impossible by construction), and **`PLUGINS.md`** for the native module interface that
replaces "port the DLL".

## 2026-11-21 — MAC-10 F3 TTW and Revised Mojave 2.33 (owner supplied the Fallout 3 archives)

- **Fallout 3 source archives** (read-only, from the owner's `~/Downloads/Data.rar`): `~/Games/Fallout3/Data`
  holds `Fallout - Meshes.bsa`, `Fallout - Textures.bsa`, the 5 DLC `Main.bsa` and their `.x5` files. Voices,
  sounds and menu voices were not extracted.
- **MAC10F3Meshes** (MAC-10 F3 TTW v5, `Mac10Fallout3.mpi`): the package is a BSA v105 of 493 xdelta3 patches plus
  `_package/index.json` (asset rule `[tag, 2, "", 3, srcLoc, dstLoc, path]`: read `path` from Locations[srcLoc],
  apply `path.xd3`). Applied on the Mac with `mpi-tools/apply_mpi.py` (xdelta3 from Homebrew): **493 patched, 0
  missing, 0 failed** (xdelta3 checks each result's checksum). 138 MB of loose meshes. Plus 19 Fallout 3 textures
  those meshes and Revised Mojave's need that no installed archive has (`mpi-tools/f3tex.py`), copied loose into
  the same mod (only missing paths, so no New Vegas texture is replaced).
- **RevisedMojave** (FOMOD choices by hand): Revised Mojave.esm/.bsa/.override + textures, and the Mojave NPCs,
  Mojave Raiders (full) and The Living Desert patches. Not installed: YUP, NOPE, Goodies, TGMIO, Raiders Lite, VNVE
  patches (mods not in the load order); the loose `meshes/AnimGroupOverride/RevisedMojave_NVAO.json` and
  `config/ISControl/…ini` (no installer option names them). plugins.txt: Revised Mojave.esm moved above its patches.
- Checked: all 4 plugins load; `asset-gaps.sh WestsideMain`: 0 missing models. Still missing: 19 textures in no
  installed archive and not in Fallout 3 either (`fusemiscresources\…`, `pistoldungeonpieces\…`, `az…` names):
  resource packs Revised Mojave's meshes point to; see `mpi-tools/f3tex.py --dry` for the list.
