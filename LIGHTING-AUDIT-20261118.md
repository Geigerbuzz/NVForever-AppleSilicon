# Night lighting / parallax audit — 2026-11-18

> **Update (NVR parity slice):** the followed-up work — linear-HDR post chain behind
> `NVF_HDR_CHAIN`, DICE mode 10, fixed exposure, the Hikikomori `TheStrip.ini` values and
> the new A/B — is in `NVR-HDR-CHAIN-20261118.md`. The diagnosis below still stands; the
> HDR reorder supersedes the "tonemap is a display clip" limitation when its flag is on.

Scope: the Gomorrah-entrance frame (`strip-night.png`, 21:xx), the reported
`eye adaptation: Target LUM 1.40` log, the installed Strip lighting set, and the
reference look in the owner's brief. No game was launched. Source changes were made in
the mini's `~/nvf-build` tree and a release binary was built there; the old binary is
untouched and the fixed one is `/Users/dora/Games/NVForever-native/nvforever.fixed`.

**Short verdict:** the wash is not one bad number. It is four additive mistakes:

1. `hot_light()` still applied the inverse of **Tony McMapface** after the main view's
   tonemapper had been replaced by `min(color, 1)`. A neon tube stored at 0.95 display
   became ~18 in the HDR target, was clipped to pure yellow/white, and fed the HDR
   bright pass.
2. The display-value lighting sum clamped every surface to 1 **before** the tonemap
   (`min(diffuse * sum^2.2, 1)`), and the image-space grade then multiplied by 1.6
   **after** the tonemap. Both are hard clips in the two worst places.
3. The Strip's bloom chain was too aggressive: 0.82 threshold / 0.9 intensity on the
   tonemapped picture, plus a 2.0-strength HDR bright pass.
4. Point/spot attenuation ignored the LIGH DATA **Falloff Exponent** and used a flat
   `1 - (d/r)^2`; mod key lights (fade 1.7–1.85, radius 375–1000) therefore lit a broad
   plateau of facade and ground. All placed lights also have shadows disabled.

Target LUM 1.40 is *not* a bug: 1.40 is the game's `NVDefaultExterior`; the Strip's own
night adapter uses 4.00. Both are in the ESM. The invented part is the engine's
`REFERENCE_EV`/log2 mapping, and the inconsistent way exposure reaches lit vs emissive
surfaces.

---

## 1. Exposure chain, compared with the ESM

### Data

`fnvtool esm decode --schema schemas/fnv --edid NVDefaultExterior FalloutNV.esm`
(FormID `0x0008809D`):

| field | value |
|---|---:|
| Eye Adapt Speed | 0.90 |
| Target LUM | 1.40 |
| Emissive Mult | 1.50 |
| Bright Scale | 2.00 |
| Bright Clamp | 0.60 |
| Upper LUM Clamp | 1.00 |

`TheStripWorldNew` (`0x0013B308`) `INAM` points at that image space. Its night weather
`NVTheStripWeather` (`0x00161241`) links `NVTheStripNightIS` (`0x00161244`, an **IMAD**,
not an IMGS) as its night adapter. The adapter's time-0 keys:

