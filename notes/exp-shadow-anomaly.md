# The `--sun-shadows=performance` "2.5× slower" anomaly

Repo (read-only): `/private/var/folders/mg/54vz87ks091fqd0gz99zxnzh0000gn/T/opencode/nvf`
Machine: Mac14,9 (M2 Pro, 10 cores, 16 GB, ProMotion 120 Hz), macOS 27.0.1, Metal.
Nothing was built or launched for this report. All numbers are either read out of the source,
out of the run logs on disk, or out of the two earlier reports (`exp-degradation.md`,
`exp-quality-budget.md`). Every claim is tagged **[V]** verified from a file on disk,
**[I]** inference, or **[H]** hypothesis with the falsifier named.

---

## 0. Verdict in one page

1. **The 21.2 ms "performance" sample is not a measurement of the mode.** It is a
   **single, non-interleaved, wall-clock** sample whose mean is 47.2 Hz — 0.36 ms off the 48 Hz
   rung of the display's grid — taken at 02:50:56. The 8.02–8.20 ms it is compared against was
   taken **nine minutes later**, and those means are *below* the 120 Hz interval (8.333 ms),
   which proves that those runs were present-uncapped (uncomposited layer) while the 21.2 run
   was not. Comparing them is comparing a work figure with a display-wait figure. **[V]**
2. **Quality mode on this very machine, same cell / resolution / cascade count / casters
   `[17, 162, 920]`, measured 21.5–24.9 ms in the 03:12–03:14 window.** The anomaly number
   (21.19–21.22) is *inside* the range that Quality mode itself produces with no config change
   (§3.2). **[V]**
3. **The mode cannot be 2.5× slower, and the proof is arithmetic, not statistical.** The whole
   sun-shadow system costs **1.7 ms of an 8.1 ms frame** at 1280×800 on this GPU
   (`exp-quality-budget.md` §0.3), and the *entire* difference between the two layouts is one
   shadow view and its cadence. The project's own best measurement of that difference, on an
   RTX 4070 at 1280×800 (frame-rate-audit.md:1114-1136), is **5.12 ms (Performance) vs 5.42 ms
   (Quality)** — 0.30 ms, i.e. Performance is *cheaper*. For the mode to cost 13 ms more it
   would need ~7× Quality's shadow work, and it draws **1.0 depth passes and 445 caster draws
   a frame against Quality's 1.75 passes and 328 draws** (§2). **[V]**
