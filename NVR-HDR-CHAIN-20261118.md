# NVR HDR-chain / DICE tonemap slice — 2026-11-18

> **Runtime fix, 2026-11-19 01:45.** The first native validation of the slice was white
> (`/tmp/strip-b-dice-native.png`, mean 251.5, 90.4 % ≥ 250). Root cause and fix below.
> Accepted 3024×1964 pair at the Tops gate: `/tmp/a9-tops-native.png` (A, mean 56.59,
> 0.71 % ≥ 250) and `/tmp/b9-native.png` (B, mean 49.94, **0.0 % ≥ 250**). B is the
> promoted candidate `nvforever.hdr` (md5 `513782f6…`); `NVF_TONEMAP=soft` remains the
> default, and `NVF_HDR_CHAIN=0` remains the fallback.

## Runtime root cause (white B)

The display-value lighting sum divides by the **physical** camera exposure
(`lights.rs`, `direct_light += … / view_bindings::view.exposure`), which is about
1/826. The HDR chain then ran Bevy's bloom on that **826× HDR target** before the
tonemapper. DICE also received the same pre-scaled value, while the fixed exposure
(`+9.96 EV`) and the post-tonemap image-space brightness (`×1.6`) were applied on top.
The result was a saturated white frame with no shader error. A (LDR) looked normal
because its soft clip operated after the tonemap, not on the 826× intermediate target.

The 1600×1000 isolation sweep after 00:30 is unreliable: every capture, including the
previously good `.hdr2` A configuration, is a 25,867-byte all-zero frame (mean 0, std 0)
even though `display-state.sh` says `awake`. Native 3024×1964 captures work (12 MB A,
10–12 MB B); the accepted statistics use those.

## Runtime fix

- DICE branch normalizes its input by `2^−color_grading.exposure` before the curve
  (`lights.rs:333-341`), undoing the physical-exposure and fixed-exposure scaling.
- A `pre_brightness` term (Night 8.0, Main 1.6) compensates the display-value/gamma
  mapping; tunable with `NVF_DICE_PRE_BRIGHTNESS` (`lights.rs:253,278,294`).
- DICE skips the post-tonemap image-space brightness (1.6) because that lift is folded
  into `pre_brightness` (`imagespace.rs:683`).
- The HDR Bevy bloom is disabled for DICE (`post.rs:122-127`); the LDR bloom runs after
  the tonemap instead (`graphics.rs:809-818`). This avoids blooming the 826× target.
- `NVF_HDR_CHAIN=0` still selects the old LDR chain; no default changed.

Measured native 3024×1964, Tops gate `(-160,3600,1150, heading 0, pitch 0, hour 21)`:

| run | mean luminance | std | ≥250 | ≥240 | max |
|---|---:|---:|---:|---:|---:|
| A `soft`, chain 0 | 56.59 | 43.06 | 0.71 % | 1.63 % | 252 |
| B `dice`, chain 1 | 49.94 | 33.96 | **0.00 %** | **0.00 %** | 229 |

The older white B measured mean 251.54, 90.4 % ≥250. The Gomorrah camera
`(-1169,6512,1150, heading 283)` is not a valid DICE discriminator: **A itself** is pale
there (mean 201.8, 29.26 % ≥250); B is mean 202.6, 0.0 % ≥250. Use the Tops-gate pair.

Cumulative diff against `~/nvf-clean`: **+501 / −73 across 10 files**.

Read before starting: `NVR-PARITY.md` P0, effect 35, and the "one structural fact"
section. The preset under calibration is the Hikikomori NVR preset (Nexus 93406),
`NVRPresets/TheStrip.ini`; license note at the end. No game was launched: `/tmp/nvf-game.lock`
was present and the native profiler's instance was running. The screenshot step is left
to the owner.

## What changed, in one paragraph

