# Framework and extender coverage

This file records what NVForever implements of the script-extender catalogue and where the
semantics come from. A handler here means a callable path through `crate::nvse::call`, not a
native DLL: the functions are engine code.

## SUP HudBar and CacheUI (2026-11-17)

### How the coverage number is counted

`schemas/script/functions.json` has **3,065** rows with `family: "extender"`. They are not
3,065 distinct commands:

| Rows | What they are |
|---|---|
| 3,017 | unique, callable extender names |
| 29 | duplicate rows (one name under two origins/plugins) |
| 8 | grammar statements (`let`, `while`, `loop`, `foreach`, `Break`, `Continue`, `eval`, `search`) |
| 7 | PP text labels, not commands (`AttachedModel:`, `Description:`, `Health:`, `InventoryImage:`, `Template:`, `Value:`, `Weight:`) |
| 4 | names no installed extender registers (`GetFOSEVersion`, `GetFOSERevision`, `GetFOSEBeta`, `GetMessageDisplayTime`) |

The census (`crates/fnv-game/tests/synthetic.rs`, `extender_census_scan`) compiles and calls
every unique callable name and listens for the VM's "not built yet" event. The stated
starting point of 2,923 / 3,064 could not be reproduced on this tree and is kept only as the
inherited figure. Measured here:

- **before this session:** 3,015 / 3,017 unique callable extender names (2 unbuilt:
  `HudBarGetPos`, `HudBarSetForceHide`; the census also reported `SetStringSetting` and
  `EvaluateString`, explained below),
- **after this session:** **3,017 / 3,017** — every unique callable extender name reaches a
  handler.

Of the 3,065 rows, the only ones not reaching a handler are the 4 names the original never
registers. `SetStringSetting` had an extender row (LU) whose console row existed but whose
name was not dispatched; it now reaches the console setter. `EvaluateString` was already
built; its census probe passed the text `"a"`, which the function itself compiled and ran,
producing a false "not built" for the text. The probe now passes `"1"`.

### SUP HUD bars — 37 of 37 names

Code: `crates/fnv-game/src/ui_hudbar.rs` (bars, conditions, fades, debug output, geometry),
`crates/fnv-game/src/nvse_sup7.rs` (the script-variable and UDF value sources),
`docs/spec-notes/hud-bars.md` and `docs/spec-notes/ext-sup7.md` §3. Tiles are injected into
`HUDMainMenu` as one rect with `Meter`, `Frame`, `Text` and `ImageEx` children.

The family had 35 handlers before this session; the two gaps were the two names with no wiki
page. They are now implemented conservatively:

- **`HudBarSetForceHide`** `bar hide name` (catalogue arguments `bar:int hide:int
  name:string`; observed call `0 0 "a"` answered -1 in the original). **Hypothesis:** the
  name is the first string argument and the switch the second; the answer is 1 when a bar of
  that name exists, -1 otherwise (which explains the observed -1). Force-hidden is an
  instant veto that wins over `HudBarShowBar` and every trait, `HudBarGetVisible` answers
  -1 while it holds (0 when `HudBarShowBar` itself is 0), and clearing it restores the
  ordinary conditions at once. No fade runs either way. Session state only.
  Source: `docs/spec-notes/ext-unlisted-rest.md` §8 for the observed answer; no wiki page
  exists, so the rest is marked `[hypothesis]`.
- **`HudBarGetPos`** — no argument pattern compiled in the original in any form and its
  answer was 0 [observed: `docs/spec-notes/ext-unlisted-rest.md` §8]. NVForever answers 0
  for every shape and logs once that the shape is unknown (`Bars::unknown_noted`); it does
  not invent output variables. Marked `[hypothesis]` in `docs/spec-notes/hud-bars.md` §4a.

The other 35 were already built and are cited per function in `ui_hudbar.rs` and
`docs/spec-notes/hud-bars.md`: create/destroy/exists/get-all, traits, values (float, max,
percentage, script variable, UDF), text and formatting, element look (alpha, colour, depth,
indent, position, rotation, size, size-alt, system colour, texture, zoom, visibility),
auto-position, show/hide, debug dumps and element UI paths. The semantics are the GECK wiki
pages named on each function [documented]; the open points (defaults, trait 0's duplicated
"1", how conditions combine, fade shape) are listed with `[hypothesis]`/`[design]` in
`docs/spec-notes/hud-bars.md` §§2-3.

### CacheUI — 35 of 35 names

Code: `crates/fnv-game/src/ui_cache.rs`, semantics cited per function from the CacheUI plugin
pages in the GECK wiki export. The 35 rows are 15 `CacheUI…` functions with an `…Alt` twin
(30) plus the 5 `CUI…Queue…` functions.