4. **But the mode's advantage is much smaller than the code and the docs claim, and the
   staggered schedule (#2063) is why.** Before #2063, Performance's advantage was 0.66 ms;
   after it, 0.30 ms — because the stagger changed *Quality only*, leaving Performance drawing
   its far cascade (874 of its 891 casters) twice as often as Quality draws its far cascade.
   The preset arithmetic in `exp-quality-budget.md` §5.1 credits "Quality → Performance" with
   −0.9 ms; the project's own measurement says −0.30 ms. **[V]**
5. **No Metal-specific hazard exists in the held-map path.** No readback, no copy, no
   different format, no per-frame clear of held maps, no full-size rebind. The one per-map cost
   (a 16.8 MB `LoadOp::Clear` at `light.rs:2003-2009`) happens **fewer** times in Performance.
   **[V]**
6. **What the hold does *not* save, which is worth knowing before trusting any future "held
   maps are cheaper" claim:** the CPU-side per-cascade work still runs every frame for held
   cascades (`check_dir_light_mesh_visibility`, `queue_shadows`, `prepare_for_new_frame`,
   `sun_casters_over_slice`). The hold is a GPU-side saving only (`§1.4`). **[V]**

**Verdict: measurement artefact, with a real but small inversion of *magnitude* underneath it.**
Confidence high on "not 2.5×"; *not* established that Performance is a net win on this Mac —
that is what §4 measures. The falsifier of my own conclusion is explicit in §4.4.

---

## 1. What `--sun-shadows=performance` does, in the order I would suspect it

`SunShadows::Performance` — the enum is `shadow_rate::SunShadowMode`, `main.rs:347-355` — is
four changes plus one inherited one. In suspicion order:

### 1.1 The far cascade is drawn **twice as often** as Quality draws its own (§2 has the maths)

`shadow_rate.rs:172-181`:

```rust
pub const PERFORMANCE_SCHEDULE: [(u32, u32); 2] = [(2, 0), (2, 0)];   // both, every other frame
pub const STAGGERED_SCHEDULE:   [(u32, u32); 3] = [(1, 0), (2, 1), (4, 2)]; // Quality
```

`held_mask` (`:185-190`) turns a schedule into a bitmask of *held* cascades; `hold_cascades`
(`:215-274`) writes it to `HoldDirectionalShadowMaps` and hands the lights the cascades of the
frame that drew the maps. Per 4 frames:

| | drawn cascades | depth passes / frame | casters / frame |
|---|---|---|---|
| Quality (3 cascades, staggered) | 1, 2, 2, 2 | **1.75** | 17·1 + 162·½ + 920·¼ = **328** |
| Performance (2 cascades, together) | 2, 0, 2, 0 | **1.00** | (17 + 874)·½ = **445** |

Caster counts are the measured `shadow casters per cascade` lines (`[17, 162, 920]` at
Goodsprings in the 03:13 logs; `[17, 874]` for Performance from `exp-quality-budget.md` §4.4,
recorded **[L]** there). So Performance trades **−0.75 passes** for **+117 caster draws** per
frame. Which term wins is the whole question, and the tree already answers it on Windows:
`frame-rate-audit.md:1114-1136` measured Performance 5.12 ms against staggered Quality
5.42 — Performance still wins by 0.30, but it won by **0.66 before the stagger existed**. The
stagger ate half the mode's margin because Performance's far map covers the union of Quality's
middle and far cascades (§2.2) and kept a 2-frame cadence.

**This is the only real, code-level candidate for "the cheaper mode is slower", and it is worth
at most ~0.7 ms, not 13. [V]**

### 1.2 The frame pattern becomes bursty: one frame with two shadow passes, the next with none

`PERFORMANCE_SCHEDULE` holds *both* cascades on the same frames, so alternate frames do **no
shadow work at all**. Quality never has such a frame (its near cascade is drawn every frame).
A bursty workload is the one mechanism that can change *wall* time without changing *work*,
because it changes what the display does with the frame stream (Adaptive-Sync picks a cadence
from the presented content, and `frame_pace::apply_vsync` never applies its `Off` —
`exp-degradation.md` §3.6). **This is not extra work; it is a reason to distrust wall clock,
and §4's instrument is built to remove it. [H]**

### 1.3 The mode is invisible in the log — which is why this anomaly cannot be settled from logs

`set_performance` (`:100-123`) is the only place that logs the mode, and at start-up it is
**not called**: `main.rs:1195-1198` writes `sky_state.shadow_cascades = PERFORMANCE_CASCADES`
directly and `ShadowRatePlugin::build` inserts `PerformanceShadows(true)` directly
(`:284-285`). No surviving log contains `sun shadows: performance …` (`grep` over
`~/Library/Application Support/NVForever/logs` and `/tmp/*.log`). Every log from today says
`in 3 cascades` — **there is no Performance-mode log left on this machine at all**. The single
21.19/21.22 sample survives only as a quote in `exp-quality-budget.md` §6.7, taken from a log
the rotation deleted. **[V]**

### 1.4 What the hold does *not* save (a real finding, and a caution for anyone measuring it)

The vendored patch consults the hold in exactly two places: `per_view_shadow_pass`
(`bevy_pbr/src/render/light.rs:3031-3037`, skips the pass) and
`gather_shadow_cascades_for_view` (`gpu_preprocess.rs:987-1013`, skips the GPU-preprocess
dispatch and the indirect-parameter build). Everything else still runs for a held cascade,
every frame:

| still runs for a held cascade | file:line |
|---|---|
| per-cascade caster culling (main world) | `bevy_light` `check_dir_light_mesh_visibility` |
| the sun's slice cull over every caster | `sky.rs:1542-1569` |
| binned phase reset | `light.rs:2078-2079` → `render_phase/mod.rs:1027-1038` |
| `queue_shadows` (it has no hold check) | `light.rs:2698-2759` |
| material specialisation / pipeline cache | `light.rs:2690-2693` |
| the shadow view's `ShadowView` component rewrite and a fresh `create_view` per cascade | `light.rs:1985-2009, 2027-2055` |

So "maps drawn every other frame" saves **GPU raster and GPU preprocessing, not CPU**. This is
consistent with the docs' finding that shadow cost is per *view*/per batch set rather than per
caster (`graphics-enhanced.md:804-826`, `shadow_thin.rs:5-9`) — and it means the mode's saving
on a CPU-bound desktop is much larger than its saving on this GPU-bound Mac, where the whole
shadow system is 1.7 ms. **[V]**

### 1.5 The other three changes (all cheaper, none able to hurt)

| change | where | effect |
|---|---|---|
| 2 cascades instead of 3 | `shadow_rate.rs:82`, `main.rs:1196-1198`, `sky.rs:1607-1616` | one view fewer; the 2-cascade split is `[667, 8000]` instead of `[667, 2309, 8000]`, so the far map covers 534..8000 instead of 1847..8000 (§2.2) |
| far trees cast no shadow | `shadow_rate.rs:141-170`, `TREE_SHADOW_NEAR = 3000` | 920 → 874 casters in the far map; re-scanned every 0.5 s (`TREES_EVERY`), archetype churn only on entries |
| no arms' shade light | `player_body.rs:320-330` (`shade_light` despawns it) | one directional light and its single cascade gone; live only while the arms rig is drawn (play, or a first-person screenshot — the 01:49 logs have `Arms shade light for view: [2]`) |
| *(inherited)* shadow filter, map size, `--shadow-distance`, `--shadow-thin` | `graphics.rs:327-329`, `:672-709` | **identical in both modes** — Performance changes none of them |

So Performance is a strict subset of Quality's *views* plus a different cadence — it has fewer
shadow views and more caster draws per frame (§1.1). There is no
resource left bound, no format change, no texture/sampler switch, no readback
(`Readback` in this tree is the water-pixel counter, `reflection.rs:200`, not shadows).

### 1.6 Why the 2-cascade split is the trap

`sky.rs:1607-1616` → `CascadeShadowConfigBuilder{ num_cascades, first_cascade_far_bound:
distance/12, maximum_distance: distance*reach }`. Bevy's split is geometric over
`[first, max]` (`bevy_light/src/cascade.rs:41-56`), so:

* 3 cascades at 8000: bounds `[667, 2309, 8000]`, spans `5..667`, `534..2309`, `1847..8000`.
* 2 cascades at 8000: bounds `[667, 8000]`, spans `5..667`, **`534..8000`**.

The second cascade of Performance is therefore *not* "the far cascade" — it is the union of
Quality's middle and far cascades, i.e. it carries almost all the casters (874 of 891) and it
is the one map whose cadence Performance doubles relative to Quality. Everything in §1.1
follows from that.

---

## 2. The arithmetic: can the mode be slower, and by how much?

### 2.1 Ceiling on the whole question

Measured on this Mac at 1280×800 (`exp-quality-budget.md` §0.3, from the 02:59 and 03:00 log
pairs): shadows **on 8.12 ms, off 6.41 ms**, and the two-resolution fit gives a shadow slope of
1.86 ms/Mpx with a ≈0 intercept. The sun-shadow system is therefore **1.7 ms of an 8.1 ms
frame** — 21 % of it, and the *entire* budget for anything the mode could do wrong is 1.7 ms.
A 21.2 ms frame needs 13.1 ms more than the 8.1 ms one; that is 7.7× the whole shadow system.
No rearrangement of 2 vs 3 cascades can produce it. **[V]**

### 2.2 The two layouts, in the units that matter

| | Quality | Performance (today) | Performance (patched, §5) |
|---|---|---|---|
| shadow views in the texture | 3 | 2 | 2 |
| far map covers | 1847..8000 | 534..8000 | 534..8000 |
| depth passes / frame | 1.75 | 1.00 | **0.75** |
| caster draws / frame (Goodsprings) | 328 | 445 | **231** |
| 2048² depth clears / frame | 1.75 (29 MB) | 1.00 (17 MB) | 0.75 (13 MB) |
| directional shadow texture layers | 3 | 2 | 2 |

The important column is the middle one: Performance is cheaper on *passes* and more expensive
on *caster draws*. The 2048² clear is 16.8 MB at ~200 GB/s ≈ **0.08 ms**, so 0.75 of them is
0.06 ms — the pass term that Performance saves is mostly the per-pass CPU ploughing (bind
groups, indirect parameters, encoder), not the clear. On the Mac, where shadow work is mostly
per-fragment in the main view (`1.86 ms/Mpx`), **both** layouts are a small part of the frame.

### 2.3 What the tree's own measurements say the difference is

| measurement | Quality | Performance | delta | source |
|---|---|---|---|---|
| RTX 4070, 1280×800, Goodsprings, before #2063 | 5.78 ms | 5.12 ms | **−0.66** | frame-rate-audit.md:1120-1126, 1134 |
| same, after #2063 (staggered Quality) | 5.42 ms | 5.12 ms | **−0.30** | same |
| shadow system on *this* Mac, 1280×800 | 1.7 ms | *(never measured)* | *unknown* | exp-quality-budget §0.3 |

Two conclusions, both verified: **(a)** Performance is cheaper, and **(b)** its margin is
0.30 ms — a third of what the presets assume. The corrected number for
`exp-quality-budget.md` §5.1's "Quality → Performance −0.9 ms" line is **−0.30 ms** ([D] for the
mechanism at 1280×800 on a 4070; [I] that the Mac's ratio is similar — the Mac has *higher*
per-view cost because bindless is off on Apple, `dlss/mod.rs:1032-1046`, which favours
Performance further, not less).