The enhanced chain now has a **linear-HDR path** behind `NVF_HDR_CHAIN=1` (implied by
`NVF_TONEMAP=dice`): SSAO, SSR, Bevy's HDR mip-chain bloom and the sun shafts run before
the tonemapper; the tonemapper is a clean-room **DICE mode 10** branch with the
`TheStrip.ini` Night values by default; the image-space grade and a NVR-like
brightness/contrast/saturation ImageAdjust run after it. The old LDR order, soft clip,
bright pass and display-value lighting are still the default and are selected with
`NVF_HDR_CHAIN=0` / `NVF_TONEMAP=soft`. Dynamic eye adaptation is replaced by a fixed
exposure when DICE is on, matching the preset's `[Shaders.Exposure.Status] Enabled=false`.

Cumulative diff against `~/nvf-clean` (not just this slice; includes the earlier hot-light,
attenuation and bloom fixes): **+489 / −72 across 10 files**. A release binary was built
and copied to `/Users/dora/Games/NVForever-native/nvforever.hdr`
(md5 `289342f3af5a1e8e84a78c2794cea116`).

## 1. Why our night is overbright against this preset

The preset does **not** chase the scene with eye adaptation. `[Shaders.Exposure.Status]
Enabled = false`; night uses a fixed `Exposure = 1.0`. Its tonemapper is DICE mode 10 with
`TonemapBrightness 0.7`, `TonemapContrast 0.7`, `WhitePoint 1.0`, `Linearization 1.9`,
`Gamma 2.2`. DICE's shoulder maps a 1.0 linear luminance to about 0.56 before the display
gamma; it never leaves a 1.0 surface at white.

Our old chain did the opposite:

- `eye_adapt.rs` brightens only (`lift > 0`, up to +5 EV, target 4.0 at the Strip). The
  lit surfaces then divide by `view.exposure` while emissive/sky do not, so the response
  is not global.
- `GAME_CLIP` hard-clips the HDR value to 1 *before* the image-space grade; the Strip's
  `NVTheStripNightIS` then multiplies by 1.6 after it. A 0.7 surface becomes 1.12 and
  clips.
- `hot_light` was inverse-Tony under a clip tonemapper, turning neon 0.95 into ~18; that
  is fixed separately (earlier slice).
- The LDR PostEffects bloom (0.82/0.9) and the 2.0 HDR bright pass added more white on
  already-LDR values.

The preset's expected night is therefore: fixed exposure, DICE shoulder, one HDR bloom,
grade after the tonemap. That is what the flag now provides.

## 2. DICE mode 10 (clean-room)

The curve is implemented from the published DICE range-compression formula; the NVR HLSL
was read for behaviour only and no shader text, constant-buffer layout or code is copied.

`engine/nvforever/src/lights.rs:298-326` (WGSL helper inserted before Bevy's
`tone_mapping`):

- `luma = dot(c, (0.2126, 0.7152, 0.0722))`
- `max_out = WhitePoint / max(TonemapBrightness, 1e-4)`
- `start = Shoulder × 0.01 × max_out`
- below `start` the luminance is linear; above it
  `start + (max_out - start) × (1 − exp(−x × contrast))`
- the colour is scaled by `compressed / luma`.

`engine/nvforever/src/lights.rs:328-341` is the branch, and `:472-501` selects it:

- `pow(color, Linearization)`
- luminance-preserving saturation
- × Exposure
- DICE
- optional `pow(1/Gamma)`

The engine defaults keep **Linearization = 1.0 and Gamma = 1.0**, because this renderer's
display-value lighting sum already outputs linear values (sum^2.2) and the image-space
pass does the sRGB conversion. Applying NVR's 1.9/2.2 as well would double-transform the
picture. Both literal preset values are available with
`NVF_DICE_LINEARIZATION=1.9` and `NVF_DICE_GAMMA=2.2` for the exact NVR-order A/B.

`DiceSettings` (`lights.rs:235-294`):

| profile | Exposure | Contrast | Brightness | White | Shoulder | Saturation |
|---|---:|---:|---:|---:|---:|---:|
| TheStrip Night (default) | 1.00 | 0.700 | 0.700 | 1.00 | 1.0 | 1.00 |
| TheStrip Main | 4.09 | 0.475 | 0.700 | 0.80 | 1.0 | 0.95 |

