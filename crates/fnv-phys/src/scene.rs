//! A read-only snapshot of the physics scene for a worker thread.
//!
//! The script VM's ray casts (`fnv_game::ray`) borrow the physics world for the whole
//! `Game::tick`; that borrow is why scripts and physics cannot overlap today
//! (nvf-investigations 22 §2.5). [`QueryScene`] is the cheap half of that blocker: the
//! colliders, bodies and broad-phase tree copied once after a step, enough to answer the
//! same `ray` / `ray_all` queries as [`crate::world::Queries`] without the world. Shapes
//! are `SharedShape` (`Arc`), so the copy shares every shape's geometry; only the collider
//! and body records and the BVH are cloned.
//!
//! Contract: a `QueryScene` is published on the thread that owns the world (after
//! `PhysWorld::update_queries`, which the publish does itself), then moved to the worker
//! and never mutated. The worker's answers are bit-identical to the live world's at the
//! moment of the publish (the `query_scene_matches_live_queries` test). Writes scripts
//! make through the scene (`PushObject`) are returned as operations for the owner to
//! apply, never applied here.

use crate::world::{first_hit, tie_key, Filter, Owner, RayHit, TERRAIN_SHELL};
use rapier3d::math::Vector;
use rapier3d::parry::partitioning::Bvh;
use rapier3d::parry::query::{DefaultQueryDispatcher, QueryDispatcher};
use rapier3d::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

/// The pieces of a world a scene query needs. A live [`crate::PhysWorld`] and a
/// [`QueryScene`] both present one, so the ray code is written once and cannot drift.
pub(crate) struct SceneView<'a> {
    pub(crate) k: f32,
    pub(crate) bvh: &'a Bvh,
    pub(crate) bodies: &'a RigidBodySet,
    pub(crate) colliders: &'a ColliderSet,
    pub(crate) dispatcher: &'a dyn QueryDispatcher,
    pub(crate) materials: &'a HashMap<ColliderHandle, Arc<[u32]>>,
    pub(crate) shells: &'a HashMap<ColliderHandle, f32>,
    /// A scene's dynamic colliders, because its body set is empty (see [`QueryScene`]);
    /// `None` on a live world, whose bodies answer the filter.
    pub(crate) dynamic: Option<&'a std::collections::HashSet<ColliderHandle>>,
}

