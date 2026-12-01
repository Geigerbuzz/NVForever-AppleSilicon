# NVForever Apple Silicon — performance idea backlog

Ideas found while measuring, not yet done. Each line says what it is, the evidence, and
the expected size. Newest findings first inside each section. Status tags:
**[measured]** = the cost was measured; **[idea]** = reasoning only, not yet measured.
When something is done, move it to "Done" with its commit.

Baselines (2026-11-21, native 3024x1964, vsync off, late present on):
Strip ~18 ms (~56 fps), main thread the limit (~19 of 20 ms in the profile build);
empty room ~9.6 ms (~104 fps). No mods vs full load order, Strip, CPU-bound:
8.3 vs 14.0 ms.

## Scripts (main thread; ~1.9 ms a frame on the Strip now)

- **Extender dispatch chain** [measured]: route cache committed 2026-11-21 (see Done).
  Still to do: in-game NVF_DISPATCH_CHECK=1 run on the Strip; measure; then audit the 25
  impure handlers (several are probably name-only and could become pure: the aliases
  that re-dispatch to `nvse::call` with a constant name, nvse_one111/nvse_pp preambles).
- **Titans of the New West animation conditions** [measured]: ~0.38 ms. ~66 third-person
  conditions per NPC, 4x/s for ~230 actors. Options: check far NPCs less often; cache
  results keyed on the actor's equipped upper-body item (most conditions start with
  `HasKeyword (GetEqObj 2) "TNW"`).
- **JIP main-loop callbacks** (run_main_loop) [measured]: ~0.3 ms. Mods' per-frame UDFs;
  the original runs them every frame too. Only the interpreter speed helps; also
  run_main_loop clones the due list and does an O(n²) delay update each frame.
- **Quest scripts** [measured]: ~0.4 ms, 26 runs a frame. Check which quests run every
  frame and whether their delay matches the original's fQuestDelayTime rules.
- **Ragdolls-style GetFirstRef/GetNextRef loops** [measured]: AwesomeCripplingEffects2
  Ragdolls 1.6 ms a run ~5x/s; GunFu ~1 ms a run; GlassExplodes ~0.55 ms. ref_walk_list
  rebuilds a filtered list per GetFirstRef (~0.12 ms a frame).
- **Leveled-NPC template lookup** (zones::template_source) [measured]: ~0.12 ms; re-rolls
  a seeded ChaCha8 pick on every query. Cache per (base, seed, level), invalidated when a
  script edits leveled lists (actor_list_override).
- **Trigger volumes** (nvf-play script_trigger::update) [measured]: ~0.23 ms. Walks every
  scripted ref of the loaded cells each frame; cache each cell's trigger refs (static).
- **Interpreter allocations** [measured]: malloc/free ~8% of script time; Vm::new, arg
  vectors, String copies per call.
- **Mutable per-ref maps are BTreeMaps** [idea]: World.refs (RefState), Game.extra. Hash
  index or faster structure; careful, saves and iteration order may depend on order.
