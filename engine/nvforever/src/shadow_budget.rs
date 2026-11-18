//! A test aid: a per-cascade budget on the sun's shadow casters (`--shadow-caster-budget`,
//! `--shadow-caster-mid-radius`; off by default, so the default run draws exactly what it
//! drew before). [engineering choice: the 2026-11-18 profile found 2,127 casters in the
//! farthest cascade and 256 shadow batch sets; the nearest cascade has tens]
//!
//! A *caster* here is what Bevy's `check_dir_light_mesh_visibility` puts in a cascade:
//! a `Mesh3d` entity that is inherited-visible, has no `NotShadowCaster`, is on a
//! `RenderLayers` the light sees, is not `NoCpuCulling`, and whose bounds (when it has an
//! `Aabb`) intersect that cascade's light-space square, near plane off. The lists are
//! `CascadesVisibleEntities`, one `VisibleMeshEntities` per cascade per view; this module
//! edits them after Bevy has filled them and after `sky::sun_casters_over_slice` has taken
//! out the casters that cannot shade the view's slice.
//!
//! The rule, per view and nearest cascade first:
//! - the **nearest** cascade keeps every caster;
//! - each **middle** cascade drops casters whose world bounding radius is under the
//!   threshold (the default is [`DEFAULT_MID_RADIUS`] when a budget is given): a pebble,
//!   a bottle, a fence post's shadow at that distance is only a few pixels at most.
//!   Actors' meshes and trees are exempt: a body never loses only some of its parts, and
//!   a tree's leaf cards stay so its dappled shadow does not thin out by piece;
//! - the **farthest** cascade keeps at most `--shadow-caster-budget` casters, the ones
//!   nearest the camera first. `0` is off.
//! A light with one cascade (the arms' shade light, the moon light) is left alone.
//! A first run at Goodsprings would use `--shadow-caster-budget=256`, which takes the
//! farthest cascade's 2,127 casters to the 256 nearest; lower the value (192, 128) if the
//! shadow batch-set count still needs to come down.
//!
//! Test aids: `NVF_SHADOW_CASTERS_FAR` and `NVF_SHADOW_CASTERS_MID` override the two
//! values (useful where the command line is fixed, as for the other `NVF_PLAY_TEST_*`
//! aids). The counts are logged as accepted/dropped per cascade when they change, at most
//! twice a second while the budget is on.
//!
//! What it costs in the picture: distant small props stop casting in the middle cascades,
//! and in the farthest one everything beyond the cap stops casting, including large
//! buildings and actors if they are farther than the kept casters. Nothing nearer the
//! camera changes. The batch-set count falls only when a whole render batch set loses its
//! casters: Bevy's `ShadowBatchSetKey` is (pipeline, material bind group, mesh slabs), not
//! one per caster, so lowering the cap mostly lowers the instances and bins inside the
//! sets before it removes sets. [observed in engine/vendor/bevy_pbr/src/render/light.rs
//! `ShadowBatchSetKey` and `ShadowBinKey`]

use crate::limbs::ActorRig;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::CascadesVisibleEntities;
use bevy::light::DirectionalLight;
use bevy::prelude::*;
use nvf_play::RefVisual;
use std::collections::HashSet;

/// The middle cascades' default smallest bounding radius (game units) when
/// `--shadow-caster-budget` is given: about 16 units across, a rock or a bottle's shadow
/// at the middle cascades' distance is a few pixels.
pub const DEFAULT_MID_RADIUS: f32 = 8.0;

/// The per-cascade shadow caster budget ([`ShadowBudgetPlugin`]); off when both are 0.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadowCasterBudget {
    /// `--shadow-caster-budget`: the most casters the farthest cascade keeps (nearest
    /// first); 0, every caster.
    pub far: usize,
    /// `--shadow-caster-mid-radius`: the smallest bounding radius (game units) a caster
    /// in the middle cascades needs; 0, every caster. Defaults to
    /// [`DEFAULT_MID_RADIUS`] when the far cap is on.
    pub mid_radius: f32,
}