Literal preset gamma/linearization are 2.2/1.9 (Night) and 1.321/1.25 (Main); see above.
`NVF_DICE_PROFILE=main|night` selects the profile at startup. **Not yet dynamic**: NVR
switches Main/Night per weather; our shader constants are patched once. This is a known
gap for the first A/B, which is night.

## 3. Fixed exposure

`engine/nvforever/src/eye_adapt.rs:185-190` builds a constant compensation curve; `:220-237`
uses it when `lights::dice_mode()`:

- `fixed_exposure_log2()` (`lights.rs:388-392`) is `−log2(Exposure::default().exposure())`,
  so Bevy's physical exposure cancels exactly once and the display-value sum reaches DICE
  unchanged.
- The `AutoExposure` component still exists, but every metered average returns the same
  exposure; its speed is set to the instant value. The log becomes
  `eye adaptation: fixed exposure 9.96 EV (NVR DICE night; dynamic adaptation off)`.
- `NVF_DICE_EXPOSURE` is the preset's additional multiplier (Night 1.0, Main 4.09).

## 4. Chain order implemented

`NVF_HDR_CHAIN=1` or `NVF_TONEMAP=dice`:

| stage | ours | file |
|---|---|---|
| scene | HDR target, unconditional | `graphics.rs:817-827` |
| SSR | before bloom/tonemap | `ssr.rs:147-157` |
| SSAO | before bloom/tonemap, half-res | `ssao.rs:115-126` |
| bloom | Bevy's HDR 6-level mip chain, intensity 0.70 night / 0.04 main | `post.rs:118-125`, `:245-249` |
| god rays | after bloom, before tonemap | `shafts.rs:78-88` |
| tonemap | DICE mode 10 | `lights.rs:328-341` |
| grade | image-space grade + NVR-like ImageAdjust | `imagespace.rs:685`, `imagespace.wesl:142-164` |
| AA | TAA/FXAA/SMAA still after tonemap, before the final grade (not the exact NVR order) | `taa.rs:98-100`, `imagespace.rs:300` |

Deviations that matter for the first A/B:

- **SSAO** is linear now, but still half-res 12-spiral without NVR's luminance threshold or
  fog-colour tint. The combine math is unchanged.
- **Bloom** is Bevy's 6-level, 13/9-tap mip chain, not NVR's configurable 6-down/5-up
  `Passes` and per-pass `Blending`; intensity is the preset's `Strength × Blending`
  (Night 5.0 × 0.14 = 0.70, Main 0.4 × 0.1 = 0.04). This is the closest existing HDR
  mip chain, not a byte-exact NVR bloom.
- **God rays** moved into linear but still use the single source ladder; NVR's sky/light
  mask split and 3 density passes are not implemented.
- **AA order** is not NVR's. SMAA remains the owner's required AA and is not disabled for
  the Performance preset. TAA runs after the tonemap; to avoid a schedule cycle the
  grade is still after it. Moving AA after the grade is a separate pass-order change.
- **ImageAdjust** is a brightness/contrast/saturation blend with NVR Night
  `0.97 / 1.4 / 1.15 / strength 0.3`; NVR's darks/lights per-channel split is not modelled.
  Override with `NVF_IMAGE_ADJUST=brightness,contrast,saturation,strength`.
- **SkyMultiplier 0.7**, `ToneMappingColor`, `HighlightSaturation`, `WeatherContrast` and
  per-weather transitions are not applied in the DICE branch. The sky path is separate.
- **POM `HeightMapScale 1.0`** is not our `parallax_depth_scale` (ours is 0.03 × stored
  scale, `parallax.rs:45-64`); the NVR number is in NVR units and cannot be copied
  directly. `Specular Glossiness=32 / Strength=0.2` is not a separate control in our
  materials.

## 5. Flags and defaults