impl SceneView<'_> {
    fn with_filter<R>(&self, filter: &Filter, f: impl FnOnce(QueryFilter) -> R) -> R {
        let bodies = self.bodies;
        let dynamic = self.dynamic;
        let pred = |h: ColliderHandle, c: &Collider| match dynamic {
            Some(d) => filter.accepts_scene(c, h, d),
            None => filter.accepts(c, bodies),
        };
        f(QueryFilter::default().exclude_sensors().predicate(&pred))
    }

    fn pipeline<'a>(&'a self, filter: QueryFilter<'a>) -> QueryPipeline<'a> {
        QueryPipeline { dispatcher: self.dispatcher, bvh: self.bvh, bodies: self.bodies, colliders: self.colliders, filter }
    }

    /// First hit along the ray from `origin` in `direction` (normalised here) within
    /// `max_distance`, as [`crate::world::Queries::ray`].
    pub(crate) fn ray(&self, origin: [f32; 3], direction: [f32; 3], max_distance: f32, filter: &Filter) -> Option<RayHit> {
        let dir = vec3(direction).try_normalize()?;
        let ray = Ray::new(vec3(origin) * self.k, dir);
        let (c, hit) = self.with_filter(filter, |f| {
            let qp = self.pipeline(f);
            let found = first_hit(
                qp.bvh,
                max_distance * self.k,
                |node, bound| node.cast_ray(&ray, bound),
                |id, bound| qp.map_typed_part_at(id, |pose, part, _| part.cast_ray_and_get_normal(pose.expect("a collider has a pose"), &ray, bound, true).map(|h| (h.time_of_impact, h)))?,
                |a, ha, b, hb| tie_key(qp.colliders, a).cmp(&tie_key(qp.colliders, b)).then_with(|| ha.normal.to_array().map(f32::to_bits).cmp(&hb.normal.to_array().map(f32::to_bits))).then(ha.subshape.cmp(&hb.subshape)).is_lt(),
            )?;
            Some((qp.colliders.get_unknown_gen(found.0)?.1, found.1))
        })?;
        Some(self.ray_hit(c, &ray, hit))
    }

    fn ray_hit(&self, c: ColliderHandle, ray: &Ray, hit: RayIntersection) -> RayHit {
        let owner = Owner::decode(self.colliders[c].user_data).expect("every collider has an owner");
        let k = self.k;
        let (material, shell) = self.material_and_shell(c, hit.subshape);
        RayHit { owner, distance: hit.time_of_impact / k, point: arr3(ray.point_at(hit.time_of_impact) / k), normal: arr3(hit.normal), material, shell }
    }

    fn material_and_shell(&self, c: ColliderHandle, subshape: u32) -> (Option<u32>, f32) {
        let material = match Owner::decode(self.colliders[c].user_data) {
            Some(Owner::Terrain { .. }) => None,
            _ => self.materials.get(&c).and_then(|m| m.get(subshape as usize).or(if m.len() == 1 { m.first() } else { None })).copied(),
        };
        let shell = match Owner::decode(self.colliders[c].user_data) {
            Some(Owner::Terrain { .. }) => TERRAIN_SHELL,
            _ => self.shells.get(&c).copied().unwrap_or(0.0),
        };
        (material, shell)
    }

    /// Every hit along the ray, nearest first (ties by owner), as
    /// [`crate::world::Queries::ray_all`].
    pub(crate) fn ray_all(&self, origin: [f32; 3], direction: [f32; 3], max_distance: f32, filter: &Filter) -> Vec<RayHit> {
        let Some(dir) = vec3(direction).try_normalize() else { return Vec::new() };
        let ray = Ray::new(vec3(origin) * self.k, dir);
        let mut hits: Vec<(RayHit, u16, u32)> = self.with_filter(filter, |f| {
            self.pipeline(f).intersect_ray(ray, max_distance * self.k, true).map(|(c, co, hit)| (self.ray_hit(c, &ray, hit), Owner::segment(co.user_data), hit.subshape)).collect()
        });
        hits.sort_by(|(a, sa, ta), (b, sb, tb)| {
            a.distance.total_cmp(&b.distance).then(a.owner.cmp(&b.owner)).then(sa.cmp(sb)).then_with(|| a.normal.map(f32::to_bits).cmp(&b.normal.map(f32::to_bits))).then(ta.cmp(tb))
        });
        hits.into_iter().map(|(h, ..)| h).collect()
    }
}

/// A read-only copy of a physics world's colliders, bodies and broad phase, for queries
/// on another thread. Publish with [`crate::PhysWorld::query_scene`]; see the module notes.
pub struct QueryScene {
    k: f32,
    bvh: Bvh,
    /// Empty: a scene's colliders keep their absolute poses, so no body is needed for
    /// queries. Kept because `QueryPipeline` takes one (an empty one costs nothing).
    bodies: RigidBodySet,
    /// How many bodies the published world had (diagnostics).
    body_count: usize,
    colliders: ColliderSet,
    /// Colliders whose parent was dynamic at the publish (for `Filter::no_dynamic`).
    dynamic: std::collections::HashSet<ColliderHandle>,
    dispatcher: DefaultQueryDispatcher,
    materials: HashMap<ColliderHandle, Arc<[u32]>>,
    shells: HashMap<ColliderHandle, f32>,
}

impl QueryScene {
    pub(crate) fn new(k: f32, bvh: Bvh, body_count: usize, colliders: ColliderSet, dynamic: std::collections::HashSet<ColliderHandle>, materials: HashMap<ColliderHandle, Arc<[u32]>>, shells: HashMap<ColliderHandle, f32>) -> QueryScene {
        QueryScene { k, bvh, bodies: RigidBodySet::new(), body_count, colliders, dynamic, dispatcher: DefaultQueryDispatcher, materials, shells }
    }

    /// Colliders in the scene (for a log line or a budget check).
    pub fn colliders(&self) -> usize {
        self.colliders.len()
    }

    /// Bodies in the world the scene was published from (not copied; for a log line).
    pub fn bodies(&self) -> usize {
        self.body_count
    }

    fn view(&self) -> SceneView<'_> {
        SceneView { k: self.k, bvh: &self.bvh, bodies: &self.bodies, colliders: &self.colliders, dispatcher: &self.dispatcher, materials: &self.materials, shells: &self.shells, dynamic: Some(&self.dynamic) }
    }

    /// First hit along the ray, as [`crate::world::Queries::ray`].
    pub fn ray(&self, origin: [f32; 3], direction: [f32; 3], max_distance: f32, filter: &Filter) -> Option<RayHit> {
        self.view().ray(origin, direction, max_distance, filter)
    }

    /// Every hit along the ray, nearest first, as [`crate::world::Queries::ray_all`].
    pub fn ray_all(&self, origin: [f32; 3], direction: [f32; 3], max_distance: f32, filter: &Filter) -> Vec<RayHit> {
        self.view().ray_all(origin, direction, max_distance, filter)
    }
}