### 2.4 Metal-specific hazards: none found

Checked and clean: the shadow map format is `CORE_3D_SHADOW_MAP_FORMAT` on both paths
(`light.rs:1553`); the texture is one cached `D2Array` depth texture whose layer count is
`num_directional_cascades_enabled + spot_light_shadow_maps_count` (`light.rs:1538-1558`); held
maps are simply *not written*, so nothing is copied, cleared or read back on a held frame; the
depth attachment is re-made with `LoadOp::Clear` per drawn cascade per camera
(`light.rs:2003-2009`) — fewer in Performance; the texture identity is checked each frame
(`light.rs:1560-1580`) and no log contains the `held shadow maps: a new directional shadow
texture` line that would betray a per-frame reallocation. The only Metal-relevant asymmetry I
can construct is the one in §1.2 (burstiness → display cadence), and that is presentational.

### 2.5 The water mirror: it would have been a confound, and it was not there

`reflection.rs` spawns a second camera and toggles `Camera::is_active` as water comes on screen
(`:443-461`), which **gives it its own sun cascades** — 3 views become 6, on the staggered
schedule that is still +1.75 passes a frame, and it would dwarf any 2-vs-3-cascade question.
It is excluded for these runs: **no log on this machine contains `water reflection: on`**, so
the mirror camera never activated at Goodsprings in any run quoted here. **[V]** It remains the
first thing to check in any future A/B at Primm/Lake Mead (`--graphics-only no-water-mirror`
pins it off).