| flag | effect |
|---|---|
| `NVF_TONEMAP=dice` | DICE mode 10; implies `NVF_HDR_CHAIN=1`; fixed exposure |
| `NVF_HDR_CHAIN=1` / `0` | force HDR reorder / old LDR order |
| `NVF_DICE_PROFILE=night|main` | TheStrip Night (default) or Main values |
| `NVF_DICE_EXPOSURE`, `_LINEARIZATION`, `_SATURATION`, `_GAMMA`, `_CONTRAST`, `_BRIGHTNESS`, `_WHITE`, `_SHOULDER` | value overrides |
| `NVF_IMAGE_ADJUST=b,c,s,strength` | Night ImageAdjust override |
| `NVF_BLOOM_THRESHOLD`, `NVF_BLOOM_INTENSITY`, `NVF_BRIGHT_PASS_MAX` | old LDR bloom/bright-pass tunables; not used by the HDR chain's Bevy bloom |

`NVF_TONEMAP=soft` / `clip` / `tony` and `NVF_HDR_CHAIN=0` keep the previous chain.

## 6. A/B at the verified Strip view

The running profiler's verified camera is the Tops/Strip view, not the gate-facing
`TheStripWorldNew --cell 0,0` default:

```sh
cd /Users/dora/Games/NVForever-native
COMMON=(--world TheStripWorldNew --cell StripTops --pos 400,4550,1150 \
        --heading 270 --pitch 0 --hour 21 --graphics enhanced --sun-shadows=quality)

# A: previous LDR chain + earlier fixes (same binary, HDR chain off)
NVF_BIN=$PWD/nvforever.hdr NVF_TONEMAP=soft NVF_HDR_CHAIN=0 \
  NVF_SHOT_SIZE=1600x1000 ./shot.sh /tmp/strip-a-ldr.png "${COMMON[@]}"

# B: linear HDR chain + DICE Night
NVF_BIN=$PWD/nvforever.hdr NVF_TONEMAP=dice NVF_HDR_CHAIN=1 \
  NVF_DICE_PROFILE=night NVF_SHOT_SIZE=1600x1000 \
  ./shot.sh /tmp/strip-b-hdr-dice.png "${COMMON[@]}"

# Optional literal-NVR-order control (2.2/1.9 applied inside DICE)
NVF_BIN=$PWD/nvforever.hdr NVF_TONEMAP=dice NVF_HDR_CHAIN=1 \
  NVF_DICE_PROFILE=night NVF_DICE_GAMMA=2.2 NVF_DICE_LINEARIZATION=1.9 \
  NVF_SHOT_SIZE=1600x1000 ./shot.sh /tmp/strip-c-literal.png "${COMMON[@]}"
```

Expected: A still has clipped white facades/neon and a flat yellow halo; B should roll
neon cores off instead of clipping, keep facade texture in the highlights, show a wider
mip-chain glow, and darken the shadows because more of the picture is compressed by DICE
rather than multiplied by the post-tonemap 1.6. C should be darker in the midtones if our
linear-buffer adaptation is right.

The log lines to check: `lights: NVF_TONEMAP=dice, DICE night tonemap ...`,
`eye adaptation: fixed exposure 9.96 EV ...`, and no `light glow: bright pass` in the HDR
chain (the old bright pass component is not inserted).

## 7. Build / test state

- `cargo check -p nvforever` and `cargo build --release -p nvforever` succeeded on the
  mini. The release binary is `nvforever.hdr` (above).
- A `cargo test --no-run` attempt hit a rustc ICE after filling the mini's disk; the
  debug target (15 GB) was removed and the disk is back to 16 GB free. No game was
  launched; `/tmp/nvf-game.lock` was present throughout. The DICE WGSL patch is therefore
  **compile-checked in Rust but not shader-validated at runtime**; the first screenshot
  run is the shader validation.

## 8. Licence

NVR is GPL-3.0-or-later. This slice reimplements the DICE curve from the published
formula and reads NVR only for behaviour/parameter semantics; no NVR HLSL, shader text,
constant-buffer layout or code is copied. The Hikikomori preset values are data and should
be credited to the preset author (Hikikomori / Nexus 93406) in the modlist/credits.