/// `vec3` as the world's query code uses it (game units into rapier's metres).
fn vec3(v: [f32; 3]) -> Vector {
    Vector::new(v[0], v[1], v[2])
}

fn arr3(v: Vector) -> [f32; 3] {
    [v.x, v.y, v.z]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Key, PhysParams, PhysWorld, RefPose};
    use fnv_collide::{CollisionObject, Iso, Motion, Shape};

    fn assert_send<T: Send>() {}

    fn object(motion: Motion, half: f32) -> CollisionObject {
        CollisionObject {
            node: None,
            node_block: 0,
            node_transform: Iso::IDENTITY,
            body_transform: Iso::IDENTITY,
            motion,
            layer: 1,
            mass: 10.0,
            friction: 0.5,
            restitution: 0.0,
            shape: Shape::Box { half_extents: [half; 3] }.into(),
            shell: 0.0,
            material: None,
            wind: false,
        }
    }

    fn pose(id: u32, position: [f32; 3]) -> RefPose {
        RefPose { form_id: id, position, rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], scale: 1.0 }
    }

    #[test]
    fn a_scene_can_cross_to_a_worker() {
        assert_send::<QueryScene>();
    }

    /// The scene is published after a step and must answer exactly as the live world does:
    /// same hit, distance, point, normal, material and shell, and the same filter rules.
    #[test]
    fn a_query_scene_answers_as_the_live_world() {
        let mut w = PhysWorld::new(PhysParams { gravity: 0.0, ..Default::default() });
        w.add_ref(&pose(10, [0.0, 0.0, 50.0]), &[object(Motion::Static, 70.0)]);
        w.add_ref(&pose(11, [0.0, 0.0, 200.0]), &[object(Motion::Static, 10.0)]);
        w.add_ref(&pose(12, [100.0, 0.0, 200.0]), &[object(Motion::Dynamic, 10.0)]);
        w.step();
        w.step();
        let scene = w.query_scene();
        let rays = [
            ([0.0, 0.0, 1000.0], [0.0, 0.0, -1.0], 2000.0),
            ([100.0, 0.0, 1000.0], [0.0, 0.0, -1.0], 2000.0),
            ([-1000.0, 0.0, 200.0], [1.0, 0.0, 0.0], 2000.0),
            ([0.0, -1000.0, 200.0], [0.0, 1.0, 0.0], 2000.0),
            ([0.0, 1000.0, 1000.0], [0.0, 0.0, -1.0], 2000.0),
        ];
        let filters = [
            Filter::default(),
            Filter { no_terrain: true, ..Default::default() },
            Filter { no_dynamic: true, ..Default::default() },
            Filter { no_actors: true, ..Default::default() },
            Filter::excluding(Key::Ref(11)),
        ];
        for (a, b, max) in rays {
            for f in &filters {
                let live = w.queries().ray(a, b, max, f);
                let copy = scene.ray(a, b, max, f);
                assert_eq!(live, copy, "ray {a:?} -> {b:?} filter {f:?}");
                let live_all = w.queries().ray_all(a, b, max, f);
                let copy_all = scene.ray_all(a, b, max, f);
                assert_eq!(live_all, copy_all, "ray_all {a:?} -> {b:?} filter {f:?}");
            }
        }
    }

    /// The publish's main-thread cost at a Goodsprings-sized collider set (the report's
    /// budget is 50–150 µs for 0.7–1.4k colliders). Not an assertion: the number goes to
    /// the log of `cargo test -- --nocapture`.
    #[test]
    fn publishing_a_scene_of_1200_colliders_is_cheap() {
        let mut w = PhysWorld::new(PhysParams { gravity: 0.0, ..Default::default() });
        for i in 0..1200u32 {
            w.add_ref(&pose(0x1000 + i, [(i % 40) as f32 * 100.0, (i / 40) as f32 * 100.0, 0.0]), &[object(Motion::Static, 20.0)]);
        }
        w.step();
        let t = std::time::Instant::now();
        let scene = w.query_scene();
        let ms = t.elapsed().as_secs_f64() * 1e3;
        eprintln!("query scene: {} colliders, {} bodies, {ms:.3} ms", scene.colliders(), scene.bodies());
        assert!(scene.colliders() >= 1200);
    }
}