---

## 3. Measurement forensics of the 21.2 ms sample

### 3.1 The three traps, all active on this machine today

| # | trap | how to detect it in a log |
|---|---|---|
| 1 | **`--log-frame-times` does not disable vsync** (`main.rs:1526` sets `DisplaySync::Off`, but `frame_pace::apply_vsync` returns unless `Res::is_changed()`, and the window does not exist on that tick — exp-degradation §3.6). Every wall number is quantised to the panel grid: 8.333 / 12.5 / 16.67 / 20.83 / 25.0 / 33.33 ms | no `frame pace: vsync off` line |
| 2 | **composited vs uncomposited layer.** The same binary and scene reads 6.4–8.1 ms uncomposited and 20.9–25.6 ms composited (exp-degradation §3.2). A mean *below* 8.333 proves the layer was uncapped | mean < 8.333 |
| 3 | **`NVF_FIXED_FRAME_TIME_MS`** (new, in the tree at `main.rs:1405-1413`) sets `TimeUpdateStrategy::ManualDuration`, which overrides **`Time<Real>`** (`bevy_time-0.20.1/src/lib.rs:186`, `real.rs:18-40`). The frame-time aid reads `Time<Real>` (`graphics.rs:488, 496`), so **every `frame time:` line then prints exactly the fixed value** | `fixed frame time: every frame N ms` and mean == slowest == N |

Trap 3 is not hypothetical: 22 log lines between 03:29 and 03:39 read `8.32 ms mean, 8.3 ms
slowest` or `8.33 … 8.3`, each with `fixed frame time: every frame 8.33 ms` above it. Those
runs measure nothing at all. **Any A/B must `unset NVF_FIXED_FRAME_TIME_MS` and grep for that
line before believing a mean.** **[V]**

### 3.2 The anomaly number sits inside Quality mode's own range

Same binary, same machine, 1280×800, `--explore`, Goodsprings, shadows **on in Quality mode,
3 cascades, casters `[17, 162, 920]`** — from the surviving logs of this evening **[V]**. The
mode is certain from the log line itself: a Performance run prints `sun shadows to 8000 in 2
cascades` (`graphics.rs:504` interpolates `sky.shadow_cascades`), and these all print `in 3
cascades`:

| time | mean ms | graphics |
|---|---|---|
| 03:12:47 – 03:12:57 | 21.50, 22.57, 23.63 | vanilla |
| 03:13:09 – 03:13:19 | 22.16, 21.98, 21.69 | vanilla |
| 03:13:31 – 03:13:41 | 24.80, 24.91, 24.88 | vanilla |
| 03:13:53 – 03:14:03 | 25.30, 25.09, 25.16 | enhanced |
| 03:14:15 – 03:14:26 | 27.67, 28.60, 28.07 | enhanced |
| 02:59:15 – 02:59:30 | **8.20, 8.14, 8.02** | vanilla (`…-55397.log`) |