| track | value | final on top of NVDefaultExterior |
|---|---:|---:|
| Eye Adapt Speed Add | 0.92 | 0.92 (the base speed is not used by the adapter's mult 0) |
| Target LUM Add | 4.00 | **4.00** |
| Emissive Mult Add | 4.00 | **4.00** |
| Bright Scale Add | 7.00 | **7.00** |
| Bright Clamp Add | 0.50 | 0.50 |
| Upper LUM Clamp Add | 1.40 | 1.40 |
| Cinematic Brightness Add | 1.60 | **1.60** |
| Cinematic Saturation | 0.85 | 0.85 |
| Cinematic Contrast | 1.00 | 1.00 |
| Tint | (0.608, 0.016, 1.0) × 0.118 | the purple cast |

The engine's log is consistent with the data: at the Strip `Target LUM 4.00` and
`-5.3 EV`; at Freeside/`NVWastelandClear` `Target LUM 1.40` and `-6.8 EV`. (The ESM's
`EYES` record is the character-creation eye-colour record, not an HDR field; the HDR
values live in IMGS `DNAM` and the IMAD `\x00IAD`..`\x10IAD` tracks.) The Strip
weather region `NVtheStripRegion` (`0x00161243`) covers x −10,655..14,496 and
y −15,018..14,719 with 1,024 fall-off, so Gomorrah (x≈−1,500, y≈6,300) is inside it. A
`1.40` log at Gomorrah therefore means the run was **not** on `NVTheStripWeather` (or was
in another cell); check the `sky:` line in the same log.

### What the engine does

`engine/nvforever/src/eye_adapt.rs:44-52`:
- `REFERENCE_EV = -6.8` (fitted, not game data)
- `LIFT_SLOPE = 0.85`, `MAX_LIFT = 5.0`
- `BASE_TARGET_LUM = 1.4`

`reference_ev()` (`eye_adapt.rs:160-165`) maps Target LUM with
`-6.8 + log2(target / 1.4)`, so 4.0 → −5.3 EV. `lift()` (`:167-170`) only ever
**brightens** (`clamp(0, MAX_LIFT)`); a scene above the reference is never darkened. The
meter excludes the darkest 10 % and weights sky at 1/16 (`eye_adapt.rs:57-67`,
`:185-198`).

Two structural problems:

1. **The display-value lighting path cancels exposure for lit surfaces.** The injected
   sum divides by `view.exposure` (`engine/nvforever/src/lights.rs:160-168`) and the
   point/ambient colours carry the inverse light unit (`lights.rs:600-605`,
   `:75-86`). Bevy's tonemapper then multiplies by `view.exposure`. Net: a wall's lit
   colour is unchanged by eye adaptation, while the sky and `hot_light()` emissive
   output *are* scaled. The frame's exposure response is therefore not global.
2. **The image-space grade runs after the tonemap and after the clip**
   (`engine/nvforever/src/imagespace.rs:151-153`, `imagespace.wesl:140-152`). For the
   Strip, `NVTheStripNightIS` multiplies by **1.6** there. A display value of 0.70
   becomes 1.12 and hard-clips; the original's curve would have rolled it off. This is
   the largest single cause of "whole facade is white" once a surface is already near 1.

### Fix applied

- Added a soft-shoulder tonemap, **default in enhanced** (`NVF_TONEMAP=soft` forces it;
  `NVF_TONEMAP=clip` restores the old hard clip) (`lights.rs:224-232`, `:280-315`):
  identity below 0.75, exponential approach to 1 above it. `NVF_TONEMAP=tony` keeps
  Bevy's curve. Vanilla/parity runs keep the hard clip.
- Added the matching shoulder in the image-space grade, driven by a new `soft` field
  (`imagespace.rs:69-75`, `:660-661`; `imagespace.wesl:109-116`, `:148-152`), so the
  grade's ×1.6 does not throw away the detail the tonemap just preserved.
- Removed the per-channel `min(..., 1.0)` from the lighting sum
  (`lights.rs:158-168`), so over-range light reaches the tonemap.

No change was made to Target LUM, the eye speed, or the meter. Those match the records.

---

## 2. Bloom / glow, and the exact neon bug

`engine/nvf-assets/src/nif_material.wesl` had two incompatible designs in it:

- the main view's tonemapper is now `min(color, 1)` (`lights.rs:216-222`);
- `hot_light()` still mapped a display value through `tony_inverse()`
  (`old nif_material.wesl`, the table at TONY_IN/TONY_OUT).

`tony_inverse(0.95) ≈ 18`. A yellow tube with channels (0.95, 0.76, 0) therefore wrote
≈ (18, 2.4, 0) into the HDR target. `GAME_CLIP` clipped it to (1, 1, 0) — **pure
yellow** — and the HDR bright pass (threshold 7, strength 2.0 at Bright Scale 7)
sampled the ~18 value (clamped to 16), blurred it, and added it back over the facade.
That is the broad yellow/white halo around the bands, not a light-unit error.

Fix (`engine/nvf-assets/src/nif_material.wesl:230-246`): `hot_light()` now returns the
display value `d = min(lit + e, 0.95)` directly. The inverse-Tony table is gone from
this shader (it remains in `sky.wesl`, where it is still correct and is skipped when
display values are shown).

Bloom numbers:

| pass | old | new | evidence |
|---|---:|---:|---|
| enhanced bloom threshold | 0.82 | **0.95** | `post.rs:45` |
| enhanced bloom knee | 0.12 | 0.06 | `post.rs:46` |
| enhanced bloom intensity | 0.90 | **0.35** | `post.rs:49` |
| HDR bright pass per Bright Scale | 0.40 | 0.25 | `post.rs:109` |
| HDR bright pass maximum | 2.00 | **1.00** | `post.rs:110` |
| Bevy light glow at Bright Scale 2 | 0.09 | unchanged | `post.rs:84` |

The bright pass still sees genuinely additive shapes (light beams, additive glow
cards) above 7; opaque neon no longer feeds it. Neon glow now comes from Bevy's bloom
and the 0.95/0.35 blossom pass, which is what the reference frame shows: a glow around
the tube, not a copy of it smeared over the wall.

**Still not a filmic tonemap.** `NVF_TONEMAP=soft` is a shoulder, not ACES/AgX; it keeps
the engine's display-value intent. A true filmic curve is a separate, larger change and
would need the whole lab-frame fit redone.

---

## 3. Light units and attenuation

The chain is:

- `intensity = 4π² × fade × light_unit` (`lights.rs:600-605`), where
  `light_unit = 1 / Bevy Exposure` (`sky.rs:160-163`); Bevy divides lumens by 4π and
  Lambert by π, so the display-value sum receives `colour × fade × attenuation × N·L`.
- Range is `LIGH DATA radius + REFR XRDS` (`fnv-world/src/lighting.rs:226-229`,
  `lights.rs:635-636`).
- The sum is `diffuse × sum^2.2` (`lights.rs:160-168`); the `falloff_exponent` was
  parsed (`fnv-world/src/lighting.rs:201,220`) but never used.

### The Strip's lights

| record | fade | radius | falloff | colour | refs in StripGomorrah |
|---|---:|---:|---:|---|---:|
| vanilla `StripLightKeyNeutral` 0x0011C904 | 1.90 | 350 | 1.00 | 168,174,142 | 13 |
| StripCinematic override of the same | 1.90 | **650** | **1.50** | 224,251,255 | 13 |
| `StripLightKeyGomorrah` 0x010019AC | 1.85 | 375 | 1.33 | 255,250,216 | 2 |
| `StripLightKeyTops` 0x010013AE | 1.25 | 350 | 2.00 | 221,255,253 | 5 |
| `StripLightKeyGamSWide` 0x010016B2 | 1.00 | 1000 | 1.50 | 255,100,0 | 1 |
| Afterglow `TopsS` 0x0100080E | 1.70 | 375 | 1.30 | 255,79,0 | 2 |
| Street Lamps `i5kstreetlight` 0x01000AE1 | 1.20 | 550 | 1.00 | 228,188,105 | 1,941 refs overall |
| vanilla `stripStreetLight` 0x0012762B | 4.00 | 512 | 1.00 | 150,198,102 | — |
| StripCinematic override of `stripStreetLight` | 3.33 | 512 | 1.15 | 232,253,255 | — |

These values are not absurd for the original's display-value units. Our old attenuation
made them broad:

`att = 1 - (d/r)^2` → new `att = (1 - d/r)^falloff`

| light at distance | old att | new att |
|---|---:|---:|
| Afterglow 1.7, 375, d=100 | 0.93 | 0.66 |
| Afterglow 1.7, 375, d=200 | 0.72 | 0.35 |
| SCL neutral 1.9, 650, d=200 | 0.91 | 0.58 |
| SCL neutral 1.9, 650, d=300 | 0.79 | 0.39 |
| Street lamp 1.2, 550, d=300 | 0.70 | 0.45 |

With the old shape, a 1.7-fade light at 200 units still put 1.2 into the sum and clipped
after `^2.2`; with the new shape it is 0.6 and does not. This is the difference between
a white plateau and a local pool.

### Shadows / occlusion

Every placed light is spawned with `shadow_maps_enabled: false`:
`lights.rs:668` (spot) and `:683` (point). `notes/engine-limits.md` R8 records the same
limit. The LIGH `Spot Shadow` flag (`1 << 10`, `fnv-world/src/lighting.rs:191`) is
parsed but ignored. SSAO is screen-space contact darkening only; it cannot stop a light
from passing through a wall or lighting around a doorway. This is the main reason the
reference's "local pools with dark surroundings" is not fully reachable yet. Honouring
shadows on the handful of Strip key lights would help, but a point light is a 6-face
cube map; the current 18 ms main-thread budget makes that a trade, not a free fix.

### Fix applied

- New `nvf_game_falloff()` in both the PBR and display shaders
  (`lights.rs:30-40`, `:66-73`), selected by the PBR patch at `:522-529`.
- `falloff_exponent` is carried in Bevy's per-light `radius` uniform
  (`position_radius.w`, `lights.rs:653-657` and `:668`/`:683`); the range remains in
  `color_inverse_square_range.w`. Specular highlight size changes by 1–4 world units,
  which is negligible at Strip distances.
- The old squared form remains only for the volumetric pass, which has no per-light
  exponent.

---

## 4. Fix summary and A/B

### Source changes (mini tree `~/nvf-build`)

| file | change |
|---|---|
| `engine/nvforever/src/lights.rs` | data falloff exponent; soft tonemap option; remove display-sum hard clamp |
| `engine/nvforever/src/post.rs` | bloom 0.95/0.35; bright pass max 1.0 |
| `engine/nvforever/src/imagespace.rs` | `soft` grade uniform |
| `engine/nvforever/src/imagespace.wesl` | grade highlight shoulder |
| `engine/nvf-assets/src/nif_material.wesl` | `hot_light()` no longer inverse-Tonys under the clip |

Backups: `~/nvf-build/.fix-backup-20261118/`.
Built release: `~/nvf-build/engine/target/release/nvforever`, copied to
`/Users/dora/Games/NVForever-native/nvforever.fixed` (md5 `156b0b16…`). The installed
`nvforever` is unchanged. No game was launched, so the pixels are unverified.

### A/B camera

The Gomorrah key lights are at `(-1671, 6579, 1201)` and `(-1448, 6347, 1201)`. This
camera looks north into them:

```sh
cd /Users/dora/Games/NVForever-native

# BEFORE (old binary)
NVF_SHOT_SIZE=1600x1000 ./shot.sh /tmp/gomorrah-before.png \
  --world TheStripWorldNew --cell 0,0 --hour 21:40 \
  --pos -1560,6100,1150 --heading 0 --pitch 6 \
  --graphics enhanced --sun-shadows=quality

# AFTER (fixed binary, soft tonemap)
NVF_BIN=$PWD/nvforever.fixed NVF_TONEMAP=soft NVF_SHOT_SIZE=1600x1000 \
  ./shot.sh /tmp/gomorrah-after.png \
  --world TheStripWorldNew --cell 0,0 --hour 21:40 \
  --pos -1560,6100,1150 --heading 0 --pitch 6 \
  --graphics enhanced --sun-shadows=quality

# Tonemap-only control: same fixed binary, old hard clip
NVF_BIN=$PWD/nvforever.fixed NVF_TONEMAP=clip NVF_SHOT_SIZE=1600x1000 \
  ./shot.sh /tmp/gomorrah-after-clip.png \
  --world TheStripWorldNew --cell 0,0 --hour 21:40 \
  --pos -1560,6100,1150 --heading 0 --pitch 6 \
  --graphics enhanced --sun-shadows=quality
```

If the owner's frame is the Tops band close-up rather than the Gomorrah doors, use
`--pos -1439,4200,1150 --heading 0 --pitch 12` with the same three commands. Keep
`--hour 21:40` and `--graphics enhanced` identical; do not change `--size`.

The log line to compare is `light glow: bright pass` (old `2.00` → new `1.00`) and
`lights: display values shown …` (enhanced now logs `soft-clipped above 0.75` by
default; `NVF_TONEMAP=clip` shows the old `clipped`).

---

## 5. Parallax / height-map audit

Native POM is real and on by default in enhanced:
`graphics.rs:183-186`, `:257`, `nif_spawn.rs:938-948`, `nif_material.wesl` calls Bevy's
`pbr_input_from_standard_material`, which runs `parallaxed_uv` when the material has a
depth map (`vendor/bevy_pbr/src/render/pbr_fragment.wesl:140-183`).

It only activates when **all** of these hold:
1. `parallax` graphics switch on (enhanced: yes; log says `parallax`).
2. The NIF shape has BSShaderFlags bit 11 or 28, or names a height map in texture-set
   slot 3 (`nif_spawn.rs:388-390`, `:938-941`).
3. The `_p.dds` exists, decodes as a near-gray height map, has the diffuse's size, and
   the mesh has tangents (`nif_spawn.rs:942-948`; `parallax.rs:5-23`, `:61-70`).
4. Decals: TXST `TX04` plus DODT Parallax (`decals.rs:376-382`).

### Installed content

| mod / path | status |
|---|---|
| **Parallax Shaders - Terrain** (`ParallaxTerrain/Shaders/Loose/*.pso/.vso`) | **cannot run**: Shader Loader compiled shaders only; no height maps, no native POM |
| **VanillaPlusTerrain** (`Shaders/Loose`, DLL) | **cannot run**: DLL + Shader Loader packages; inert |
| **Add2_VanillaPlusAO** (DLL + `.pso/.vso`) | **cannot run**: shader package; native AO is the replacement |
| **SandyRoads** `meshes - enb`, `meshes - enb no rtr` | **cannot run as installed**: ENB mesh variants are in subfolders, and the plugin is disabled (`#SandyRoads.esp`) |
| **Rocks8K** 113 NIFs + `nv_rockformations_01_p.dds` | **works**: every NIF sets `0x80000801` and slot 3 height map; this is the POM the earlier texture audit saw at mip 0 |
| **NVMIM / MAC10Meshes** `rubblepile02.nif` | **works**: bit 11 + slot 3 `RubblePile05_p.dds` |
| **ChargesHD, SandstoneDesert, OjoBueno, NMCLARGE, EXETextures** | **works only where the mesh sets flags 11/28**; they ship `_p.dds` maps |
| **IMPACTMain** decals | **candidate**: ships `_p.dds`; the engine's decal path uses TX04 when DODT names Parallax (`decals.rs:376-382`). Verify the decal data sets the flag |
| **Parallax Shaders - Objects** | **not installed**; it is a Shader Loader package and cannot load. Native POM is the replacement, but it needs `_p` + flags on the target meshes |

### On the Strip itself: POM does **not** run

Decoded from the game's meshes:

- `nv_thetops-casino01.nif`: all materials `shader_flags 0x82000001`/`0x82000081`;
  **no** bit 11/28 and slot 3 empty. Same for `nv_thetops-sign.nif`.
- `wastelandroadstraightlongstrip.nif` / `roadchunk05strip.nif`: flags
  `0x80000101`; no parallax bit, slot 3 empty, no `_p` beside
  `roadwastelandStrip01.dds`.
- The inactive StripCinematic `swsecedge1x03islandyellowc.nif` also has no parallax
  flag and no `_p`.

So the switch is on, but the Strip's stone, metal, sign and road receive **no POM**.
The reference's object parallax is therefore not reproduced on the Strip. It needs
either mesh edits that set the flags and add `_p` maps, or a shader-loader equivalent
that POMs unflagged materials (which we cannot load).

Terrain height blending is a separate switch and is **off** in both presets
(`graphics.rs:252`). `Parallax Shaders - Terrain` contributes no height maps, so there
is no terrain POM either.

---

## 6. SSR audit

SSR is on in enhanced (`graphics.rs:894-898`; log line `screen-space reflections`) and
runs after tonemapping (`ssr.rs:145-160`), half resolution, `MAX_DISTANCE 3000`,
`FADE_START 2000`, `MAX_WEIGHT 0.8`, `F0 0.06` (`ssr.rs:83-113`).

What it can mirror is decided by the frame-alpha mark (`nif_material.wesl:303-320`,
`:693-699`):

```
mirror = smoothstep_down(roughness 0.50 → 0.25) × smoothstep(reflectance 0.10 → 0.55)
```

The Strip's road material has `glossiness 15.0`; `gloss_roughness(15) = 0.586`
(`nif_spawn.rs:601-603`), so `mirror_strength = 0`. The Tops metal at gloss 50 gives
roughness 0.443 and mirror strength ≈ 0.13 before the specular mask; weak. Therefore:
**SSR is running, but the Strip's asphalt and stone are not marked, so the wet-road
reflection in the reference is absent.** This is a material/wetness gap, not a disabled
pass.

Also:
- SSR is skipped under FSR/DLSS (module note, `ssr.rs:52-60`).
- It reads the **tonemapped** picture, so with the old clip it reflected clipped white
  surfaces.
- Terrain is never marked (`ssr.rs:30-40`), and the Strip's road is a mesh, so marking
  it is possible without terrain work.

To get the reference's wet road, the material needs a wetness/roughness override on
road/stone (rain or a graphics switch), plus a way to mark it for SSR. That is a
feature, not a one-line fix; I did not force it because it would make every road mirror.

---

## 7. Content that is installed but not rendered

### General Lighting Overhaul is inert

`GeneralLighting/GLO_Moonlight.ini` asks for `fBrightness = 1.0`, `fAmbientMult = 0.3`,
sky lower/upper 0.2, `fEmissive = 2.75`, `fSunlightDimmerMult = 0.65`. The 19:23 Strip
log still shows the vanilla `brightness 1.60`, `Target LUM 4.00`, so none of those
changes reached the picture.

Cause: `crates/fnv-game/src/nvse_traits.rs:5-7` says the setters are kept for the
session and that wiring them into the engine is a follow-up. `SetImageSpaceTrait` /
`SetImageSpaceModTrait` only insert into `g.traits.values` (`:277-290`); the renderer
still reads the ESM records. The same applies to `SetWeatherTraitNumeric`,
`SetWeatherRGBColor` and `SetLightTraitNumeric`. GLO's 14 scripts compile and run, but
their lighting edits are write-only state. This is the cheapest route to the reference's
darker shadows/sky if those values are wanted; it is not a small patch because it
touches `SkyState`, IMGS/IMAD blending, weather colours and spawned lights.

### Strip Cinematic's FOMOD assets are not mounted

`Live_StripCinematicLightingOverhaul8650121172/` has no root `meshes/` or `textures/`.
They are under `Base - Assets/`, `Base - AssetsNVR/`, `Patch - 2023Full/`, etc. The VFS
indexes the relative path including those folder names (`fnv-vfs/src/lib.rs:343-355`,
`walk` at `:522-545`), so a file at
`Base - Assets/meshes/architecture/strip/...` can never resolve as
`meshes\architecture\strip\...`. The plugin's LIGH/REFR edits are live; its
`nv_thetops-sign_lights.nif`, `gomorrahlights.nif`, NVR emissive textures and
`ultralux*.nif` are not. The same pattern applies to `SandyRoads`' variant folders.
The base `StripCinematicLighting.esp` is the Vanilla (with Gates) variant
(md5 `3901dd8e…`), which is the right one for this load order.

If the owner wants those assets, flatten the chosen `Base - Assets` (standard, not NVR)
into the mod root; do not mount the NVR variant under the current clip.

### The reference's content is mostly not installed

Absent: **Simple Open Strip**, **LightBright Strip Overhaul** (plugin disabled and only
inside a patch folder), **Strip Lights Region Fix**, **Lucky 38 Exterior Remastered**
(Lucky 38 Lights Redone is a different mod), **Animated New Vegas**, **Supreme
Weather**. `Mojave Nights.esp` is only one GMST (`iMasserSize`, moon size 80 %) — it
does not darken the sky or ambient. The installed Strip weather is vanilla
`NVTheStripWeather` (purple-blue sky, brightness 1.6). The reference's deep blue/black
sky and darker shadows are largely a *weather/content* difference, not only a renderer
difference.

---

## 8. Verdict: how close can this engine get?

**Reachable natively, with the changes above and further work:**

- Data-correct Target LUM, eye speed, emissive multiplier and Bright Scale/Clamp.
- Local light pools: data falloff exponent (done) plus, ideally, light shadows on a few
  key lights.
- Neon that glows without the inverse-Tony HDR spike (done) and a less aggressive bloom
  chain (done).
- AO, sun shadows, light shafts, water mirror, climate/weather transitions, LOD,
  moonlight, and POM on meshes that actually carry height maps.
- SSR on smooth metal/glass, if the material is marked.

**Not reachable with the current content without new work:**

- The reference's wet-road SSR: needs a wetness/roughness override and a mark on the
  road/terrain. Current road gloss 15 → no reflection.
- The reference's object POM on the Strip: Strip NIFs have no parallax flags and no `_p`
  maps; the installed Parallax Shaders Terrain is a DLL/shader package, not height-map
  content. Native POM works only on Rocks8K/NVMIM/MAC10/Chunky rubble-style meshes.
- The reference's deep, shadowed look: GLO's trait setters are inert; wiring them (or
  baking its INIs) is the next big lever. Light shadows are the other.
- The full NVR/ENB look: true GI/bounced light, ENB/NVR tonemapping and colour grading,
  wetness, screen-space contact shadows, and shader-loader packages are outside the
  native path. We have native substitutes for most *features*, but not for the matured
  look.

**Honest expectation after this fix:** the Gomorrah close-up should lose the flat
yellow/white card look, the bright pass should stop smearing neon over the whole
facade, and the mod key lights should fall into visibly smaller pools. It will still be
flatter and less shadowed than the reference until the GLO values, light shadows, a wet
road and Strip POM content land. The reference's sky and overall colour will also stay
different until its weather/Strip overhaul content is installed or its values are ported.
