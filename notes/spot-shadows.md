# Spot shadows: honour LIGH `Spot Shadow`, capped and off by default

Status: implemented, not built or run (the orchestrator builds and measures).
Patch: [`patches/spot-shadows.patch`](patches/spot-shadows.patch) (259 lines, three files).
Data check: the flag is **set by no record in the ten masters** — see §1. This is the most
important fact in this report.

## 0. The short version

- `LIGH` DATA bit 10 (`Spot Shadow`, parsed at `crates/fnv-world/src/lighting.rs:192`) is now
  honoured: a spot light whose record sets it becomes a `SpotShadowCandidate`, and
  `choose_spot_shadows` gives the nearest **`--spot-shadows <n>`** candidates a shadow map
  (nearest to the main camera, hard limit 8, hidden/disabled lights excluded, a light that
  casts keeps its slot until a challenger is 10 % nearer).
- The flag defaults to **0 = off**. With 0 the system is **not added to the schedule**, every
  light still spawns `shadow_maps_enabled: false`, and nothing reads the marker. Render output
  and log output are identical to today (§3). No parity golden or scenario changes.
- **The vanilla data does not use the feature.** All ten masters hold 731 `LIGH` records and
  none sets `Spot Light` (bit 9) or `Spot Shadow` (bit 10) (§1). So the default-off change is a
  no-op on shipped data, and the measurement plan needs a one-record test override (§7).
- Bevy 0.20.1 and this engine already cast a spot shadow — the player's flashlight — so the
  renderer path is exercised, not new. Verified from source; see §4.

## 1. Finding: no `LIGH` in the ten masters sets `Spot Light` or `Spot Shadow`

The mission's premise (the data authors shadow-casting spots) does not hold for the installed
game data. Reproduce:

```sh
D="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
./target/release/fnvtool esm fields --schema schemas/fnv "$D" \
  FalloutNV.esm DeadMoney.esm HonestHearts.esm OldWorldBlues.esm LonesomeRoad.esm \
  GunRunnersArsenal.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm CaravanPack.esm \
| python3 -c 'import json,sys; d=json.load(sys.stdin);
print(d["records"]["LIGH"]); print([e["bits"] for e in d["fields"] if e["path"]=="LIGH/DATA/flags"])'
```

Observed 2026-11-16:

```
LIGH count 731  (records in the five plugins that hold LIGH: FalloutNV.esm + 4 story DLCs;
                 GRA and the four pre-order packs hold none)
LIGH/DATA/flags: 731 present, 147 non-zero, bits =
  {'Dynamic': 4, 'Flicker': 93, 'Flicker Slow': 22, 'Pulse': 14, 'Pulse Slow': 14}
```