- **SipHash in hot HashMaps** [measured, small]: use the FormId hasher from fnv-sim idmap.rs.
- **Mod-script location guards** [idea, owner's]: skip mod quest scripts that only matter
  in another area (Nipton, Long 15) while the player is far away; base game untouched.

## Main thread, other (mod tax +5.7 ms on the Strip)

- **Three mod-only per-frame systems** [measured, ~1 ms]: nif_attachments::produce 0.46
  (walks every AttachModel intent each frame), tiles::update 0.32 (HUD), script_draw::sync
  0.20. Make them change-driven.
- **Physics with mods** [measured, +1.3 ms]: player::step / phys::tick / cast_shape /
  move_shape / npc_plan cost more with the full load order. Find why the player's own
  step costs more (more colliders near? broadphase?).
- **PostUpdate with mods** [measured, +1.1 ms]: transforms, visibility of more objects;
  material::check_entities_needing_specialization ~0.9 ms every frame (Bevy checks every
  entity).
- **NPC AI with mods** [measured, +0.7 ms]: residents::drive / ai::think. Decor-NPC tier.
- **~110 exit-report systems in Last** [measured, small]: run_if(on AppExit) on each.
- **Update is single-threaded by design** [idea]: hundreds of small systems; consider
  running independent groups in parallel where data allows.

## Render thread / GPU

- **Resolution-independent GPU cost on the Strip** [measured 2026-11-21]: at 756x491 the GPU
  is still 68-71% busy at ~13.5 ms frames (~9.5 ms of GPU work that does not scale with
  pixels): shadow cascades, draw-call / culling compute passes, mesh preprocessing. At
  native it is 82-83% busy (~14.5 ms). This is now as big a limit as the main thread on
  the Strip. Get a Metal trace at 756x491 to split it.

- **Late present latency** [measured]: 1-frame queue default; room 102 vs 108 fps with 2.
  Revisit pacing once the main thread is faster.
- **Full-screen pass chain** [measured]: ~20 passes at native, ~5 ms GPU in the room.
  Fuse tonemapping + grade + post composite + final blit; presenter copy adds one more.
- **HDR target Rgba16Float -> Rg11b10Ufloat** [idea]: halves post-chain bandwidth; check
  alpha use and storage-texture use first.
- **AO at half resolution / fewer passes** [measured, ~1.3 ms in the room].
- **Bloom** [measured, ~0.85 ms]; **transmission blit with nothing transmissive** [0.26].
- **Native Strip GPU split** [measured 2026-11-21, Metal trace; d1 rows overlap others, do not
  sum them]: main opaque fragment 6.1 ms (biggest), main opaque vertex 3.4, prepass 1.4+1.2,
  transparent 1.0+0.3, AO 0.9+0.8, post composite 0.95, auto exposure 0.54, bloom ~1.2,
  SMAA ~1.1, grade 0.45, tonemapping 0.35, upscaling 0.33, transmission blit 0.36,
  presenter copy 0.19. eye_mask (2.0 in the trace) costs nothing: NVF_EYE_MASK=0 A/B equal.
- **Screen-size culling: not worth it** [measured]: under 8 px only 223 k of 2.5 M placed
  triangles. Distance LOD for the ~190 big far meshes: ~0.9 M triangles, est. 0.5-1 ms.
- **Device lost on the native Strip — FOUND and worked around 2026-11-21**: Metal "GPU Address
  Fault (PageFault)" in `shadow_directional_light_1_cascade_0` (the moon's shadow). Halved moon
  cascade: 2/5 crashes; every frame: 0/5. Moon now drawn every frame by default
  (NVF_NIGHT_SHADOW_HALVED=1 restores the halving). TODO: find the root cause in bevy_pbr's
  held-cascade path (`HoldDirectionalShadowMaps` holds by cascade index for ALL directional
  lights; gpu_preprocess.rs `gather_shadow_cascades_for_view` and light.rs
  `per_view_shadow_pass` skip held views) and get the ~1 ms back safely. Check the sun's
  Quality stagger can't hit the same fault.
- **Strip geometry** [measured 2026-11-21]: 3.58 M triangles / 4.0 M vertices in 6,701 meshes
  drawn (placed 2.8 M in 6,307; skinned only 0.32 M in 421); 1.77 M more frustum-culled. At
  756x491 the GPU spends ~4.3 ms in vertex/tiling: main opaque 2.36, prepass 1.31,
  transparent 0.37, sun cascade 0.24. Levers: distance LOD for placed meshes, dropping the
  prepass's vertex work, GPU occlusion culling (below).
- **GPU occlusion culling (--occlusion-culling)** [measured 2026-11-21]: no clash with late
  present after all (frames "not presented" in early runs did not recur with logging on;
  likely the window was hidden/covered). Effect on the Strip within noise: GPU 14.3-15.1 ms
  on vs 14.5-15.7 off; fps 55-57 vs 53-58. Left off. Worth re-testing at a view with big
  near occluders (inside Freeside, behind a casino), and if it ever culls shadow casters.
- **prepare_preprocess_bind_groups ~2.5 ms on the render thread** [measured]: cache bind
  groups when the render thread becomes the limit.
- **Opaque pass 3.1 ms in an empty room** [measured]: register pressure / occupancy in the
  world material shader.

## Look upgrades the owner asked for (2026-11-21) — must be cheap, look better, keep every light

- **Neon / bright signs burn to white** [found 2026-11-21]: nif_material.wesl `hot_light()` clips
  each channel to HOT_MAX (0.95) separately, so ×25 neon of any colour turns white (Tops facade,
  Vault 21, Lucky 38, Gomorrah). Plan: hue-preserving burn (scale by the brightest channel), a
  lower emissive ceiling so bloom carries the glow, simpler math than the 3 table walks. Switch +
  before/after screenshots for the owner.
- **Visual-mod features, cheaply** [owner's request, not started]: material-aware shading (metal,
  glass, wood, concrete read differently: classify by texture/shader flags, set roughness/specular
  per class), sun AND moon directional shadows (both exist; the moon cascade is drawn every other
  frame and is the current crash suspect), parallax / height mapping (check which installed texture
  packs — Ojo Bueno, LTI, etc. — ship height maps or parallax flags; NIF SLSF1 parallax flag),
  "stuff like that" from OJO and similar packs. Research which pieces exist in the data first.
  Data found 2026-11-21 in the installed mods: 108 parallax/height `_p.dds` (Sandstone Desert 41,
  Charges HD 21, IMPACT 18, NMC 16, Sandy Roads 7), 561 environment masks `_m.dds` (which surfaces
  reflect: the hook for metal/glass vs matte), 68 environment maps `_em.dds`. Vanilla BSAs not
  counted yet.

## Upstream (LootJunkieAzza/NVForever main, not released yet)

- 52 commits after v0.8.1 [read 2026-11-21]: pipeline-cache fixes (want), AO
  Off/Performance/Quality rework (conflicts with our AO; keep multi-bounce off), first-person
  lamp glow fix with AO (want), hands-on-gun fire fix, Tree distance setting, level-up fix,
  karma sounds, gamepad crash fix. Merge conflicts: ssao.rs, ssao_lighting/hook.rs, a doc.

## Hitches while moving fast (owner's walk 2026-11-22, Agility 10, 13.5 min)

- Mean 58 fps. In most 2-second windows the slowest frame was **70-150 ms** (a stutter about
  every 2 s while moving), 0.2-0.3 s stalls at door travels (expected), 22-35 fps for a few
  seconds at +396-414 s. The plain log names no streaming or shader compile at those times;
  next: a walk with the profiling build (NVF_PLAY_TEST_PROFILE + HITCH_MS=50, measuring aids,
  mouse stays) to get the systems in each slow frame. Opening the pause menu also spikes.

## Owner's open reports

- Freeside streetlights look like white cones; Lucky 38 / Tops / Gomorrah neon overexposed.
- Player slides when firing or picking up an object.
- Remaining start-up hitches.

## Done (with commits)

- 2026-11-21 807183d6a / 90adf2639: late present (room 90 -> 104 fps, Strip 47 -> 56).
- 2026-11-21 6be7b1678: per-cell actor cache (effects sync 0.72 -> 0.24 ms); NPCs skip
  first-person animation entries (0.57 -> 0.43 ms).
- 2026-11-21 532c8b042: extender handlers check the name first (console, INI, UI);
  placed-reference hash index (IdMap).
- 2026-11-21 b732661c4: v0.8.1 merged.
- 2026-11-21 (dispatch commit): nvse_dispatch.rs route cache, 66 pure / 26 impure steps.