impl ShadowCasterBudget {
    /// The budget from the two values; `mid_radius` `None` takes [`DEFAULT_MID_RADIUS`]
    /// when the far cap is on, else 0.
    pub fn new(far: usize, mid_radius: Option<f32>) -> Self {
        let mid_radius = mid_radius.unwrap_or(if far > 0 { DEFAULT_MID_RADIUS } else { 0.0 });
        Self { far, mid_radius: mid_radius.max(0.0) }
    }

    /// [`Self::new`] with the environment's test aids overriding `far`
    /// (`NVF_SHADOW_CASTERS_FAR`) and `mid_radius` (`NVF_SHADOW_CASTERS_MID`).
    pub fn from_env(far: usize, mid_radius: Option<f32>) -> Self {
        let far = std::env::var("NVF_SHADOW_CASTERS_FAR").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(far);
        let mid_radius = std::env::var("NVF_SHADOW_CASTERS_MID").ok().and_then(|v| v.trim().parse().ok()).or(mid_radius);
        Self::new(far, mid_radius)
    }

    /// Whether anything is capped.
    pub fn on(&self) -> bool {
        self.far > 0 || self.mid_radius > 0.0
    }
}

/// Adds the budget system when the budget is on ([`ShadowCasterBudget`]).
pub struct ShadowBudgetPlugin(pub ShadowCasterBudget);

impl Plugin for ShadowBudgetPlugin {
    fn build(&self, app: &mut App) {
        if !self.0.on() {
            // The default path: no resource, no system, no ordering, the same frame as before.
            return;
        }
        app.insert_resource(self.0)
            .add_systems(PostUpdate, budget_casters.after(crate::sky::sun_casters_over_slice));
    }
}

/// Whether the middle cascades keep a caster of this bounding radius.
fn mid_keeps(radius: f32, actor: bool, threshold: f32) -> bool {
    actor || radius >= threshold
}

/// A caster's world bounding radius: its box's half extents through its transform.
fn radius(at: &GlobalTransform, aabb: &Aabb) -> f32 {
    (at.affine().matrix3 * Vec3::from(aabb.half_extents)).length()
}

/// The distance from `eye` to the entity's bounds centre (the transform's translation
/// without an `Aabb`), `INFINITY` when the entity is gone.
fn distance(eye: Vec3, caster: Option<(&GlobalTransform, Option<&Aabb>, Option<&RefVisual>)>) -> f32 {
    match caster {
        Some((at, Some(aabb), _)) => at.affine().transform_point3(Vec3::from(aabb.center)).distance(eye),
        Some((at, None, _)) => at.translation().distance(eye),
        None => f32::INFINITY,
    }
}

/// Keep the `cap` nearest entities, nearest first (`INFINITY` last).
fn keep_nearest(entities: &mut Vec<Entity>, cap: usize, distance: impl Fn(Entity) -> f32) {
    let mut ranked: Vec<(f32, Entity)> = entities.iter().map(|&e| (distance(e), e)).collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    ranked.truncate(cap);
    entities.clear();
    entities.extend(ranked.into_iter().map(|(_, e)| e));
}