147 = 4 + 93 + 22 + 14 + 14 exactly, so **no other flag bit is set anywhere**. There is no spot
light, hence no spot shadow, in vanilla. `docs/handoff/esm-data-audit-2026-10-25.md:164` reached
the same conclusion ("no LIGH in the masters sets Spot Shadow … Shadows off for placed lights
is a performance choice, not missing data").

Consequences, stated plainly:

- This feature changes nothing in the shipped game's pictures. It is a **format/data parity** fix
  (do not throw authored data away) and a hook for **mods** that do set the flag.
- What is not supported is that **vanilla content** uses spot shadows: no `LIGH` sets either
  flag, and the shipped INI has no spot-shadow count key (only `bEquippedTorchesCastShadows=0`,
  the held light, which our flashlight deliberately ignores). The format does define the flags,
  and the renderer can honour them; there is simply nothing in the ten masters to honour.
- The "find an interior that has spot shadows" step is impossible on vanilla data. §7 gives a
  validated 217-byte override plugin instead: one `LIGH` record, full data copied, bits 9+10
  set, listing `FalloutNV.esm` as its master.

## 2. What was implemented

`engine/nvforever/src/lights.rs`:

| Item | Purpose |
|---|---|
| `SpotShadowCandidate` (component) | Put on a spot light whose `LIGH` has `SPOT_SHADOW` (`lights.rs:715-716`). Inert without the flag. |
| `SpotShadowBudget(usize)` (resource) | The `--spot-shadows` value, clamped to `MAX_SPOT_SHADOWS = 8`. |
| `nearest_casters(&[(d², casting)], cap)` | Pure selection: sort by `d²`, a light that casts now counts as `0.81·d²` (a 10 % nearer distance) to stop slot chatter; tie-break by index. |
| `choose_spot_shadows` | Runs each frame only when the budget is > 0. Filters `ViewVisibility` (script-disabled/unloaded lights give up their slot), sorts, writes `SpotLight::shadow_maps_enabled` only when it changes, and logs the chosen reference FormIDs when the set changes. |
| `LightsPlugin { spot_shadows }` | Registers the resource; **adds the system only if the value is > 0**; warns and clamps above 8. |
| Spot spawn | `shadow_map_near_z: SPOT_SHADOW_NEAR` (8 game units, the flashlight's `NEAR`; Bevy's 0.1 wastes depth precision over hundreds of units). Inert while `shadow_maps_enabled` is false. |

`engine/nvforever/src/main.rs`:

- `--spot-shadows <n>`, `default_value_t = 0`, documented as a test aid; a value is required
  (`--spot-shadows` alone is a CLI error). Passed as `lights::LightsPlugin { spot_shadows }`.
- A parse test pins the default 0 and `--spot-shadows 2`.

`docs/spec-notes/world.md` §8: a sentence on the flag plus the observed "no master sets it".

Selection details worth keeping in mind:

- **Nearest**: distance² from the light's `GlobalTransform` to the `WorldCamera` camera
  (`fly::WorldCamera`, never the reflection/scope/menu cameras), recomputed every frame.
- **No churn**: a currently casting light is favoured by `0.81`; the shadow texture's layer
  count changes only when the **number** of casters changes, and Bevy despawns/recreates only
  the views that changed. One frame of camera lag is possible (Update runs before transform
  propagation); newly spawned lights are never selected on their identity-transform frame
  because `ViewVisibility` is still false then.
- **Disabled lights**: `ViewVisibility == false` means a light a script turned off (or a cell
  being unloaded) both loses its slot and has the bit cleared, so it cannot keep a stale slot.
- **Flashlight**: it has no `SpotShadowCandidate`, so it is untouched and still always casts.
  The cap therefore governs **authored** spot shadows; with the flashlight on the total number
  of spot shadow maps is `n + 1`. This is deliberate (the flashlight existed before and its
  behaviour must not change) and is called out in the code.
- **Hard limit**: 8. More than that logs
  `lights: --spot-shadows 12 is over the limit of 8; using 8`.

## 3. Why the default cannot regress

With the flag absent or `0`:

- `LightsPlugin` inserts `SpotShadowBudget(0)` but **does not add `choose_spot_shadows`** to the
  schedule. No query runs, no component is written.
- Every spot and point light still spawns with `shadow_maps_enabled: false`; Bevy allocates no
  shadow view and no extra texture layer.
- The only per-entity additions are (a) an unread `SpotShadowCandidate` marker on records that
  set the flag (none in vanilla) and (b) `shadow_map_near_z = 8.0` on spot lights, a field Bevy
  reads only when `shadow_maps_enabled` is true (`bevy_light-0.20.1/src/spot_light.rs:254`).
- No new log line: the `spot shadows:` line is inside the unregistered system.

So with `--spot-shadows 0` the **rendered pixels and the log are identical to the unpatched
build**; the only observable difference is one inert component and one resource in the ECS.
The code guarantees this structurally rather than by a flag test inside the system. No parity
golden, scenario or default was touched. (The patch also does not change the flashlight, the
sun's shadows, or any setting row.)

A byte-for-byte screenshot check is in §7, step 1.

## 4. What is verified, from where

**Verified from source (Bevy 0.20.1 + this tree):**

- `SpotLight::shadow_maps_enabled` exists and defaults to false
  (`bevy_light-0.20.1/src/spot_light.rs:59-64,158`).
- A shadowed spot gets a shadow view: `prepare_lights` counts
  `shadow_maps_enabled && spot_light_angles.is_some()`, sorts those first among spot lights,
  and calls `create_spot_shadow_map`
  (`engine/vendor/bevy_pbr/src/render/light.rs:1267-1273,1280-1285,1680-1744,2281-2360`).
  `update_spot_light_frusta` computes the culling frustum only for shadowed spots
  (`bevy_light-0.20.1/src/spot_light.rs:246-274`).
- Spot shadow maps **share the directional shadow map texture** with the sun's cascades:
  layer count = `num_directional_cascades_enabled + spot_light_shadow_maps_count`
  (`engine/vendor/bevy_pbr/src/render/light.rs:1538-1549`), and the resolution is
  `DirectionalLightShadowMap.size` (`:2294,2343-2346`) — this engine sets 2048
  (`engine/nvforever/src/graphics.rs`, `SHADOW_MAP`). A count change reallocates the array; the
  vendored code then draws every cascade that frame and logs
  `held shadow maps: a new directional shadow texture (N layers) …`
  (`engine/vendor/bevy_pbr/src/render/light.rs:1560-1579`).
- The engine **already uses** spot shadows: `flashlight.rs` spawns a `SpotLight` with
  `shadow_maps_enabled: true` (`engine/nvforever/src/flashlight.rs:92`), and the vendored code
  names it (`engine/vendor/bevy_pbr/src/render/light.rs:1562`).
- The display-value shader patch multiplies the spot contribution by Bevy's `shadow` term
  (`lights.rs`, `DISPLAY_EDITS`, the `nvf_spot_display(...) * shadow` line), so a spot shadow
  attenuates the display-value sum like every other shadow.

**UNVERIFIED (not run — this agent must not launch the game):**

- Actual image quality of an authored spot shadow (depth/normal bias, acne, peter-panning).
  Bevy's defaults are used; 2048² over a 200-unit light is generous, over a 2,000-unit light it
  is not. Tune `shadow_depth_bias`/`shadow_normal_bias` only if the measurement in §7 shows a
  defect.
- The exact cost (§6 is an estimate).
- Spot **aim**: `spawn_light` throws the reference's rotation away and uses
  `looking_to(-Vec3::Z, Vec3::Y)` (`lights.rs:710-711`), i.e. game **+Y** for every spot light.
  This is a pre-existing limitation (there was no vanilla spot light to notice it on). With a
  test plugin the cone points north, not where the fixture's model points. A shadow will still
  appear, but "the lamp's shade falls on the floor" is not guaranteed. Fixing aim is a separate
  change and deliberately not part of this patch.
- Whether the original game's cap key exists at all; the shipped INI has none, and
  `bEquippedTorchesCastShadows=0`.

**Assumption (marked):** the flashlight should not consume the authored budget. Reading the
cap as "authored spot shadows" keeps the flashlight's behaviour exactly as it was and keeps the
budget a property of the data, not of the player's equipment. If the owner prefers a total cap,
the selector can count `PlayerFlashlight` as a pre-selected slot; that is a two-line change.

## 5. Diff size

```
 engine/nvforever/src/lights.rs | 134 +++++++++++++++++++++++++++++++++++++++--
 engine/nvforever/src/main.rs   |  15 +++++++++++-
 docs/spec-notes/world.md       |   7 ++-
```

The patch was checked with `git apply --check` against `0578e897c` (the tree's HEAD while this
was written). The working tree also contains unrelated in-progress work from other tasks
(`cell_buffer`, `fnv-game`, `radius`, …); **the patch file contains only the three files and
the hunks above**, generated from HEAD plus these edits.

## 6. Cost, honestly

Per shadowed spot light:

| Resource | Amount | Note |
|---|---|---|
| VRAM | 2048×2048×4 B = **16 MiB** per layer | `Depth32Float`; the array is `cascades + spots` layers. With 3 sun cascades: 48 MiB → 80 MiB at 2 spots, 112 MiB at 4. |
| GPU pass | one shadow pass over meshes in the spot's cone | Culled by `Frustum` (radius 200 units, 90° cone in the test); far fewer casters than a sun cascade. |
| CPU | O(C log C) over visible candidates, ~178 in Vault 21 | trivial; only when the budget > 0. |
| Frame hitch | none steady-state; a **new texture + all cascades redrawn** when the *count* changes (startup, a light disabled, crossing rooms if the number of visible candidates changes) | one frame; logged. |
| First use | pipeline compile for shadow-casting materials | same class as the sun's first shadowed frame; warm runs hide it. |

Estimate for the test scene: **+0.05–0.3 ms per spot, so about +0.2–1.2 ms for four**, at 1080p
on an RTX 4070 — several times cheaper than the sun's 3 cascades (7.6 → 14.4 ms at
Goodsprings, `docs/design/graphics-enhanced.md`), because the cone is small. **This is an
estimate, not a measurement.** The plan below replaces it with a number.

The `--spot-shadows 4` VRAM cost is the bigger surprise: +64 MiB, and the map is 2048² because
Bevy ties spot maps to the directional map size. Bevy caps the total array at the device's
`max_texture_array_layers`; 3 cascades + 8 spots is 11 layers, far below any native
Vulkan/Metal device's limit, so the clamp is about cost, not allocation failure. If the map
size turns out to be too much, the clean follow-up is a separate `SpotLightShadowMap` resource
in bevy_pbr (not possible from this repo without another vendored patch), or defaulting to 2.

## 7. Measurement plan

### Step 0 — a `LIGH` that sets the flag (vanilla has none)

Save the script below as `spot_shadow_test_plugin.py`. It copies the raw bytes of
`Vault21KeySoftOrange` (`0x00117849`; radius 200, colour (237,121,16), fade 0.55, FOV 90, placed
**178 times, all enabled** in `2EOVault21` = "Vault 21") out of FalloutNV.esm, sets bits 9 and
10 of its DATA flags, and writes a 217-byte override plugin that names FalloutNV.esm as master.
Nothing else changes. (This recipe was validated with `fnvtool esm decode` and
`fnvtool esm fields`, which report `flags set: ["Spot Light","Spot Shadow"]` and
`Spot Light: 1, Spot Shadow: 1`; the engine has not been run.)

```python
#!/usr/bin/env python3
# Usage: python3 spot_shadow_test_plugin.py <FalloutNV.esm> <out.esp> [formid]
import struct, sys
SIG, FID = 0, 12

def find_record(data, base, end, sig, want):
    p = base
    while p + 24 <= end:
        s = data[p:p + 4]
        size = struct.unpack_from("<I", data, p + 4)[0]
        if s == b"GRUP":
            got = find_record(data, p + 24, p + size, sig, want)
            if got: return got
            p += size; continue
        if s == sig and struct.unpack_from("<I", data, p + FID)[0] == want:
            return p, p + 24 + size
        p += 24 + size

def subrecords(payload):
    p = 0
    while p + 6 <= len(payload):
        sig, n = payload[p:p + 4], struct.unpack_from("<H", payload, p + 4)[0]
        yield sig, p + 6, p + 6 + n
        p += 6 + n

def record(sig, fid, flags, payload):
    return sig + struct.pack("<IIIIHH", len(payload), flags, fid, 0, 15, 0) + payload

def grup(label, body):
    return b"GRUP" + struct.pack("<I", 24 + len(body)) + label + struct.pack("<i", 0) + b"\0" * 8 + body

esm, out = sys.argv[1], sys.argv[2]
want = int(sys.argv[3], 0) if len(sys.argv) > 3 else 0x00117849
data = open(esm, "rb").read()
start, stop = find_record(data, 0, len(data), b"LIGH", want)
raw, payload = bytearray(data[start:stop]), bytearray(data[start + 24:stop])
for sig, a, b in subrecords(payload):
    if sig == b"DATA":
        struct.pack_into("<I", payload, a + 12, struct.unpack_from("<I", payload, a + 12)[0] | (1 << 9) | (1 << 10))
raw[24:] = payload
hedr = struct.pack("<fII", 1.34, 1, want + 1)
master = b"FalloutNV.esm\0"
tes4 = record(b"TES4", 0, 0, b"HEDR" + struct.pack("<H", len(hedr)) + hedr
              + b"MAST" + struct.pack("<H", len(master)) + master
              + b"DATA" + struct.pack("<H", 8) + struct.pack("<Q", len(data)))
open(out, "wb").write(tes4 + grup(b"LIGH", bytes(raw)))
print(f"{out}: LIGH 0x{want:08X} with Spot Light + Spot Shadow")
```

```sh
D="$HOME/Games/Heroic/FalloutNewVegas/Fallout New Vegas English/Data"
MODS="$HOME/Library/Application Support/NVForever/mods"   # nvforever opens this before Data/
python3 spot_shadow_test_plugin.py "$D/FalloutNV.esm" "$MODS/NVFSpotShadowTest.esp"
```

`--plugins` needs all ten masters plus the override (the override last).

Common arguments for every run: Vault 21's control room, camera at eye height 64 above the
floor (floor z ≈ 7936), looking north at the ceiling key lights (nudge `--pos` if it starts
inside the table at 1872,1336,7936):

```sh
DATA="$D"
NVF=./engine/target/release/nvforever   # or wherever the orchestrator built it
COMMON=(--data "$DATA" --cell 2EOVault21 --pos=1872,1200,8000 --heading=0 --pitch=-15
  --plugins FalloutNV.esm DeadMoney.esm HonestHearts.esm OldWorldBlues.esm LonesomeRoad.esm
            GunRunnersArsenal.esm ClassicPack.esm MercenaryPack.esm TribalPack.esm
            CaravanPack.esm NVFSpotShadowTest.esp)
```

### Step 1 — prove 0 is today (no test plugin needed)

```sh
"$NVF" --data "$D" --cell 2EOVault21 --pos=1872,1200,8000 --heading=0 --pitch=-15 \
  --screenshot=/tmp/spot-absent.png --screenshot-delay 6
"$NVF" --data "$D" --cell 2EOVault21 --pos=1872,1200,8000 --heading=0 --pitch=-15 \
  --spot-shadows 0 --screenshot=/tmp/spot-0.png --screenshot-delay 6
cmp /tmp/spot-absent.png /tmp/spot-0.png && echo IDENTICAL
```

Also diff the two full logs: neither may contain `spot shadows:`. (If the PNG encoder embeds
nondeterministic metadata, compare pixels instead: `magick compare -metric AE a.png b.png null:`
must print 0.) Repeat once with the test plugin: `--spot-shadows 0` must show no shadows and
print no `spot shadows:` line; that is the same state an unpatched build puts the plugin in.

### Step 2 — the cost and the cap

Three runs each (warm caches; discard the first), 5-second samples, 40 seconds:

```sh
for n in 0 2 4; do
  "$NVF" "${COMMON[@]}" --spot-shadows $n --log-frame-times 5 --run-seconds 40 \
    | grep -E 'frame time:|spot shadows:|held shadow maps'
done
```

Record the mean/slowest of the last four samples (`frame time: …`). With the static camera the
only difference is the shadow passes. Expected shape:

| n | `spot shadows:` line | layers in the directional map (no sun / sun) | Δ frame time |
|---|---|---|---|
| 0 | *(none)* | 1 / 3 | baseline |
| 2 | `spot shadows: 2 of N authored spot lights cast (budget 2): 0x…, 0x…` | 2 / 5 | +est. 0.1–0.6 ms |
| 4 | `spot shadows: 4 of N … (budget 4): 0x…` | 4 / 7 | +est. 0.2–1.2 ms |

`N` is the visible candidates (≈178 in this cell; room culling/script state can lower it).
The FormIDs are **reference** FormIDs, not the LIGH base (all four share `0x00117849`).

Proof the cap works: n=2 prints exactly two IDs, n=4 four; the two at n=2 are the nearest
(turn around to a different room and a new `spot shadows:` line appears with different IDs
within a frame or two). `--spot-shadows 12` prints the clamping warning and uses 8.

### Step 3 — the visual check

```sh
for n in 0 2 4; do
  "$NVF" "${COMMON[@]}" --spot-shadows $n --screenshot=/tmp/spot-$n.png --screenshot-delay 6
done
```

At the same camera: all three images share the **same spot cones** (the test plugin sets
`Spot Light` for n=0 too), but 2 and 4 add hard-edged shadows from the tables, consoles and
vault suit clutter in the cone, falling along the cone (game +Y here — see the aim caveat, so
look for them ahead of the lamps, not necessarily below them). The difference 0→2 is the
feature; 2→4 adds two more shadowed pools. Nothing else should change (same exposure, same
lights). If the shadow map is upside down or detached, the bias/near-plane caveat in §4 is the
place to look.

### Step 4 — the log line that proves the code path ran

- `spot shadows: 2 of N authored spot lights cast (budget 2): 0x…, 0x…` once when the set
  becomes known, and again whenever the set changes (walking to another room).
- With sun shadows on, the first frame that has two shadowed spots logs
  `held shadow maps: a new directional shadow texture (5 layers): every cascade drawn this frame`
  once (the array grew from 3 to 5 layers). With sun shadows off, `(2 layers)`.
- With `--spot-shadows 0`: no `spot shadows:` line at all.

## 8. What I would do next (not in this patch)

1. **Aim**: use the reference's rotation for spot lights (`rt` is already the reference's affine;
   `Transform::from_matrix(Mat4::from(rt)).looking_to(-Vec3::Z, Vec3::Y)` or the game-space
   equivalent). Needed before any mod-authored spot light looks right, independent of shadows.
2. **A smaller spot map** or per-light resolution if the measurement shows VRAM is the cost, not
   the pass. Bevy shares the directional array, so this is a bevy_pbr patch.
3. A settings-page row (Graphics ▸ Picture, next to Sun shadows) only if this becomes a
   user-facing feature; today it is a test aid and the default is off, so no row was added.
4. If the owner wants the flashlight inside the cap, count `PlayerFlashlight` as a pre-selected
   slot (§4, assumption).