One configuration, one evening: **8.0 → 28.6 ms**, a 3.6× spread with no setting changed. The
Performance sample (21.19–21.22) is squarely inside it. So even setting aside the missing log,
*there is no evidence that Performance is the slow one* — 21.2 ms is simply what this machine
does to this scene when it is contended or composited.

Two secondary observations on the quoted sample itself:

* 21.19 and 21.22 are 0.03 ms apart over a few hundred frames — a *steady* state, and 47.2 Hz
  is 1.7 % from the 48 Hz rung. A frame that genuinely cost 21 ms of work would have 13 ms of
  work above the 8.33 ms budget and would show times scattered across the 16.67/20.83/25.0
  rungs, with `slowest` several times the mean. The report that quotes it did not preserve
  `slowest`; that alone is why it cannot be rescued.
* `exp-degradation.md` §3.2 quotes `…-56782.log` at 03:01:58 — shadows **on**, same
  resolution — at **21.57, 21.37, 21.53**. The earlier report recorded only "on", not the mode.
  Either that run was Quality (direct refutation of the mode being the cause) or it was another
  Performance run (a second sample of the *machine's* state, still unable to separate mode from
  contention). It cannot support the anomaly either way.

### 3.3 Where the mode *would* have to show up, and cannot

`--log-frame-times` prints `mean` and `slowest` only (`graphics.rs:504`). An alternating
2-frame pattern (heavy draw frame / no-shadow frame, §1.2) shows as `slowest` ≈ 2× `mean`; and
the *number of frames* per window would be exactly 2× the vsync count. Neither can be recovered
now, which is why §4 uses a different instrument.

---

## 4. The A/B that cannot be fooled

### 4.1 The instrument: the engine's own frame **SPLIT** row

`perf_overlay/split.rs:1-47` already measures exactly what this question needs, on all
platforms, and it is presentational-state independent:

* **main** — the main schedule's run (`First`→`Last`): the game's own work.
* **render** — the render thread's whole `Render` schedule.
* **wait** — the span of `prepare_windows`, i.e. **the block on `get_current_texture`**, which
  is the display's time. `render − wait` is the render thread's actual work.
* **GPU** — timestamp queries, *a lower bound that excludes the shadow passes*
  (`split.rs:26-28`), so it cannot be the primary metric here.

With `wait` in hand, the display grid is visible instead of being the answer, and the
"co-tenant load" question becomes "does contention show up in `main`, in `render − wait`, or
only in `wait`".

It is off by default and has no command-line switch (`settings.rs:401`,
`FPS_SPLIT_SWITCHES = ""`), so it is switched on through the INI, which the settings layer
reads even for a measured run for rows that have no switch. There is no `NVForever.ini` in the
home today, so nothing is being overridden and nothing needs preserving.

### 4.2 Protocol

```sh
cd ~/Games/NVForever-native

# 0. Remove every measurement trap this machine currently has in its environment.
unset NVF_FIXED_FRAME_TIME_MS NVF_TEST_RUN_UNFOCUSED      # bench2.sh sets the second itself
uptime                                                     # MUST be < 2.0 load; abort otherwise

# 1. Turn the split row on (one line each; the home has no NVForever.ini today).
mkdir -p "$HOME/Library/Application Support/NVForever"
cat > "$HOME/Library/Application Support/NVForever/NVForever.ini" <<'INI'
[Settings]
fps-counter=1
fps-counter-split=1
fps-counter-low=1
INI

# 2. Six runs, interleaved P/Q/P/Q/P/Q. 20 s each, 1280x800, Goodsprings, hour 12,
#    weather pinned, MSAA named (the log only prints it when it changes).
for i in 1 2 3; do
  uptime                                                  | tee -a /tmp/shadow-ab.load
  ./bench2.sh "P$i performance" --graphics vanilla --sun-shadows=performance --msaa 4 \
      --hour 12 --weather NVWastelandClear --fps                     | tee -a /tmp/shadow-ab.txt
  ./bench2.sh "Q$i quality"     --graphics vanilla --sun-shadows=quality     --msaa 4 \
      --hour 12 --weather NVWastelandClear --fps                     | tee -a /tmp/shadow-ab.txt
done
uptime                                                     | tee -a /tmp/shadow-ab.load
```