/// The assets and names the budget log needs.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn budget_casters(
    budget: Res<ShadowCasterBudget>,
    time: Res<Time<Real>>,
    mut lights: Query<(&mut CascadesVisibleEntities, &DirectionalLight, Option<&Name>)>,
    views: Query<(&GlobalTransform, Option<&Name>), With<Camera>>,
    casters: Query<(&GlobalTransform, Option<&Aabb>, Option<&RefVisual>)>,
    actors: Query<&RefVisual, With<ActorRig>>,
    trees: Query<(), With<crate::shadow_rate::TreePart>>,
    mut last: Local<(f32, String)>,
) {
    let actor_refs: HashSet<u32> = actors.iter().map(|r| r.0).collect();
    // An actor's parts carry the root's RefVisual (actors.rs, outfits.rs), so the root's
    // ActorRig is what marks them.
    let mut parts: Vec<String> = Vec::new();
    for (mut visible, light, name) in &mut lights {
        if !light.shadow_maps_enabled {
            continue;
        }
        let light = name.map_or("light", |n| n.as_str());
        for (view, lists) in visible.entities.iter_mut() {
            let Ok((view_at, view_name)) = views.get(*view) else { continue };
            let eye = view_at.translation();
            let count = lists.len();
            if count <= 1 {
                // The arms' shade light and the moon light: one cascade, no far end to cut.
                continue;
            }
            let (mut kept, mut dropped, mut total) = (Vec::new(), Vec::new(), 0);
            for (i, list) in lists.iter_mut().enumerate() {
                let before = list.entities.len();
                total += before;
                if i == 0 {
                    // The nearest cascade: everything casts.
                } else if i + 1 == count {
                    // The farthest: at most `far`, nearest the camera first.
                    if budget.far > 0 && before > budget.far {
                        keep_nearest(&mut list.entities, budget.far, |e| distance(eye, casters.get(e).ok()));
                        list.shrink();
                    }
                } else if budget.mid_radius > 0.0 {
                    // The middle cascades: actors and anything at least `mid_radius` across.
                    list.entities.retain(|e| match casters.get(*e) {
                        Ok((at, aabb, visual)) => {
                            let actor = visual.is_some_and(|r| actor_refs.contains(&r.0));
                            // A tree's leaf cards are small casters, but the tree is large:
                            // keep them so its dappled shadow does not thin out by piece.
                            trees.contains(*e) || aabb.is_none_or(|a| mid_keeps(radius(at, a), actor, budget.mid_radius))
                        }
                        Err(_) => true,
                    });
                    list.shrink();
                }
                let after = list.entities.len();
                kept.push(after.to_string());
                dropped.push((before - after).to_string());
            }
            parts.push(format!(
                "{light} for {}: accepted [{}] dropped [{}] of {total} (nearest first)",
                view_name.map_or("view", |n| n.as_str()),
                kept.join(", "),
                dropped.join(", ")
            ));
        }
    }
    let line = format!("shadow caster budget: {}; far cap {}, mid radius {}", parts.join("; "), budget.far, budget.mid_radius);
    let now = time.elapsed_secs();
    if !parts.is_empty() && line != last.1 && (last.1.is_empty() || now - last.0 >= 0.5) {
        info!("{line}");
        *last = (now, line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(n: u32) -> Entity {
        Entity::from_raw_u32(n).unwrap()
    }

    #[test]
    fn the_budget_is_off_by_default() {
        assert!(!ShadowCasterBudget::default().on());
        assert!(!ShadowCasterBudget::new(0, None).on(), "no flag: the default path");
        let on = ShadowCasterBudget::new(256, None);
        assert!(on.on());
        assert_eq!(on.mid_radius, DEFAULT_MID_RADIUS);
        assert_eq!(ShadowCasterBudget::new(256, Some(0.0)).mid_radius, 0.0, "an explicit 0 keeps every middle caster");
    }

    #[test]
    fn the_middle_keeps_actors_and_large_casters() {
        assert!(mid_keeps(1.0, true, 8.0), "an actor's small part");
        assert!(!mid_keeps(1.0, false, 8.0), "a pebble");
        assert!(mid_keeps(8.0, false, 8.0), "at the threshold");
        assert!(mid_keeps(1.0, false, 0.0), "no threshold");
    }

    #[test]
    fn the_farthest_keeps_the_nearest_and_the_cap() {
        let mut list: Vec<Entity> = [40, 10, 30, 20].map(e).to_vec();
        keep_nearest(&mut list, 2, |e| e.index().index() as f32);
        assert_eq!(list, [e(10), e(20)]);
        // A cap at or above the count keeps everything, in the same nearest-first order.
        keep_nearest(&mut list, 8, |e| e.index().index() as f32);
        assert_eq!(list, [e(10), e(20)]);
        // An entity that is gone sorts last.
        let mut list = vec![e(1), e(2)];
        keep_nearest(&mut list, 1, |x| if x == e(2) { f32::INFINITY } else { 1.0 });
        assert_eq!(list, [e(1)]);
    }

    #[test]
    fn a_box_radius_grows_with_its_scale() {
        let at = GlobalTransform::from(Transform::from_xyz(0.0, 0.0, 0.0).with_scale(Vec3::splat(2.0)));
        let aabb = Aabb { center: Vec3::ZERO.into(), half_extents: Vec3::new(3.0, 4.0, 0.0).into() };
        assert!((radius(&at, &aabb) - 10.0).abs() < 1e-3);
    }
}