- **Indexed cache:** `CacheUI`/`CacheUIAlt` (per mod, or a named key), `CacheUIFloat`,
  `CacheUIString`, `CacheUIModFloat`, `CacheUIGetFloat`, `CacheUIGetString`,
  `CacheUIRange`, `CacheUIRangeMod`, `CacheUIErase`, `CacheUIDump`, and the `Alt` forms of
  each. The `Alt` form takes the cache key first; the plain form uses the calling plugin's
  cache [documented: CacheUIAlt, "use key rather then modindex"; CacheUI, "Each mod use
  their own Cache"]. Entries survive until the tree is rebuilt [documented: "Cache will be
  flushed on gamereload"] and a stale tile is dropped on read [documented: menu unload].
- **Over time:** `CacheUIGradual`, `CacheUIGradualDelay`, `CacheUIRangeGradual`,
  `CacheUIRangeGradualDelay`, `CacheUIStringReveal` and their `Alt` forms share the
  gradient engine in `ui_gradients.rs` with `SetUIFloatGradual`/`SetUIStringReveal`;
  `CacheUIGradualDelay`'s delay, replacement flags and watch trait are [documented].
- **Queues:** `CUICreateQueue`, `CUIGetQueue`, `CUIGetQueueSize`, `CUIQueueCycle`,
  `CUIQueueFloat`. Cycle direction and duplicate/forced add/remove rules are [documented:
  CUIQueueCycle's example, CUIQueueFloat's page]; the per-mod ownership of queues is
  `[hypothesis]` (each mod's cache is its own; no page says queues differ).

No CacheUI function was missing before this session; the session added an exhaustive test of
the `Alt` forms and their shared key (see below).

### Tests

All headless; no game data.

| Test | What it covers |
|---|---|
| `ui_hudbar::tests::force_hide_is_an_instant_veto` | force-hide is instant, wins over conditions, clears back to them |
| `ui_hudbar::tests::{each_condition_hides_by_its_value, conditions_combine_as_vetoes, presence_fades_by_the_timers_and_turns_back_smoothly, a_gradual_change_moves_the_bar_without_jumps, shown_again_after_an_instant_veto_is_instant}` | the traits, defaults, out-of-range values, fade math |
| `ui_more::hud_bar_force_hide_overrides_show_and_conditions_and_get_pos_answers_zero` | both new names through the dispatch: -1 for a missing bar, both argument orders, `HudBarGetVisible`, one-time GetPos note |
| `ui_more::hud_bars_made_of_tiles_in_the_hud` | create/exists/path/show, every element setter, text formats, bar types, per-mod ownership |
| `ui_more::hud_bar_element_setters_sanitize_non_finite_values` | NaN/±inf and out-of-range values in every numeric setter |
| `ui_more::{hud_bar_conditions_follow_the_players_state, hud_bar_item_condition_follows_equipment, hud_bars_vanish_and_appear_gradually, hud_bars_are_made_again_in_a_rebuilt_tree}` | conditions, item/form-list, fades, reload |
| `sup7::{bars_take_values_from_a_variable_and_a_function, a_hidden_bar_is_not_read_and_a_failing_source_keeps_its_value}` | the two bound-value sources and hidden-bar rule |
| `ui_more::cache_ui_alt_forms_share_one_keyed_cache` | every `Alt` form, case-insensitive keys, ranges, gradual/delay/reveal, dump/erase, missing-key defaults |
| `ui_more::{cache_ui_by_index_per_mod_and_by_key, cache_ui_gradual_delay_lock_and_reveal, cache_ui_ranges_visit_only_the_cached_indices, cache_ui_queues}` | the existing per-mod, gradient, range and queue coverage |
| `small_libs::cacheui_anh_and_the_small_plugins` | CacheUI clocks over changing frame lengths |
| `synthetic::extender_catalogue_resolves_or_is_allow_listed` | every unique callable extender name resolves; the only exception list is the 4 never-registered names |

Verified on 2026-11-17 (debug `cargo test`, headless):

```
cargo test -p fnv-game --lib ui_hudbar                  6 passed
cargo test -p fnv-game --test integration ui_more::     32 passed
cargo test -p fnv-game --test synthetic                 156 passed, 1 ignored
```

The census itself (`--ignored extender_census`) now prints `tried: 3017 unbuilt: 0`.

### Deliberately not implemented

- **`HudBarGetPos` semantics:** unknown (no page, no argument pattern compiled in the
  original). The call is accepted, answers 0 as the original did, and is logged once; no
  guessed output variables. `[hypothesis]`.
- **`HudBarSetForceHide` argument order:** the catalogue's order and the name-first order
  both work; which one the original used is unknown. The found/not-found return is
  `[hypothesis]` fitted to the one observed -1.
- **The 4 never-registered names** (`GetFOSEVersion`, `GetFOSERevision`, `GetFOSEBeta`,
  `GetMessageDisplayTime`): the original extenders do not register them, so a script call
  cannot reach a handler; they stay out of the count by design.
- **The 7 PP text labels and 8 grammar statements:** catalogue artefacts, not callable
  commands.
- **The 29 duplicate rows:** the same names as handled rows under another origin; the
  unique-name census counts each once.
- Texture sizes read from DDS files for `HudBarSetTexture`'s `calculateSize` remain unbuilt
  (`docs/spec-notes/hud-bars.md`, module docs), as do tile rotation drawing (the renderer
  turns no tile yet). These do not affect handler coverage: the calls are accepted and keep
  their state.