`bench2.sh` gives `wall | cpu ms/frame | cores`. Add these two per run, which is where the
answer actually is:

```sh
# 3. The split row, out of the run's log (bench2 deletes it; re-run one pair by hand):
NVF_FPS_LOG=5 ./bench2.sh "P-split" --graphics vanilla --sun-shadows=performance --msaa 4 \
    --hour 12 --weather NVWastelandClear --fps 2>&1 | tee /tmp/shadow-ab-split.txt
grep -a "fps counter:" /tmp/shadow-ab-split.txt | tail -3
```

### 4.3 What to record, and the two corrections

Record for each run: `wall ms`, `cpu ms/frame`, `cores`, the **SPLIT** line's `main`,
`render`, `wait`, the `frame time:` means of the last two windows, `shadow casters per
cascade` (must be `[17, 874]` for P and `[17, 162, 920]` for Q), and `uptime`.

Two corrections and one validity gate:

* **`cpu ms/frame` from `bench2.sh:50-57` is ~1.20× too high.** It samples CPU over 12 s
  (t = 5→17, `:33-36`) but sums frames over the last **10 s** of windows (`tail =
  lines[len(lines)//2:]`, 20 s run with 5 s windows ⇒ two windows). The factor is identical for
  every run, so **ratios are safe; do not compare it to `wall`**. (`cores` is unaffected:
  CPU seconds / wall seconds over the same 12 s.)
* **Do not convert `wall` to fps and believe it.** Run the grid test: a mean within ±0.4 ms of
  `k × 4.1667` for k = 2..6 (8.333, 12.5, 16.67, 20.83, 25.0) is a display rung, not work.
