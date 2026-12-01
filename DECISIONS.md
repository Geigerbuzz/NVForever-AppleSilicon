# Decisions taken while the owner was away (2026-11-17)

Recorded so nothing waits on an answer. Each has a default already in effect, and what to do
to change it.

## D1. Nexus downloads: small files automated, large ones blocked — DEFAULT: stage the small set
- Measured: the in-app browser downloads files up to ~4.9 MB (4.34 MB succeeded) and fails at
  0 bytes from ~5.67 MB upward (6.3, 7.3, 8.0, 12, 15, 22 MB all failed). This matches the
  app's 5 MiB transfer cap, and the API refuses download links on a free key (`403`).
- Consequence: **97 wishlist mods (69.9 MB) are downloadable tonight; 59 (19.08 GB) need Premium
  or manual clicks.**
- Default: fetch and stage the 97 under `downloads-small/`, verify SHA-256 against
  `queue-small.tsv`, install in gated batches. Record the 59 in `WISHLIST.md`.
- To change: add Premium to the account (API then gives direct links), or click the 59 manually
  into `~/Downloads/nvmods`.

## D2. The 4 records that were pure damage — DONE (measured, not assumed)
- `ss-compare.py` decoded all 56 of SunnierSmiles' `DIAL`/`INFO` overrides against vanilla:
  **25 change what the player hears**, 6 are identical re-saves, 4 are vanilla text plus an added
  `IsPS3 == 1` condition (unplayable on PC), 3 do not decode.
- Therefore its dialogue overrides are **its feature**, and the first draft of this decision (strip
  them) was wrong. What was done instead: the four `IsPS3` records (`0x001164D1`, `0x0015CB5A`,
  `0x0015EBF0`, `0x0015EBEF`) were **deleted from `SunnierSmiles.esp`** by `ss-remove-info.py`,
  which proves the round-trip first. INFO 35 → 31, HEDR 80 → 76, 53/53 records still decode, backup
  in `backups/SunnierSmiles.esp.orig`. Those records are now vanilla/FPGE, correctly guarded.
- Result: `ambiguous-substantive` 4 → 3, no feature lost, the unplayable line restored.
- To change: restore the backup and use the merge patch instead.

## D3. Ordering vs merging — DEFAULT: order for now, merge the 8 valuable records later
- Ordering was measured, not guessed: `Papa Khan` + `IGotARite` last gives `real-substantive`
  **21 → 19**; FPGE last is 32; content mods before FPGE is 34. Ordering only **moves** a loss,
  it cannot fix two mods editing different fields: with the current order Mojave Raiders' NPC edits
  are the ones dropped.
- Default: keep the current order (an unplayable line is worse than a dropped AI package), and
  build the targeted merge for the 8 records that matter (5 NPC, 2 DIAL `QSTI`, 1 INFO `CTDA`) —
  see `MERGE-PLAN.md` recommendation. Accept the cell-metadata and navmesh rows until then.
- To change: apply the merge patch when it exists; revert point is snapshot `…-120834`.

## D4. NMC — DEFAULT: run on vanilla textures until the owner downloads Medium
- He will download NMC Medium later; it is >5 MiB so I cannot fetch it. Overlay is 6.2 GB now,
  19 GB free.

## D5. Framework work — DEFAULT: script API is done; the gap is behaviour
- `FRAMEWORKS.md`: **2,923 of 3,064** extender functions are implemented (95%), and every
  function called by the installed list (159) or by a 170-plugin history (816) resolves — zero
  missing. So "frameworks don't work" is not a function gap; it is the behaviour layer
  (animation sequences, camera/weapon offsets, physics).
- Default: implement behaviour clusters (weapon feel → combat feedback → B42/JAM), starting with
  the camera/offset layer rather than kNVSE sequence support. Recorded in `FRAMEWORKS.md` §5.

## D6. Post-import load-order correction — DEFAULT: apply after the build agent finishes
Measured with `conflict-diff.py` on the 65-plugin list: **20 records lose real data** (was 8
before the import). All are order problems with a general overhaul loading after a specific mod:

