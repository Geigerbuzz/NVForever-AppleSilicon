# DLL coverage — frameworks rebuilt natively

This file records what each mod-facing framework's DLL was doing for the installed load
order, what NVForever builds itself, and where the rest is. `DLL-COVERAGE.md` did not
exist in this checkout; this section is the first, as asked by the task that added the
transitions, LOD and climate work. Further sections may be appended below it.

Tags are the project's: `[documented]` (page, file or changelog cited), `[observed]`
(the data or a run), `[hypothesis]` (a reasoned guess, never presented as documented).

## Transitions, LOD and climate — implemented (2026-11-17)

### Better Transitions — NVSE (Nexus 92876, WallSoGB)

**Function names the catalogue registers:** none. `schemas/script/functions.json` has no
`BetterTransitions` origin and the mod page's changelog names no command: what it exposes
is two GameSettings and an INI `[documented: Nexus 92876 changelog, versions 1.1, 1.20,
1.21; read 2026-11-17]`.

- `fDoorFadeToBlackFadeSeconds`: the fade's length; default 0.2 s `[documented: version
  1.1]`.
- `fFastTravelFadeToBlackFadeSeconds`: the fast-travel fade `[documented: version 1.21]`;
  its default is not stated, so 0.2 s is `[hypothesis: the same fade as the door's]`.
- `bDisableDoorAnimations` `[hypothesis: the page's "INI setting to disable door
  animations", version 1.20; the key's spelling is not documented]`.

**Behaviour wired**

- `fnv_game::ext_frameworks` reads the INI (candidates
  `NVSE\Plugins\BetterTransitions.ini`, then `Config\…` `[hypothesis: the plugin's usual
  locations; the installed overlay does not contain this mod]`), registers both fades as
  GameSettings in the world (so `GetNumericGameSetting` / `SetNumericGameSetting` see
  them), and exposes `Game::framework_door_fade` / `framework_fast_travel_fade`.
- `nvf_play::loading` now has a real screen fade: `TravelKind` (door, fast travel, script),
  the `ScreenFade` resource, and a black UI node above the world (`ScreenFadeRoot`,
  `GlobalZIndex(210)`). A travel holds the game, raises black over the setting's seconds,
  puts the loading screen up under it, and fades the new place in over the same time. A
  script's MoveTo is `TravelKind::Script` and does not fade, matching the mod's "door and
  fast travel transitions" `[documented: the mod page's summary]`. The fade curve and its
  flat ends are `fnv_game::ext_frameworks::fade_alpha`.
- `nvforever::framework_settings` copies the values from the game to `ScreenFade` every
  frame, so a script's `SetNumericGameSetting` takes effect on the next frame.
- Not wired: `bDisableDoorAnimations`. The engine's own door animation (`nvf-play::doors`,
  `fnv_play::phys::DoorTiming`) is not the plugin's "doors animate on activation" path; the
  switch is parsed and logged, not applied. `[hypothesis: the plugin's animations are a
  different feature from the engine's keyframed doors; treating the switch as an engine
  door-animation gate would be a semantic invention.]`

**Tests:** 4 in `fnv_game::ext_frameworks` (documented keys, malformed values and clamps,
candidate precedence, fade curve and weather scale) and 3 in
`crates/fnv-game/tests/frameworks.rs` (registered GameSettings and a script change,
GetOutgoingWeather, transition multiplier). The engine-side `ScreenFade` is exercised by
the existing `nvf-play` loading tests with the default 0 s, which keeps them unchanged; a
dedicated visible-fade capture is still missing (see below).

### LOD Fixes and Improvements — NVSE (Nexus 84171, WallSoGB)

**Function names the catalogue registers:** none. This is a patch plugin, not a command
library; the Nexus page and its changelog name settings, no functions `[documented:
Nexus 84171, read 2026-11-17]`.

**Behaviour wired**