* **Validity gate:** discard the whole session if any log contains `fixed frame time:` (trap 3)
  or `frame pace: vsync off` is present *and* means exceed 8.333 (that would be a real uncapped
  measurement, which is better, but it is not comparable to the rest), or if `Q3/Q1 > 1.15`
  (the machine drifted: `exp-quality-budget.md` §4.1's rule) or if `uptime` load ≥ 2.0.

### 4.4 Pass / fail

Let `P`, `Q` be the medians of the three wall means, and `p`, `q` the medians of
`render − wait` (fall back to `cpu ms/frame` if the split row will not come on).

| result | verdict |
|---|---|
| `p/q ≤ 1.05` **and** `P/Q ≤ 1.10` | **the mode is not slower.** The 21.2 ms was artefact. Ship the §5 patch as a margin improvement, not a fix. |
| `p/q ≤ 1.05` **and** `P/Q ≥ 1.5` | the difference is **presentation**, not the engine: the split row will show `wait` absorbing it. Re-run the pair with the window deliberately covered by another window; if `P` and `Q` collapse to the same `render − wait`, it is trap 2 and the mode is exonerated. |
| `p/q ≥ 1.20` reproducibly | **real pathology.** It is a *CPU-side* pathology (the hold is GPU-only, §1.4): the candidate is the per-frame re-preparation of held cascades, and the span profile (`NVF_PLAY_TEST_PROFILE`) should name `queue_shadows` / `check_dir_light_mesh_visibility` / `prepare_preprocess_bind_groups`. This falsifies §0.3 and §2.4. |
| `p/q ≤ 1.05`, `P/Q` between 1.10 and 1.5, and `render − wait` too noisy to call | **cannot tell**: go to `MTL_HUD_ENABLED=1` and photograph the HUD's GPU ms mid-run (`screencapture -x hud.png`), or one `xcrun xctrace record --template 'Metal System Trace'` per mode. That is the only instrument that sees GPU work here, because `gpu time:` is `-0.00 ms` in every Mac log and Bevy's GPU timestamps exclude the shadow passes. |

Prediction if my verdict is right: `p/q ≈ 1.00`, `P/Q ≈ 1.0–1.3`, and `wait` is the only term
that differs — with `wait ≈ 8.3 ms` in the composited runs and `≈ 0` in any run that lands
uncomposited.

---

## 5. Patch: `reports/patches/shadow-fix.patch`

`git apply --check` passes against the repo; **not compiled** (no build lane in this task).

**Hunk 1 — the real change: give Performance Quality's cadence shape.**

```rust
-pub const PERFORMANCE_SCHEDULE: [(u32, u32); 2] = [(2, 0), (2, 0)];
+pub const PERFORMANCE_SCHEDULE: [(u32, u32); 2] = [(2, 0), (4, 2)];   // near ½, far ¼
```

The near cascade keeps **exactly** its present cadence (every other frame), so near-field
shadows do not change at all; the far map — the one that now carries 874 of 891 casters —
moves from every 2nd frame to every 4th, which is the cadence Quality already gives its far
cascade. Per frame: **0.75 passes and 231 caster draws**, against today's 1.0 and 445 and
Quality's 1.75 and 328. It is cheaper on *both* axes, so it cannot be slower whichever of the
two terms dominates. It also restores the mode's margin over Quality instead of leaving it at
0.30 ms.

Variant, if the near cascade's 1-frame lag is acceptable: `[(1, 0), (4, 2)]` — near cascade
every frame, 240 draws and 1.25 passes per frame. Better near-field shadows than both.

**Hunk 2 — diagnostic only:** log the mode at start-up (`--sun-shadows=performance` is
otherwise invisible; §1.3). Zero behavioural risk.

**Hunk 3 — the unit test**, updated to the new mask sequence
`[0b10, 0b11, 0, 0b11, 0b10, 0b11, 0, 0b11]`.

**Risk.** The far cascade's *moving* shadows lag up to 4 frames instead of 2, in the band the
2-cascade split covers from 534 to 8,000 units. That band from 1847 outward already has a
4-frame cadence in Quality; only 534..1847 gets worse than today's Performance. Sign-off needs
the same check #2063 used — screenshots against a draw-every-cascade run, whose tolerance was
0.26 % and 0.61 % of pixels over 24/255 (`frame-rate-audit.md:1123-1126`). The mode's own docs
already promise "the shadow of a moving thing moves at half the frame rate"
(`shadow_rate.rs:11-12`) and would need one sentence amended for the far cascade.

**Second, optional, not in the patch:** `sun_shadow_quality` (`graphics.rs:682`) treats "the
config's change tick is newer than my last run" as "someone else replaced the cascades", and
then writes the same value, which marks it changed again — so `replaced` is true for ever and
the system runs its body every frame. It costs nothing today (`build_directional_light_cascades`
rebuilds `Cascades` unconditionally every frame anyway, `bevy_light/src/cascade.rs:196-256`),
but it will bite the moment cascade rebuilding is ever gated on change detection. Fix by
comparing the three fields instead of the tick. Left out because it is not the anomaly and it
would need `CascadeShadowConfig` to grow a `PartialEq` or a field-wise compare.

---

## 6. Other places where a "cheaper" setting can be silently more expensive

Grepped the tree for rate/hold logic (`is_multiple_of`, `% N`, `EVERY`, `RESCAN`,
`update_rate`). The found cases, ranked by how much they can bite:

1. **`--graphics-cycle cascades=N` / any cascade count below the schedule's length is worse
   than 3.** `held_mask` (`shadow_rate.rs:187`) gives a cascade past the end of the schedule
   the default `(1, 0)` — *drawn every frame*. So `cascades=1` draws **all ~1,099 casters into
   one 2048² map every frame** (1,099 caster draws) where `cascades=3` draws 328 — **3.35×
   more per-frame shadow work**, for the setting that is supposed to be the cheap one. This is
   the same inversion as §1.1, in its purest form, and it invalidates the old desktop intuition
   that "fewer cascades is cheaper" (`graphics-enhanced.md:804-806`: 1 cascade 14.3 ms vs 3
   cascades 16.8 ms — measured *before* #2063, when every cascade was drawn every frame).
   **Never recommend a cascade count as a performance lever on this tree without measuring
   it.** The same applies to `--graphics-cycle "vanilla,cascades=2"`, which lands exactly on
   §1.1's 445-draws-per-frame configuration.
2. **`--sun-shadows=performance` itself**, for the reason in §1.1: it is the "cascades=2"
   setting, and cascades=2 is the *worst* per-frame draw profile of the three layouts.
3. **Toggling a shadow-casting spot light or the arms' shade light reallocates the whole
   directional shadow array.** `light.rs:1546-1548` sizes the texture by
   `num_directional_cascades_enabled + spot_light_shadow_maps_count`, and `:1560-1580` detects
   the new texture and force-draws *every* cascade that frame. The Pip-Boy lamp is a shadowed
   spot light, so every lamp on/off costs a new 2048²×N depth texture plus a full shadow redraw
   — a visible hitch, and one that a "cheaper" shadow mode makes no smaller. It logs
   `held shadow maps: a new directional shadow texture` when it happens; no current log has it.
4. **`--shadow-thin`** (off by default, `shadow_thin.rs:45`) re-scans every placed reference
   every 0.25 s (`EVERY`) and does an archetype move per newly-thinned mesh; documented as not
   paying (`graphics-enhanced.md:811-826`, and `shadow_thin.rs:5-9` says so itself).
5. **`far_trees_cast_no_shadow`** (`shadow_rate.rs:141-170`) is the one Performance-mode system
   that runs *every frame* (`Update`), iterating all tree parts; its work is gated to 0.5 s
   (`TREES_EVERY`) but the query runs regardless. Small, and it is only live in this mode —
   worth knowing when somebody profiles Performance mode and finds a system Quality never runs.
6. **`sun_casters_over_slice`** (`sky.rs:1542-1569`) does a convex-hull + `retain` over every
   caster of every cascade every frame. It scales with *cascades × casters*, so it is one of
   the few per-cascade CPU costs that a 2-cascade mode genuinely reduces: 3 hulls and 1,099
   retained entries become 2 and 891. Nothing to fix; it is the one place Performance is
   unambiguously cheaper on the CPU.

---

## 7. Verified vs hypothesis, and what would falsify this

| claim | status |
|---|---|
| Performance = 2 cascades, both maps held on alternate frames, far trees don't cast, no arms light; filter/size/distance unchanged | **[V]** `shadow_rate.rs:82,175`, `main.rs:1194-1198`, `graphics.rs:672-709` |
| Per-frame: Performance 1.0 passes + 445 caster draws; Quality 1.75 + 328 | **[V]** schedules + measured caster counts |
| The 2-cascade far map covers 534..8000 (Quality's far covers 1847..8000) | **[V]** `sky.rs:1607-1616` + `bevy_light/src/cascade.rs:41-56` |
| The mode's measured margin fell 0.66 → 0.30 ms when Quality got the staggered schedule | **[V]** frame-rate-audit.md:1120-1134 |
| The whole shadow system is 1.7 ms of an 8.1 ms frame here, so the mode cannot move the frame by 13 ms | **[V]** (measured delta) + **[I]** (that no rearrangement inside it can exceed it) |
| The 21.2 ms sample is a composited wall-clock number from a contended period | **[I]**, strong: mean 47.2 Hz, `exp-degradation` §3.3b shows slow runs burn *fewer* cores, and Quality mode measured 21.5–28.6 ms on the same evening |
| No Metal hazard in the hold path | **[V]** for "no copy/readback/format change/per-frame realloc"; **[H]** that a bursty frame pattern cannot shift the display cadence |
| The mode does not save CPU-side per-cascade work for held cascades | **[V]** `light.rs:2698-2759`, `:2078-2079`, `sky.rs:1542-1569` |

**What would falsify §0:** an interleaved A/B (§4) in which `render − wait` (or `cpu ms/frame`)
is reproducibly ≥ 1.2× worse in Performance. If that happens, §2.4's "no hazard" is wrong and
the per-frame re-preparation of held cascades (§1.4) is the place to look — not the Metal
texture path.

**What I could not check:** no Performance-mode log survives anywhere on this machine, the
02:50:56 log itself is gone, `gpu time:` is `-0.00 ms` on every Mac log, and Bevy's GPU
timestamps exclude the shadow passes (`split.rs:26-28`) — so *no one has ever measured the GPU
cost of a shadow pass on this hardware*. That is the gap §4's `wait` instrument works around
rather than closes.

---

## 8. Caveats

* Nothing was built, run or tested. The patch passed `git apply --check` only. The report is
  the only artifact besides it.
* `[L]` in the earlier reports means "measured on this Mac by that report's author"; where I
  reuse such a number I say so. The `[17, 874]` Performance caster count is one of those — it
  comes from `exp-quality-budget.md` §4.4, whose log has since been rotated away.
* `exp-quality-budget.md` cites `docs/design/graphics-enhanced.md:986-1009` for the Performance
  measurement; that file is only 962 lines and contains no such table. The authoritative record
  is `docs/design/frame-rate-audit.md:1114-1136` (quoted here), and the estimates that report
  derived from the stale citation (§2.1's "Performance −0.9 ms") are ~3× too generous.
* The 03:12–03:14 log series has no recorded cell or flags beyond the frame-time line itself.
  What ties them to the 02:59 Goodsprings baseline is the identical string — `graphics: light
  glow; sun shadows to 8000 in 3 cascades; sun at heading 125, elevation 74`, with
  `shadow casters per cascade: Sun for view: [17, 162, 920]` — and the 02:59 baseline's own log
  (`…-55397.log`) records no more than that either. They are taken as Goodsprings vanilla
  (the 25–28 ms rows are the enhanced bundle, which the line names in full).