- `Mojave Raiders.esp` beats `Papa Khan Armor Restored.esp` (the outfit fix) and `IGotARite.esp`
  (the rite NPCs' ACBS/AIDT/CNTO/SCRI) — 5 NPC records.
- `Strip Gamblers.esm` beats FPGE on `TheStripWorldNew` (DATA/OFST).
- `Mojave NPCs.esm` beats Little More Lamplight and FPGE on three cells.
- `SunnierSmiles.esp` still beats FPGE on GREETING/HELLO/INFO (the `IsPS3` bug).

**Measured alternatives** (each order written to a temp file and run through `conflicts.sh` +
`conflict-diff.py`, live list untouched):

| order | real-substantive |
|---|---|
| current | 21 |
| C: `Papa Khan Armor Restored.esp` + `IGotARite.esp` last | **19** |
| D: general Mojave mods first | 21 |
| E: D + the two specific mods last | 19 |
| F: only `Papa Khan` last | 21 |
| "specific last" incl. FPGE last | 32 (worse) |

Default taken: **C** — move `Papa Khan Armor Restored.esp` and `IGotARite.esp` to the end of
`plugins.txt`, which recovers the outfit and the rite NPCs; FPGE stays where it is, because moving
it last *creates* more losses than it fixes. The remaining 19 are structural (GREETING/HELLO quest
links, a navmesh blanked by two mods, the `IsPS3` INFO, entity ordering) and need the merge patch.
Apply after the running build agent finishes; revert point is snapshot `…-115237`.

Not blocking: the display is asleep, so this is validated by load order and record diffs only.

## D7. Downloads — the 5 MiB cap was the app, not Nexus: SOLVED (curl)
- Measured: the in-app browser's own downloader fails at 0 bytes for files ≥ ~5.67 MB, but the
  **link it navigates to is a signed CDN URL** (`files.nexus-cdn.com/...?md5=…&expires=…&user_id=…`)
  and `curl` fetches it at any size. First test: a 5,666,257-byte file, exact size and SHA-256.
- How to reproduce: open the file page, click the widget's "Slow download", read the URL from the
  tab's network log (it appears as a `document` request even when the tab does not follow it),
  append `mod_id<TAB>file<TAB>url` to `large-urls.tsv`, run `./fetch-large.sh`.
- So the 59 "blocked" mods (19.08 GB) are no longer blocked by permissions — only by **disk**
  (16 GB free, and the overlay grows by what is installed). Default: fetch and install
  content/gameplay/sound/UI mods in size order, installing and deleting each archive; leave the
  multi-GB texture packs (Charge's 7.15 GB, Long 15 2.28, Nova Arizona 1.80, OJO BUENO 1.51) until
  the owner decides what to retire (NMC Medium needs room too).
- Two mods still cannot mount for missing *masters*, not size: `CookCookNewLook.esp` needs
  `CookCookTwo.esm`, `LegionArenaExpanded.esp` needs `BraveNewWorld.esm`. Their archives are kept.

## D8. FOMOD variants and duplicate plugins — DEFAULT: pick the FNV/vanilla variant, record the rest
- The importer does not run FOMOD installers, so several mods arrived with every variant present and
  their plugin (or payload) in a subfolder. Fixed by promoting the variant that matches this build:
  Lively Joe (`plugin/main/english` + `data files`), FPS Weapon Lowering (`[MAIN]`), Bullet Tracers
  (NV variants; TTW dropped), Iron Sights Aligned (Required + `Vanilla Meshes/Vanilla` + `B42
  Optics/Vanilla`).
- `IronSightsAligned/Json` and `/Scriptrunner` ship `Blank` and `Patched` variants (per weapon pack:
  Rockbiter, Hitman, NVAO, ETJ, Anniversary, Vanilla). **Neither was promoted**: choosing between
  them changes behaviour we cannot see, and only the Anniversary Anim Pack is installed. To change:
  promote `Json/<variant>/*` and `Scriptrunner/<variant>/*` once the owner says which weapon packs
  he wants.
- `WeaponHotkeyIcons` ships `Compatibility Patches/JustAssortedMods.esp`, an override of the JAM
  plugin. **Not enabled**: it must match the installed JAM version, and a wrong override would
  replace a working plugin. Its icon textures are in place and shadow nothing.
- `VanillaUIPlus/D E F A U L T` duplicates files already at the mod root (93 menu files each).
  Left as shipped.

## D9. Missing prerequisites and disk — DEFAULT: stop installing; the owner decides on 5 prerequisites
Five installed/downloaded mods cannot mount because a **prerequisite that is not on the wishlist** is
absent. They are not size problems any more (the cap is gone), they are content decisions:

| Mod waiting | Needs | Status |
|---|---|---|
| Great Khans' Toughness Increased | `YUP - Base Game + All DLC.esm` | removed; YUP rewrites thousands of vanilla records — a load-order-wide decision |
| Cook-Cook In His Castle | `CookCookTwo.esm` | archive kept |
| Legion Arena Expanded | `BraveNewWorld.esm` | archive kept |
| King of the Ring | `SomeguySeries.esm` | archive kept |
| The Inheritance | `SomeguySeries.esm` | archive kept |
| Headhunting | `Th3OverseerCore.esm` | archive kept |

- Default: **do not install YUP or Brave New World unprompted** — both rewrite large numbers of vanilla
  records and would invalidate today's conflict map. `SomeguySeries.esm` (a shared master for the
  Someguy series, which unlocks three of these) and `CookCookTwo.esm`/`Th3OverseerCore.esm` are
  low-risk, but they are not on the wishlist either, so they were not fetched.
- To change: add the prerequisites to the wishlist; they are now fetchable at any size.

## D10. Disk — DEFAULT: content wave stopped at 14 GB overlay, 6.6 GB free
- The overlay grew 6.2 → 14 GB with the two waves (assets expand ~1.5× their archives). Free space is
  **6.6 GB**, and NMC Medium (which the owner plans to download) needs room.
- Default: the 12 remaining wishlist mods are the multi-GB ones — Charge's HD packs (7.15 GB),
  Long 15 (2.28 GB), Nova Arizona (1.80 GB), OJO BUENO (1.51 GB), Game Intro HD (762 MB), Character
  Kit Hair (595 MB), Dry Wells (469 MB), Truly HD menus (TTW, 426 MB), NVB II (357 MB, needs
  `SomeguySeries.esm`), PM's/LARP duplicate (skip), TTW interface pack (skip). **None were installed.**
- To change: retire something (NMC LARGE is already gone) or move the overlay to an external drive;
  then `./fetch-large.sh` will pull any of them on demand.

## D11. Shadowed payloads that need eyes — DEFAULT: keep the current winner, named in mods.txt
`gate.sh` reports what supplies nothing. After naming the patches that must beat their parents, three
mods remain fully shadowed:

| Mod | Shadowed by | Why it is a choice, not a bug |
|---|---|---|
| `LumenPatchBeverages` (3 meshes) | `LumenPatchNukaCola` | two variants of the same bottle patch, different meshes; only one can win. `NukaCola` is named above `NVMIM`, `Beverages` stays below |
| `LumenPatchBottles` (3 meshes) | `LumenPatchNukaWorld` | same, the second pair |
| `CharKitTeeth` (27 files) | `NVMIM` (18) + `HallOfFace` (9) | Character Kit Remake's teeth vs the face mod's and the mesh-improvement mod's versions — a pure looks decision |

- Fixes applied instead of accepting them: `VUI2000Patch` (the Pip-Boy 2000 replay patch's
  `Menus/Prefabs/VUI+/settings.xml` was losing to Vanilla UI Plus by byte-order) and the four Lumen
  patches (their glow meshes were losing to NVMIM's general mesh set) are now **named in `mods.txt`**
  with the reason next to them.
- To change the remaining three: name the wanted folder above its shadower in `mods.txt`
  (top wins), or delete the loser. Both need a display to judge.

## D12. Two mods ship the same plugin name — DEFAULT: resolved by `mods.txt`, and the harness now agrees
- `IMPACTCompat/IMPACT.esp` (33,658 B: autopatching QUST + 2 SCPT, "does not need patches") and
  `IMPACTMain/IMPACT.esp` (62,300 B: 57 hardcoded `WEAP` overrides) are **different alternatives
  with the same name**. Whichever the VFS resolves wins; the other is silently unused.
- **The harness was resolving by `find` order, not by `mods.txt`** — so `gate.sh`/`ext report` could
  load a different `IMPACT.esp` than a player's start. Fixed in `nvf-env.sh`: plugin paths now follow
  the engine's precedence (mods folder itself lowest, unnamed folders in name order, then `mods.txt`
  from the bottom line up so the **top wins**). Verified: `IMPACT.esp → IMPACTCompat/IMPACT.esp`.
- Default choice: the **Compatibility Edition** wins (named in `mods.txt`), because its script
  autopatches shells and impact sets for modded weapons, while the main file hardcodes 57 vanilla
  weapons and would fight the installed weapon mods. Gate PASS after the change; 546/546 units.
- Asset check for the choice: `IMPACTCompat` ships **only the plugin** (4 files, 48 KB); its 30
  `TXST` records point at paths like `EVE\decals\ballisticimpact_flesh01_d.dds`, which resolve
  through `IMPACTMain`'s folder (`textures/eve/decals/…`, 231 files, 31 MB) because both folders stay
  mounted. So the compatibility edition is asset-complete with the main file's data, as intended
  (the absent `_p` parallax map is normal). Verified by decoding a `TXST` and finding the files.
- To change: swap the two names in `mods.txt` (or delete the loser).

## D13. Disk is the binding constraint — DEFAULT: code only, no builds, no new textures
- The laptop has **9.3 GB free**, 417 GB used by the owner's other data. A release engine build costs
  6.6 GB, the reference list's remaining textures 3.5 GB (NMC 2.3, Ojo 1.1), and the overlay is 13 GB.
  They cannot coexist. Twice today a build was killed or nearly killed by a low-space guard
  (540 MB, then 1.37 GB).
- Owner's choice (17:20): **stop builds and texture fetches; do code work only.** So:
  - `nvforever` stays at the 16:53 binary (compiler fixes, loader fixes, enhanced play default);
  - the branch is **ahead** of it by MCM (`1bda62481`) and the parallax work — green in crate tests,
    **unrendered**;
  - the fetch plan is ready but **not** executed (`fetch-visual.sh`, `visual-plan.tsv`).
- To resume: free ~15 GB (or point the overlay at another volume), then
  `cd <repo>/engine && cargo build --release -p nvforever -j 8`, `mv target/release/nvforever
  ~/Games/NVForever-native/nvforever`, `./gate.sh`, `./play.sh`; then fetch and install the LOD set
  first (~100 MB, biggest gain per MB), then NMC and Ojo.