- `uiSpecularShine` (the page's example 65) `[documented: version 1.3.0 changelog and an
  INI post quoting the key, 2026-11-17]` is read by `fnv_game::ext_frameworks` and applied
  to Object LOD materials in `nvforever::lod::spawn_block`: the exponent becomes Bevy's
  perceptual roughness through `perceptual_roughness` = sqrt(2 / (n + 2))
  `[hypothesis: the common Blinn-Phong-to-GGX conversion]`.
- `[TerrainManager] fBlockLoadDistance`, `fBlockLoadDistanceLow`, `fSplitDistanceMult` and
  `fTreeLoadDistance` are read when a mod's INI carries them and applied to
  `nvforever::lod::LodSettings` by `nvforever::framework_settings`. The engine's LOD
  distance lives in `nvforever::lod::LodSettings` (`far`, `near`, `split`, `trees`),
  filled from `--lod-*` in `main::lod_settings`; its defaults are the owner's
  `FalloutPrefs.ini` "Very High" values `[observed: `lod.rs` module notes]`. There is no
  LOD-distance key in the LOD Fixes INI that this project can cite; a mod that ships the
  game's `[TerrainManager]` keys is honoured rather than ignored.
- The INI's other keys (the "always render Object LOD specular" switch and the immediate
  LOD updates switch, both named only in the changelog) are kept in `Lod::unknown` and
  logged once; they are not guessed. The engine has no specular-fade distance gate, so the
  always-specular switch would be a no-op even if its key were known `[hypothesis: the
  engine's LOD materials are drawn with specular whenever their normal map has the mask]`.
- The plugin's main "more than one geometry in a LOD block" fix is native: the engine's
  `spawn_block` draws every shape of an object block `[observed: `lod.rs`, `spawn_block`]`.
  The mod's other fixes (animated LOD, imposter updates, water LOD multibounds) are not
  this task; no script function exposes them.

**Tests:** 4 in `fnv_game::ext_frameworks` cover the key reading, the distance keys, bad
values/clamps and the first-file rule; `perceptual_roughness` is asserted to be bounded,
monotonic and 1 at exponent 0.

### Climate Control NVSE (Nexus 77205, doodlum/Demorome) and Longer Weather Transitions

**Function names the catalogue registers:** `GetOutgoingWeather` only
`[documented: `schemas/script/functions.json`, origin `ClimateControl`; the mod page:
"Adds GetOutgoingWeather command for scripts"]`. It was already dispatched in
`fnv_game::nvse_small`; it now has a headless test (previous weather after a change, 0
before any, unchanged when the same weather is reported again).

**Behaviour wired**

- `fTransitionMultiplier` (the optional file's factor 20) `[hypothesis: the optional mod's
  documented "by a factor of 20"; its key name is not documented; `fWeatherTransitionMultiplier`
  and `iWeatherTransitionMultiplier` are accepted as the same value]` is read and put on
  `nvforever::sky::SkyState::transition_scale` by `nvforever::framework_settings`.
  `SkyState::advance_fade` multiplies the WTHR Trans Delta by it through
  `fnv_game::ext_frameworks::scaled_transition_seconds`, so a 30 s weather fade becomes
  600 s at 20 `[documented: WTHR Trans Delta → `Weather::transition_seconds`]`.
- The plugin's interior-weather fix is native by construction: `SkyState::follow_climate`
  is not gated on being outdoors, and the sky keeps following the climate while an
  interior's lighting replaces the sky `[observed: `sky.rs` `follow_climate` and
  `set_interior`]`. No switch is invented for it.
- The mod's own INI has no documented key beyond the optional mod's multiplier; unknown
  keys are kept in `Climate::unknown` and logged once.

**Tests:** the same 4 + 3 tests as above, including `GetOutgoingWeather` and the
multiplier arithmetic.

### Still missing, and why

- **A capture of the visible fade.** The engine change is in `nvf-play::loading` and
  compiles with the engine (`cargo check -p nvf-play --lib` and `cargo check -p
  nvforever --bin nvforever`), but no release build or visible capture was run: the owner
  asked this session to stop release builds. The curve and the travel decisions are
  tested headlessly; a smoke scenario that logs "the picture fades to black over 0.20 s"
  and a frame capture would close it.
- **`bDisableDoorAnimations`.** Its key is not documented; the engine's door animation is
  not the plugin's animation path.
- **LOD Fixes' "always specular" and "immediate LOD updates" switches.** Their key names
  are not documented in anything readable here, and the engine has no specular-fade gate
  and updates LOD when the camera changes cells rather than every frame. Kept and logged,
  not invented.
- **The climate fade in a headless run.** `SkyState` is in `nvforever`, whose tests were
  not run this session; the multiplier function `advance_fade` calls is tested in
  `fnv-game`.
