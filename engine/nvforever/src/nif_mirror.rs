//! The drawn nodes for JIP's NIF block functions (fnv_game::nif_blocks;
//! docs/design/nif-blocks.md): each frame the scripts' node changes are applied to the
//! entities of the reference they name, and the node tree of every reference a script
//! asked about is told back. A reference's root is its actor rig (each player model
//! separately, `PlayerBody::script_rig`), told as the skeleton's root node
//! (`Scene Root` [observed: the original's head parents end there, #2132]), else the
//! topmost entity drawing it. A shape's NiMaterialProperty values (JIP's Get/SetMaterialPropertyValue)
//! are read from the reference's model file, once per model, with the scripts' changes
//! over them; a change draws the shape with its own copy of the material. The vertices of
//! the shapes a script asked for (SUP's NifBlockGetVerticles) are told back each frame.
//! A created item drawn as flat shapes (`nvf_play::dropped`, a weapon on the ground) has
//! no node entities: its tree is told from its model file (names, parents, local
//! transforms), with the scripts' set transforms over it (#2132).

use crate::limbs::ActorRig;
use bevy::prelude::*;
use bevy::camera::primitives::Aabb;
use fnv_game::nif_blocks::{ModelView, NodeInfo, SceneEdit, SceneIdentity, SceneNode, SceneTarget};
use fnv_sim::FormId;
use nvf_assets::{GameData, NifHidden, NifMaterial};
use nvf_play::script::ScriptState;
use nvf_play::RefVisual;
use std::borrow::Cow;
use std::collections::HashMap;

pub struct NifMirrorPlugin;

#[path = "nif_attach_model_probe.rs"]
mod attach_model_probe;

impl Plugin for NifMirrorPlugin {
    fn build(&self, app: &mut App) {
        attach_model_probe::install(app);
        crate::nif_attachments::install(app);
        // In `PlaySet::Sync`, at the end of `Update`: the nodes it edits are propagated in
        // `PostUpdate` as before, and the runtime can go to the simulation worker after it
        // (the mirror reads and writes `Game`; nothing in `PostUpdate` may).
        app.add_systems(Update, (crate::nif_attachments::produce, mirror).chain().in_set(nvf_play::PlaySet::Sync));
    }
}

/// What the mirror keeps between frames: the references it logged, the held transforms,
/// the models' material values, the scripts' material values and the shapes drawn with
/// their own material since.
#[derive(Default)]
struct Memory {
    logged: std::collections::HashSet<u32>,
    // File-only models retain the explicitly legacy name-based contract.
    held: HashMap<(u32, ModelView, String), Held>,
    // Entity-backed edits live only as long as this exact model and node.
    bound_held: HashMap<(u32, ModelView, SceneIdentity), OrderedHeld>,
    // Cold writes wait by name, pin the first available model, then promote once; a name
    // absent from a published model expires after a few publications
    // (docs/spec-notes/nif-held-node-lifetime.md).
    pending_held: HashMap<(u32, ModelView, String), PendingHeld>,
    /// Publications (one per entity-backed tree told) of each reference's model.
    publishes: HashMap<(u32, ModelView), u64>,
    /// Publication epoch through which a structural edit keeps missing names waiting.
    structural: HashMap<(u32, ModelView), u64>,
    /// Frames a `held` group has had neither a flat item nor a drawn root (the prune grace).
    held_orphan: HashMap<(u32, ModelView), u8>,
    /// The walked entities (and parents) of each model's last publication, when every
    /// walked node was readable: the in-place update's node-list identity.
    walks: HashMap<(u32, ModelView), Vec<(Entity, Option<usize>)>>,
    /// Publications left to rebuild after a structural edit changes names, order or identity.
    dirty: HashMap<(u32, ModelView), u8>,
    /// Test-only count of in-place publications and rebuilds per model.
    #[cfg(test)]
    in_place: HashMap<(u32, ModelView), u64>,
    #[cfg(test)]
    rebuilds: HashMap<(u32, ModelView), u64>,
    edit_order: u64,
    tables: HashMap<String, HashMap<String, [f32; 9]>>,
    /// Script-set materials, by reference and view then published node name.
    materials: HashMap<(u32, ModelView), HashMap<String, [f32; 9]>>,
    owned: HashMap<Entity, Handle<NifMaterial>>,
    attachment_materials: HashMap<Entity, [f32; 9]>,
    /// Each model's shapes' NiAlphaProperty and NiStencilProperty values, by shape name.
    props: HashMap<String, HashMap<String, Props>>,
    /// Each model's node tree as its file holds it, for items drawn as flat shapes.
    files: HashMap<String, Vec<FileNode>>,
}

/// A node of a model file: its name, its parent's index, its local transform.
#[derive(Clone)]
struct FileNode {
    name: String,
    parent: Option<usize>,
    translation: Vec3,
    rotation: Quat,
    scale: f32,
}

/// A model file's nodes and shapes (under meshes), depth first from its root, children in
/// stored order, as `walk` tells drawn ones.
fn file_tree(data: &GameData, model: &str) -> Vec<FileNode> {
    let mut out = Vec::new();
    if model.is_empty() {
        return out;
    }
    let Some(bytes) = data.read(&format!("meshes\\{model}")) else { return out };
    let Ok(file) = fnv_nif::NifFile::parse(&bytes, Some(&data.schema)) else { return out };
    let dec = fnv_nif::scene::Decoded::new(&file, &bytes, &data.schema);
    let objects = fnv_nif::scene::scene_objects(&file, &dec);
    let by_block: HashMap<usize, &fnv_nif::scene::SceneObject> = objects.iter().map(|o| (o.block, o)).collect();
    let mut stack: Vec<(usize, Option<usize>)> = objects.iter().filter(|o| o.parent.is_none()).map(|o| (o.block, None)).rev().collect();
    let mut seen = std::collections::HashSet::new();
    while let Some((b, parent)) = stack.pop() {
        let Some(o) = by_block.get(&b).filter(|_| seen.insert(b)) else { continue };
        let t = &o.transform;
        // The stored rows taken as columns: the angles the original reads of a file's node
        // [observed: GetNifBlockRotation of the 10mm pistol's ProjectileNode, 90 0 90, is
        // this matrix's; the transpose nvf_assets::nif_spawn draws with gives its inverse].
        let m = Mat3::from_cols_array(&t.rotation);
        let at = out.len();
        out.push(FileNode { name: o.name.clone().unwrap_or_default(), parent, translation: Vec3::from_array(t.translation), rotation: Quat::from_mat3(&m), scale: t.scale });
        stack.extend(o.children.iter().rev().map(|&c| (c, Some(at))));
    }
    out
}

/// A shape's alpha (flags, threshold) and stencil (flags, reference, mask) properties.
type Props = (Option<[f32; 2]>, Option<[f32; 3]>);

/// Each named shape's NiAlphaProperty and NiStencilProperty values in a model file (under
/// meshes), for JohnnyGuitar's Get…PropertyValue [documented: nif.xml's fields;
/// hypothesis: the functions' item order is the fields'].
fn property_table(data: &GameData, model: &str) -> HashMap<String, Props> {
    let mut out: HashMap<String, Props> = HashMap::new();
    if model.is_empty() {
        return out;
    }
    let Some(bytes) = data.read(&format!("meshes\\{model}")) else { return out };
    let Ok(file) = fnv_nif::NifFile::parse(&bytes, Some(&data.schema)) else { return out };
    let dec = fnv_nif::scene::Decoded::new(&file, &bytes, &data.schema);
    for i in 0..file.blocks.len() {
        let Some(s) = dec.get(i as i32) else { continue };
        let Some(name) = s.text("name").filter(|n| !n.is_empty()) else { continue };
        for &r in s.refs("properties").unwrap_or_default() {
            let (Some(b), Some(p)) = (file.blocks.get(r as usize), dec.get(r)) else { continue };
            let int = |k: &str| p.int(k).map(|v| v as f32);
            let e = out.entry(name.to_string()).or_default();
            match b.type_name.as_str() {
                "NiAlphaProperty" => e.0 = Some([int("flags").unwrap_or(0.0), int("threshold").unwrap_or(0.0)]),
                "NiStencilProperty" => {
                    let reference = int("stencil_ref").or_else(|| int("stencil_reference")).unwrap_or(0.0);
                    let mask = int("stencil_mask").unwrap_or(0.0);
                    e.1 = Some([int("flags").unwrap_or(0.0), reference, mask]);
                }
                _ => {}
            }
        }
    }
    out
}

/// The world-space bounding sphere of `node` and what lies under it: of its shapes'
/// boxes, or the node's own place (radius 0) without any.
fn node_bound(at: usize, tree: &[(Entity, Option<usize>)], globals: &Query<&GlobalTransform>, boxes: &Query<&Aabb>) -> Option<[f32; 4]> {
    let mut spheres: Vec<(Vec3, f32)> = Vec::new();
    for (k, (e, _)) in tree.iter().enumerate() {
        // k under `at` (or `at` itself).
        let mut up = Some(k);
        let mut under = false;
        while let Some(i) = up {
            if i == at {
                under = true;
                break;
            }
            up = tree[i].1;
        }
        if !under {
            continue;
        }
        if let (Ok(b), Ok(g)) = (boxes.get(*e), globals.get(*e)) {
            let c = g.transform_point(Vec3::from(b.center));
            let s = g.compute_transform().scale.abs().max_element();
            spheres.push((c, Vec3::from(b.half_extents).length() * s));
        }
    }
    let own = globals.get(tree.get(at)?.0).ok()?.translation();
    let (centre, radius) = if spheres.is_empty() {
        (own, 0.0)
    } else {
        let (lo, hi) = spheres.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), (c, r)| (lo.min(*c - *r), hi.max(*c + *r)));
        let mid = (lo + hi) / 2.0;
        (mid, spheres.iter().map(|(c, r)| c.distance(mid) + r).fold(0.0, f32::max))
    };
    let g = nvf_play::space::to_game(centre);
    Some([g[0], g[1], g[2], radius])
}

/// What the mirror reads beside the nodes: their places in the world and boxes (bounds),
/// and the particle systems.
type Extra<'w, 's> = (Query<'w, 's, &'static GlobalTransform>, Query<'w, 's, &'static Aabb>, Option<ResMut<'w, crate::particles::Particles>>, Option<Res<'w, crate::world::WorldData>>);

/// Each named shape's NiMaterialProperty values in a model file (under meshes), in
/// GetMaterialPropertyValue's order: specular R G B, emissive R G B, glossiness, alpha,
/// emissive mult [documented: the page's value IDs; the fields: nif.xml
/// NiMaterialProperty]. The emissive mult is 1 in files without it.
fn material_table(data: &GameData, model: &str) -> HashMap<String, [f32; 9]> {
    let mut out = HashMap::new();
    if model.is_empty() {
        return out;
    }
    let Some(bytes) = data.read(&format!("meshes\\{model}")) else { return out };
    let Ok(file) = fnv_nif::NifFile::parse(&bytes, Some(&data.schema)) else { return out };
    let dec = fnv_nif::scene::Decoded::new(&file, &bytes, &data.schema);
    for i in 0..file.blocks.len() {
        let Some(s) = dec.get(i as i32) else { continue };
        let Some(name) = s.text("name").filter(|n| !n.is_empty()) else { continue };
        for &r in s.refs("properties").unwrap_or_default() {
            if !file.blocks.get(r as usize).is_some_and(|b| b.type_name == "NiMaterialProperty") {
                continue;
            }
            let Some(m) = dec.get(r) else { continue };
            let c = |f: &str| m.floats(f).filter(|v| v.len() >= 3).map_or([0.0; 3], |v| [v[0], v[1], v[2]]);
            let (sp, em) = (c("specular_color"), c("emissive_color"));
            let v = [sp[0], sp[1], sp[2], em[0], em[1], em[2], m.float("glossiness").unwrap_or(0.0), m.float("alpha").unwrap_or(1.0), m.float("emissive_mult").unwrap_or(1.0)];
            out.entry(name.to_string()).or_insert(v);
        }
    }
    out
}

/// A shape's material drawn with these values: the specular tint, the emitted light
/// (colour times mult), the roughness of the glossiness, the alpha [hypothesis: the
/// spawn's own display tuning of the emitted light is not redone here].
fn set_material(m: &mut NifMaterial, v: &[f32; 9]) {
    m.base.specular_tint = Color::linear_rgb(v[0], v[1], v[2]);
    m.base.emissive = LinearRgba::rgb(v[3] * v[8], v[4] * v[8], v[5] * v[8]);
    m.base.perceptual_roughness = nvf_assets::nif_spawn::gloss_roughness(v[6]);
    m.base.base_color.set_alpha(v[7].clamp(0.0, 1.0));
}

/// A node transform a script set, held over the animation.
#[derive(Clone, Copy, Default)]
struct Held {
    translation: Option<Vec3>,
    rotation: Option<Quat>,
    scale: Option<f32>,
}

/// Publications a cold name may stay missing after its first model is pinned. Two cover
/// the deferred `Insert`/`Attach` command from the write's own frame plus its application;
/// a structural edit resets the count while it is in flight.
const PENDING_GRACE_PUBLICATIONS: u8 = 2;
/// Publications a structural edit keeps missing names alive for (streamed `AttachModel`).
const STRUCTURAL_GRACE_PUBLICATIONS: u64 = 8;
/// Safety valves, not policy: a script with more simultaneously pending node names per
/// model than this, or a session with more than the total, is pathological.
const PENDING_PER_VIEW: usize = 64;
const PENDING_TOTAL: usize = 4096;
/// Frames a flat item's held transforms survive after its drawing disappears, so a
/// one-frame flat-to-entity transition does not lose them.
const HELD_ORPHAN_FRAMES: u8 = 2;

#[derive(Default)]
struct PendingHeld {
    model: Option<u64>,
    value: OrderedHeld,
    /// Publications of `model` seen since the write; 0 while no model exists.
    tries: u8,
    /// The last publication epoch this entry was tested against.
    at: u64,
}

/// Bound the cold-hold table: a safety valve, never a lifetime rule. Keeps the newest
/// [`PENDING_PER_VIEW`] names of each model, then the newest [`PENDING_TOTAL`] overall,
/// by each entry's latest property order.
fn trim_pending(pending: &mut HashMap<(u32, ModelView, String), PendingHeld>) {
    let oldest = |p: &PendingHeld| p.value.order.into_iter().max().unwrap_or(0);
    if pending.len() > PENDING_PER_VIEW {
        let mut groups: HashMap<(u32, ModelView), Vec<(u64, (u32, ModelView, String))>> = HashMap::new();
        for (key, p) in pending.iter() {
            groups.entry((key.0, key.1)).or_default().push((oldest(p), key.clone()));
        }
        for (_, mut entries) in groups {
            if entries.len() > PENDING_PER_VIEW {
                entries.sort_by_key(|(order, _)| *order);
                let excess = entries.len() - PENDING_PER_VIEW;
                for (_, key) in entries.into_iter().take(excess) {
                    pending.remove(&key);
                }
            }
        }
    }
    if pending.len() > PENDING_TOTAL {
        let mut entries: Vec<(u64, (u32, ModelView, String))> = pending.iter().map(|(k, p)| (oldest(p), k.clone())).collect();
        entries.sort_by_key(|(order, _)| *order);
        let excess = entries.len() - PENDING_TOTAL;
        for (_, key) in entries.into_iter().take(excess) {
            pending.remove(&key);
        }
    }
}

/// Per-property chronology matters when different pending names later resolve to
/// one node, or an old pending request meets a newer already-bound request.
#[derive(Clone, Copy, Default)]
struct OrderedHeld {
    value: Held,
    order: [u64; 3],
}

pub(crate) type Visuals<'w, 's> = Query<'w, 's, (Entity, &'static RefVisual, Option<&'static ChildOf>), crate::lights::NotLightSource>;

/// Distinguish an explicit NIF rename from factory entity labels on actor roots.
/// The marker dies with the entity; it is not a FormId/name override for a new rig.
#[derive(Component)]
pub(crate) struct RenamedNifNode;

pub(crate) type NodeQuery<'w, 's> = Query<'w, 's, (Option<&'static Name>, &'static mut Transform, Option<&'static Children>, Has<NifHidden>, Has<RenamedNifNode>, Option<&'static crate::nif_attachments::AttachedNode>)>;

/// The actors' rigs and both built player models.
pub(crate) type Rigs<'w, 's> = (Query<'w, 's, (Entity, &'static ActorRig)>, Option<Res<'w, crate::player_body::PlayerBody>>);

pub(crate) fn concrete_view(r: u32, view: ModelView) -> ModelView {
    if r != FormId::PLAYER_REF.0 { ModelView::Reference }
    else if view == ModelView::Reference { ModelView::ThirdPerson }
    else { view }
}

fn selected_player_rig<T>(view: ModelView, third: impl FnOnce() -> Option<T>, first: impl FnOnce() -> Option<T>) -> Option<T> {
    if view == ModelView::FirstPerson { first() } else { third() }
}

/// A reference's rig: its root entity and the rig.
fn rig_of(r: u32, view: ModelView, rigs: &Rigs) -> Option<(Entity, ActorRig)> {
    let (actors, player) = rigs;
    if r == FormId::PLAYER_REF.0 {
        // Player callers resolve the current-view sentinel before selecting a rig.
        if view == ModelView::Reference { return None; }
        return player.as_deref().and_then(|p| selected_player_rig(view, || p.script_rig(false), || p.script_rig(true)));
    }
    actors.iter().find(|(_, a)| a.reference == r).map(|(e, a)| (e, a.clone()))
}

/// The root entity of a reference's drawing.
pub(crate) fn root_of(r: u32, view: ModelView, rigs: &Rigs, visuals: &Visuals) -> Option<Entity> {
    if let Some((e, _)) = rig_of(r, view, rigs) {
        return Some(e);
    }
    if r == FormId::PLAYER_REF.0 { return None; }
    visuals.iter().filter(|(_, v, _)| v.0 == r).find(|(_, _, p)| p.is_none_or(|p| visuals.get(p.parent()).map_or(true, |(_, v, _)| v.0 != r))).map(|(e, _, _)| e)
}

/// A frame's actor-rig and visual-root index: `rig_of` and `root_of` are linear scans,
/// and the mirror asks them once per reference per view. Empty when the frame has no NIF
/// work at all, which is free to build.
#[derive(Default)]
pub(crate) struct Roots {
    actors: HashMap<u32, Entity>,
    visuals: HashMap<u32, Entity>,
}

impl Roots {
    pub(crate) fn new(rigs: &Rigs, visuals: &Visuals) -> Self {
        let mut actors = HashMap::new();
        for (e, a) in rigs.0.iter() {
            actors.entry(a.reference).or_insert(e);
        }
        let mut roots = HashMap::new();
        for (e, v, p) in visuals.iter() {
            if p.is_none_or(|p| visuals.get(p.parent()).map_or(true, |(_, pv, _)| pv.0 != v.0)) {
                roots.entry(v.0).or_insert(e);
            }
        }
        Self { actors, visuals: roots }
    }

    pub(crate) fn rig_of(&self, r: u32, view: ModelView, rigs: &Rigs) -> Option<(Entity, ActorRig)> {
        if r == FormId::PLAYER_REF.0 {
            if view == ModelView::Reference { return None; }
            let player = rigs.1.as_deref()?;
            return selected_player_rig(view, || player.script_rig(false), || player.script_rig(true));
        }
        let e = *self.actors.get(&r)?;
        rigs.0.get(e).ok().map(|(_, a)| (e, a.clone()))
    }

    pub(crate) fn root_of(&self, r: u32, view: ModelView, rigs: &Rigs) -> Option<Entity> {
        if let Some((e, _)) = self.rig_of(r, view, rigs) {
            return Some(e);
        }
        if r == FormId::PLAYER_REF.0 { return None; }
        self.visuals.get(&r).copied()
    }
}

/// The node entities under `root`, depth first, with their parent's index; an actor's
/// root first (its skeleton's root node), the rest under it. Appends to `out`; the caller
/// clears it.
fn walk_into(root: Entity, nodes: &NodeQuery, rig: &RigNames, out: &mut Vec<(Entity, Option<usize>)>) {
    let mut stack: Vec<(Entity, Option<usize>)> = Vec::new();
    let top = if rig.root == Some(root) {
        out.push((root, None));
        Some(0)
    } else {
        None
    };
    if let Ok((_, _, Some(ch), _, _, _)) = nodes.get(root) {
        stack.extend(ch.iter().rev().map(|c| (c, top)));
    }
    while let Some((e, parent)) = stack.pop() {
        let at = out.len();
        out.push((e, parent));
        if let Ok((_, _, Some(ch), _, _, _)) = nodes.get(e) {
            stack.extend(ch.iter().rev().map(|c| (c, Some(at))));
        }
    }
}

fn walk(root: Entity, nodes: &NodeQuery, rig: &RigNames) -> Vec<(Entity, Option<usize>)> {
    let mut out = Vec::new();
    walk_into(root, nodes, rig, &mut out);
    out
}

/// FNV-1a over the ASCII-lower-case bytes: the dedupe's key without a `String` per node.
fn name_hash(name: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        hash ^= u64::from(b.to_ascii_lowercase());
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// A published node's name without its positional dedupe suffix (`Object:0` → `Object`).
fn base_name(name: &str) -> &str {
    name.rsplit_once(':').filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(name, |(base, _)| base)
}

/// An actor's skeleton node names, by entity (its node entities carry no `Name`), and its
/// root entity (named by the skeleton, not by the `Name` the spawn gives it).
#[derive(Default)]
pub(crate) struct RigNames {
    root: Option<Entity>,
    names: HashMap<Entity, String>,
}

pub(crate) fn rig_names(r: u32, view: ModelView, rigs: &Rigs) -> RigNames {
    rig_of(r, view, rigs)
        .map(|(root, a)| RigNames { root: Some(root), names: a.nodes.iter().zip(&a.skel.names).filter_map(|(e, n)| n.clone().map(|n| (*e, n))).collect() })
        .unwrap_or_default()
}

/// A node's name: an actor root's from its skeleton, else its `Name`, else the rig's.
/// Borrowed: only a published `SceneNode` owns it.
fn name_of<'a>(e: Entity, nodes: &'a NodeQuery, rig: &'a RigNames) -> Cow<'a, str> {
    let node = nodes.get(e).ok();
    if let Some(name) = node.as_ref().filter(|n| n.4).and_then(|n| n.0) {
        return Cow::Borrowed(name.as_str());
    }
    if rig.root == Some(e) {
        if let Some(n) = rig.names.get(&e) {
            return Cow::Borrowed(n.as_str());
        }
    }
    match (node.and_then(|n| n.0), rig.names.get(&e)) {
        (Some(n), _) => Cow::Borrowed(n.as_str()),
        (None, Some(n)) => Cow::Borrowed(n.as_str()),
        (None, None) => Cow::Borrowed(""),
    }
}

/// The node of that name under `root`: exactly, else without regard to case.
pub(crate) fn find(root: Entity, name: &str, nodes: &NodeQuery, rig: &RigNames) -> Option<Entity> {
    let all = walk(root, nodes, rig);
    all.iter().map(|(e, _)| *e).find(|&e| name_of(e, nodes, rig).as_ref() == name).or_else(|| all.iter().map(|(e, _)| *e).find(|&e| name_of(e, nodes, rig).as_ref().eq_ignore_ascii_case(name)))
}

type HeldModels = HashMap<(u32, ModelView, String), Held>;

fn remember_transform(view: ModelView, edit: &SceneEdit, held: &mut HeldModels) -> bool {
    match edit {
        SceneEdit::Translation { r, node, v } => {
            held.entry((r.0, view, node.clone())).or_default().translation = Some(Vec3::from(*v));
        }
        SceneEdit::Rotation { r, node, v } => {
            let [x, y, z] = v.map(f32::to_radians);
            held.entry((r.0, view, node.clone())).or_default().rotation = Some(Quat::from_euler(EulerRot::ZYX, z, y, x));
        }
        SceneEdit::Scale { r, node, v } => {
            held.entry((r.0, view, node.clone())).or_default().scale = Some(*v);
        }
        _ => return false,
    }
    true
}

/// Resolve an opaque published identity only inside the actual current model.
/// Entity bits include the generation; live query membership rejects stale rig
/// selections, and ancestry rejects a node moved outside this model subtree.
pub(crate) fn bound_entity(root: Entity, identity: SceneIdentity, nodes: &NodeQuery, rig: &RigNames) -> Option<Entity> {
    if identity.model != root.to_bits() || nodes.get(root).is_err() { return None; }
    walk(root, nodes, rig).into_iter().map(|(e, _)| e)
        .find(|e| e.to_bits() == identity.node && nodes.get(*e).is_ok())
}

fn hold_value(edit: &SceneEdit, held: &mut OrderedHeld, order: u64) -> bool {
    match edit {
        SceneEdit::Translation { v, .. } => {
            held.value.translation = Some(Vec3::from(*v));
            held.order[0] = order;
        }
        SceneEdit::Rotation { v, .. } => {
            let [x, y, z] = v.map(f32::to_radians);
            held.value.rotation = Some(Quat::from_euler(EulerRot::ZYX, z, y, x));
            held.order[1] = order;
        }
        SceneEdit::Scale { v, .. } => {
            held.value.scale = Some(*v);
            held.order[2] = order;
        }
        _ => return false,
    }
    true
}

fn merge_held(target: &mut OrderedHeld, source: OrderedHeld) {
    if source.value.translation.is_some() && source.order[0] > target.order[0] {
        target.value.translation = source.value.translation;
        target.order[0] = source.order[0];
    }
    if source.value.rotation.is_some() && source.order[1] > target.order[1] {
        target.value.rotation = source.value.rotation;
        target.order[1] = source.order[1];
    }
    if source.value.scale.is_some() && source.order[2] > target.order[2] {
        target.value.scale = source.value.scale;
        target.order[2] = source.order[2];
    }
}

fn apply_value(entity: Entity, held: Held, nodes: &mut NodeQuery) {
    if let Ok(mut t) = nodes.get_mut(entity) {
        if let Some(v) = held.translation { t.1.translation = v; }
        if let Some(q) = held.rotation { t.1.rotation = q; }
        if let Some(s) = held.scale { t.1.scale = Vec3::splat(s); }
    }
}

fn apply_held(root: Entity, node: &str, held: Held, nodes: &mut NodeQuery, rig: &RigNames) {
    if let Some(mut t) = find(root, node, nodes, rig).and_then(|e| nodes.get_mut(e).ok()) {
        if let Some(v) = held.translation { t.1.translation = v; }
        if let Some(q) = held.rotation { t.1.rotation = q; }
        if let Some(s) = held.scale { t.1.scale = Vec3::splat(s); }
    }
}

/// The material side of [`mirror`]: the data files, the shapes' materials, the assets.
type Materials<'w, 's> = (Option<Res<'w, GameData>>, Query<'w, 's, (&'static MeshMaterial3d<NifMaterial>, Option<&'static nvf_assets::nif_material::MaterialOverride>)>, Option<ResMut<'w, Assets<NifMaterial>>>);

/// The roots of created items (`nvf_play::dropped`) and the entities with children: an
/// item whose shapes hang straight from its root is drawn flat.
type Dropped<'w, 's> = (Query<'w, 's, (&'static nvf_play::dropped::DroppedRoot, Option<&'static nvf_play::dropped::DroppedModel>, Option<&'static Children>)>, Query<'w, 's, (), With<Children>>);

/// The model of `r` when it is a created item drawn as flat shapes (no node entities).
fn drawn_flat(r: u32, (roots, nested): &Dropped) -> Option<String> {
    roots.iter().find(|(d, _, ch)| d.0 == r && ch.is_some_and(|c| c.iter().all(|e| !nested.contains(e)))).map(|(_, m, _)| {
        // The drop's path is under meshes already; the tables here take it without.
        let m = m.map(|m| m.0.as_str()).unwrap_or_default();
        m.get(..7).filter(|p| p.eq_ignore_ascii_case("meshes\\")).map_or(m, |_| &m[7..]).to_string()
    })
}

/// The shapes' meshes, for SUP's NifBlockGetVerticles.
type Shapes<'w, 's> = (Query<'w, 's, &'static Mesh3d>, Option<Res<'w, Assets<Mesh>>>);

#[allow(clippy::too_many_arguments)]
fn mirror(
    mut script: Option<ResMut<ScriptState>>,
    rigs: Rigs,
    visuals: Visuals,
    parents: Query<&ChildOf>,
    nodes: NodeQuery,
    commands: Commands,
    mut mem: Local<Memory>,
    materials: Materials,
    shapes: Shapes,
    extra: Extra,
    dropped: Dropped,
) {
    let Some(rt) = script.as_deref_mut().and_then(|s| s.rt.as_mut()) else { return };
    mirror_game(&mut rt.game, rigs, visuals, parents, nodes, commands, &mut mem, materials, shapes, extra, dropped);
}

/// The real mirror producer, separated from ScriptState acquisition so authored
/// CPU controls can exercise the PlayerBody-to-script-to-ECS pipeline without a
/// game-data loader or renderer. This is also the production mirror's implementation.
#[allow(clippy::too_many_arguments)]
fn mirror_game(
    game: &mut fnv_game::game::Game<'_>,
    rigs: Rigs,
    visuals: Visuals,
    parents: Query<&ChildOf>,
    mut nodes: NodeQuery,
    mut commands: Commands,
    mem: &mut Memory,
    (data, drawn, mut assets): Materials,
    (shapes, meshes): Shapes,
    (globals, boxes, mut particles, world): Extra,
    dropped: Dropped,
) {
    let Memory { logged, held, bound_held, pending_held, publishes, structural, held_orphan, walks, dirty, #[cfg(test)] in_place, #[cfg(test)] rebuilds, edit_order, tables, materials, owned, attachment_materials, props, files } = mem;
    game.scene.use_separate_player_models();
    let _edits = bevy::log::info_span!("nif_mirror.edits").entered();
    let edits = game.scene.take_targeted_edits();
    // The trees of the references scripts asked about.
    // Once scripts use the NIF functions (a reference was asked about; the set never
    // shrinks), the player's tree and those of references scripts created (actors placed
    // with PlaceAtMe, dropped items) are told every frame, watched or not: the original
    // has their 3D at once, so a script's first read finds it [observed: the nif-blocks
    // set's first reads of the player, of Doc's copy and of the pistol, #2132]. Any other
    // reference is told from the frame after a script first asks about it. A game whose
    // scripts never use them walks no tree here.
    let mut watched: Vec<FormId> = game.scene.watched().collect();
    if !watched.is_empty() {
        let created = rigs.0.iter().map(|(_, a)| a.reference).filter(|r| r >> 24 == 0xFF).chain(dropped.0.iter().map(|(d, _, _)| d.0));
        for r in std::iter::once(FormId::PLAYER_REF.0).chain(created).map(FormId) {
            if !watched.contains(&r) {
                watched.push(r);
            }
        }
    }
    // No edits, holds or watched references: no root lookup this frame, so an index over
    // the cell's actors and visuals would be pure cost.
    let roots = if edits.is_empty() && held.is_empty() && pending_held.is_empty() && bound_held.is_empty() && watched.is_empty() {
        Roots::default()
    } else {
        Roots::new(&rigs, &visuals)
    };
    let mut edits_rest = Vec::new();
    for queued in edits {
        let (view, edit) = queued.edit.into_model();
        let r = match &edit {
            SceneEdit::Translation { r, .. } | SceneEdit::Rotation { r, .. } | SceneEdit::Scale { r, .. }
            | SceneEdit::Flags { r, .. } | SceneEdit::ChildFlags { r, .. } | SceneEdit::Rename { r, .. }
            | SceneEdit::Remove { r, .. } | SceneEdit::Insert { r, .. } | SceneEdit::Attach { r, .. } | SceneEdit::Light { r, .. }
            | SceneEdit::Material { r, .. } | SceneEdit::Particle { r, .. } => *r,
            SceneEdit::ForModel { .. } => continue,
        };
        let view = concrete_view(r.0, view);
        // A structural edit changes the published tree's names, order or identity: rebuild
        // for a couple of publications, so deferred commands and streamed attachments land.
        // It also keeps an absent name's hold alive while it is in flight.
        if matches!(&edit, SceneEdit::Rename { .. } | SceneEdit::Insert { .. } | SceneEdit::Remove { .. }
            | SceneEdit::Attach { .. } | SceneEdit::Light { .. })
        {
            let key = (r.0, view);
            let now = publishes.get(&key).copied().unwrap_or(0);
            structural.insert(key, now.saturating_add(STRUCTURAL_GRACE_PUBLICATIONS));
            dirty.insert(key, 2);
        }
        // File-only publications deliberately keep their original legacy contract:
        // transforms are remembered even when no RefVisual root can be resolved,
        // and non-transforms still reach the original name-based handlers below.
        // A reference drawn as a flat item has no node entities at all, so its TRS is
        // always name-held: it never waits in `pending_held` (whose root is an entity).
        if drawn_flat(r.0, &dropped).is_some() {
            if !remember_transform(view, &edit, held) { edits_rest.push((view, edit, None)); }
            continue;
        }
        // Never wrap chronology and let an old entity request beat a later one.
        // The file-only legacy route above keeps its existing behavior.
        let Some(order) = edit_order.checked_add(1) else { continue };
        *edit_order = order;
        let root = roots.root_of(r.0, view, &rigs);
        if matches!(queued.target, SceneTarget::Legacy | SceneTarget::Model(_)) {
            let captured = match queued.target { SceneTarget::Model(model) => Some(model), _ => None };
            if captured.is_some_and(|model| root.is_none_or(|root| root.to_bits() != model || nodes.get(root).is_err())) {
                continue;
            }
            let name = match &edit {
                SceneEdit::Translation { node, .. } | SceneEdit::Rotation { node, .. }
                | SceneEdit::Scale { node, .. } => Some(node),
                _ => None,
            };
            if let Some(name) = name {
                let model = captured.or_else(|| root.filter(|root| nodes.get(*root).is_ok()).map(Entity::to_bits));
                let pending = pending_held.entry((r.0, view, name.clone())).or_default();
                // Acquiring the first root must retain the other TRS components
                // requested while cold. An explicit request in a new model replaces
                // a pending value from the old model; absence never unpins one.
                if let Some(model) = model {
                    if pending.model.is_some_and(|old| old != model) {
                        pending.value = OrderedHeld::default();
                        pending.tries = 0;
                    }
                    if pending.model != Some(model) {
                        // The next publication is this write's first chance, not a miss.
                        pending.at = publishes.get(&(r.0, view)).copied().unwrap_or(0);
                    }
                    pending.model = Some(model);
                }
                hold_value(&edit, &mut pending.value, order);
                continue;
            }
            // Main's prepublication structural edits are consume-once name lookups
            // on an already drawn root, never deferred destructive requests.
            if root.is_some() { edits_rest.push((view, edit, None)); }
            continue;
        }
        let Some(root) = root else { continue };
        let rig = rig_names(r.0, view, &rigs);
        let entity = match queued.target {
            SceneTarget::Node(identity) => {
                let Some(entity) = bound_entity(root, identity, &nodes, &rig) else { continue };
                if matches!(&edit, SceneEdit::Translation { .. } | SceneEdit::Rotation { .. } | SceneEdit::Scale { .. }) {
                    hold_value(&edit, bound_held.entry((r.0, view, identity)).or_default(), order);
                    continue;
                }
                entity
            }
            SceneTarget::Legacy | SceneTarget::Model(_) | SceneTarget::Missing => continue,
        };
        edits_rest.push((view, edit, Some(entity)));
    }
    for (view, edit, entity) in edits_rest {
        let r = match &edit {
            SceneEdit::Translation { r, .. } | SceneEdit::Rotation { r, .. } | SceneEdit::Scale { r, .. } | SceneEdit::Flags { r, .. } | SceneEdit::ChildFlags { r, .. } | SceneEdit::Rename { r, .. } | SceneEdit::Remove { r, .. } | SceneEdit::Insert { r, .. } | SceneEdit::Attach { r, .. } | SceneEdit::Light { r, .. } | SceneEdit::Material { r, .. } | SceneEdit::Particle { r, .. } => *r,
            SceneEdit::ForModel { .. } => continue,
        };
        let Some(root) = root_of(r.0, view, &rigs, &visuals) else { continue };
        let rig = rig_names(r.0, view, &rigs);
        // Cold compatibility and the legacy file path resolve once by name/index. Keeping
        // an absent entity is significant: particle/material handlers historically
        // did work before or without finding a concrete shape.
        let entity = entity.or_else(|| match &edit {
            SceneEdit::ChildFlags { node, child, .. } => find(root, node, &nodes, &rig)
                .and_then(|p| nodes.get(p).ok().and_then(|(_, _, ch, _, _, _)| ch.and_then(|c| c.iter().nth(*child)))),
            SceneEdit::Insert { target, .. } | SceneEdit::Attach { target, .. } | SceneEdit::Light { target, .. } => find(root, target, &nodes, &rig),
            SceneEdit::Flags { node, .. } | SceneEdit::Rename { node, .. }
            | SceneEdit::Remove { node, .. } | SceneEdit::Material { node, .. }
            | SceneEdit::Particle { node, .. } => find(root, node, &nodes, &rig),
            _ => None,
        });
        match edit {
            SceneEdit::ForModel { .. } => {}
            SceneEdit::Translation { .. } | SceneEdit::Rotation { .. } | SceneEdit::Scale { .. } => {}
            // Published ChildFlags captures the actual child identity; the cold
            // compatibility branch resolves its name/index once above.
            SceneEdit::Flags { flags, .. } | SceneEdit::ChildFlags { flags, .. } => {
                if let Some(entity) = entity {
                    if flags & 1 != 0 {
                        commands.entity(entity).insert((NifHidden, Visibility::Hidden));
                    } else {
                        commands.entity(entity).remove::<NifHidden>().insert(Visibility::Inherited);
                    }
                }
            }
            SceneEdit::Rename { node, to, .. } => {
                if let Some(entity) = entity {
                    commands.entity(entity).insert((Name::new(to.clone()), RenamedNifNode));
                    if let Some(value) = held.remove(&(r.0, view, node)) {
                        held.insert((r.0, view, to), value);
                    }
                }
            }
            SceneEdit::Remove { node, .. } => {
                if let Some(entity) = entity {
                    commands.entity(entity).despawn();
                    bound_held.retain(|(reference, model, identity), _| !(*reference == r.0 && *model == view && identity.node == entity.to_bits()));
                }
                held.remove(&(r.0, view, node));
            }
            SceneEdit::Insert { name, as_parent, .. } => {
                let Some(t) = entity else { continue };
                let new = commands.spawn((Name::new(name), Transform::IDENTITY, Visibility::Inherited)).id();
                if as_parent {
                    let above = parents.get(t).map(|p| p.parent()).unwrap_or(root);
                    commands.entity(above).add_child(new);
                    commands.entity(new).add_child(t);
                } else {
                    commands.entity(t).add_child(new);
                }
            }
            // The attachment producer consumed structural registration before this
            // mirror, with a deferred-command barrier before publication.
            SceneEdit::Attach { .. } => {}
            // JIP's AttachLight: a node of that name under the target at the offset, lit
            // by the LIGH's colour, brightness and radius as a muzzle flash's light is
            // (`crate::shot_fx`; docs/spec-notes/ext-unlisted-commands.md §2.1).
            SceneEdit::Light { target, name, light, offset, .. } => {
                let Some(t) = entity else { continue };
                let data = world.as_deref().and_then(|w| fnv_world::lighting::light_data(w.lo, w.schema, light.0));
                let new = commands.spawn((Name::new(name), Transform::from_translation(Vec3::from(offset)), Visibility::Inherited)).id();
                if let Some(l) = data.filter(|l| l.radius > 0.0) {
                    let color = crate::lights::display_color(l.color.map(|b| b as f32 / 255.0));
                    let intensity = crate::lights::lumens(l.fade.max(0.0), crate::sky::light_unit());
                    commands.entity(new).insert(PointLight { color, intensity, range: l.radius, shadow_maps_enabled: false, ..default() });
                    info!("nif mirror: light {:08X} on {:08X}'s {target}, radius {:.0}", light.0, r.0, l.radius);
                }
                commands.entity(t).add_child(new);
            }
            // A placed model's particle system of that name (or emitting from a node of
            // that name), changed while it lives (JohnnyGuitar's SetNiPSysModifierValue).
            SceneEdit::Particle { node, id, v, .. } => {
                // Attached particle simulation is not supplied by this producer;
                // a namesake placed system is not the attached node's owner.
                if entity.is_some_and(|e| nodes.get(e).is_ok_and(|n| n.5.is_some())) { continue; }
                if let Some(p) = particles.as_deref_mut() {
                    for d in crate::particles::placed_systems(p, r.0) {
                        if d.name.eq_ignore_ascii_case(&node) || d.emitter.object.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(&node)) {
                            crate::particles::set_script_value(d, id, v);
                        }
                    }
                }
            }
            // The mirror has the value already; the shape is drawn with its own copy of
            // the material from now on [hypothesis: the original's change is this
            // reference's; the page's note puts an inventory reference's on the base].
            SceneEdit::Material { node, id, v, .. } => {
                // The player's base MODL is not an owned first-person shape source.
                // Refuse this unqualified path instead of borrowing third-person data.
                let attached = entity.and_then(|e| nodes.get(e).ok()).and_then(|n| n.5).cloned();
                let vals = if let Some(attached) = attached {
                    let Some(initial) = attached.material else { continue };
                    let values = attachment_materials.entry(entity.expect("attached entity")).or_insert(initial);
                    values[id] = v;
                    *values
                } else {
                if view == ModelView::FirstPerson { continue; }
                let Some(d) = data.as_deref() else { continue };
                let model = fnv_game::nif_blocks::model_of(game, r).unwrap_or_default();
                let table = tables.entry(model.clone()).or_insert_with(|| material_table(d, &model));
                let base = node.split(':').next().unwrap_or(&node).to_string();
                let Some(&start) = table.get(&node).or_else(|| table.get(&base)) else { continue };
                let vals = materials.entry((r.0, view)).or_default().entry(node.clone()).or_insert(start);
                vals[id] = v;
                *vals
                };
                let Some(e) = entity else { continue };
                let Some(assets) = assets.as_deref_mut() else { continue };
                let Ok((handle, drawing)) = drawn.get(e) else { continue };
                let source = nvf_assets::nif_material::plain_material(&handle.0, drawing);
                match owned.get(&e).filter(|h| *h == source).cloned() {
                    Some(h) => {
                        if let Some(mut m) = assets.get_mut(&h) {
                            set_material(&mut m, &vals);
                        }
                        commands.entity(e).insert(MeshMaterial3d(h));
                    }
                    None => {
                        let Some(mut m) = assets.get(source).cloned() else { continue };
                        set_material(&mut m, &vals);
                        let h = assets.add(m);
                        owned.insert(e, h.clone());
                        commands.entity(e).insert(MeshMaterial3d(h));
                    }
                }
            }
        }
    }
    drop(_edits);
    // Resolve a reference's root and rig once a frame: `rig_names` clones a String per bone,
    // and the holds below asked for it once per entry (hundreds), which the profile showed
    // as most of `nif_mirror.keys`.
    let mut root_cache: HashMap<(u32, ModelView), Option<Entity>> = HashMap::new();
    let mut rig_cache: HashMap<(u32, ModelView), RigNames> = HashMap::new();
    // A file-only hold whose item is gone has no root to apply it to and no future model
    // that could: prune it after a small grace, so a one-frame flat-to-entity transition
    // (or a deferred spawn) cannot lose it. Keyed by the held group, not by entry.
    {
        let mut present: HashMap<(u32, ModelView), bool> = HashMap::new();
        for &(r, view, _) in held.keys() {
            present.entry((r, view)).or_insert_with(|| {
                drawn_flat(r, &dropped).is_some()
                    || roots.root_of(r, view, &rigs).is_some()
            });
        }
        let mut doomed = Vec::new();
        for (&key, &alive) in &present {
            if alive {
                held_orphan.remove(&key);
            } else {
                let n = held_orphan.entry(key).or_insert(0);
                *n = n.saturating_add(1);
                if *n > HELD_ORPHAN_FRAMES {
                    doomed.push(key);
                }
            }
        }
        for key in doomed {
            held_orphan.remove(&key);
            held.retain(|(r, view, _), _| (*r, *view) != key);
        }
    }
    // The held transforms, over this frame's pose.
    let keys: Vec<(u32, ModelView, String)> = held.keys().cloned().collect();
    let _keys = bevy::log::info_span!("nif_mirror.keys").entered();
    for (r, view, node) in keys {
        let root = *root_cache.entry((r, view)).or_insert_with(|| roots.root_of(r, view, &rigs));
        let Some(root) = root else { continue };
        let rig = rig_cache.entry((r, view)).or_insert_with(|| rig_names(r, view, &rigs));
        let h = held[&(r, view, node.clone())];
        apply_held(root, &node, h, &mut nodes, rig);
    }
    structural.retain(|&(r, view), until| *until >= publishes.get(&(r, view)).copied().unwrap_or(0));
    // Name-based startup holds acquire a model as soon as it exists. They may
    // wait for a late child only in that model, then become concrete node holds.
    // A name absent from a model that has been published expires: retaining every
    // never-existing name for the session re-walked ~500 names every frame. A cold
    // reference (no root, or no model pinned yet) waits forever, as the policy says.
    pending_held.retain(|&(r, view, ref name), pending| {
        let root = *root_cache.entry((r, view)).or_insert_with(|| roots.root_of(r, view, &rigs));
        let Some(root) = root else { return pending.model.is_none() };
        if nodes.get(root).is_err() { return pending.model.is_none() }
        let model = root.to_bits();
        if pending.model.is_some_and(|captured| captured != model) { return false }
        let now = publishes.get(&(r, view)).copied().unwrap_or(0);
        if pending.model.is_none() {
            pending.model = Some(model);
            pending.at = now;
        } else if now > pending.at {
            // One try per publication, not per frame; a structural edit for this model
            // restarts the count and keeps it alive while its nodes are still arriving.
            pending.at = now;
            pending.tries = pending.tries.saturating_add(1);
        }
        if structural.get(&(r, view)).is_some_and(|&until| until >= now) {
            pending.tries = 0;
            pending.at = now;
        }
        if pending.tries > PENDING_GRACE_PUBLICATIONS { return false }
        let rig = rig_cache.entry((r, view)).or_insert_with(|| rig_names(r, view, &rigs));
        let Some(entity) = find(root, name, &nodes, rig) else { return true };
        let identity = SceneIdentity { model, node: entity.to_bits() };
        if bound_entity(root, identity, &nodes, rig).is_none() { return true }
        let value = bound_held.entry((r, view, identity)).or_default();
        merge_held(value, pending.value);
        false
    });
    trim_pending(pending_held);
    // An edit holds over animation only while this exact model/node lives. A
    // disappearance, immediate root replacement, child ABA or subtree departure expires it.
    bound_held.retain(|&(r, view, identity), value| {
        let root = *root_cache.entry((r, view)).or_insert_with(|| roots.root_of(r, view, &rigs));
        let Some(root) = root else { return false };
        let rig = rig_cache.entry((r, view)).or_insert_with(|| rig_names(r, view, &rigs));
        let Some(entity) = bound_entity(root, identity, &nodes, rig) else { return false };
        apply_value(entity, value.value, &mut nodes);
        true
    });
    attachment_materials.retain(|e, _| {
        let alive = nodes.get(*e).is_ok_and(|n| n.5.is_some());
        if !alive { owned.remove(e); }
        alive
    });
    drop(_keys);
    let _models = bevy::log::info_span!("nif_mirror.models").entered();
    let mut walk_scratch: Vec<(Entity, Option<usize>)> = Vec::new();
    for r in watched {
        if let Some(model) = drawn_flat(r.0, &dropped) {
            let Some(d) = data.as_deref() else { continue };
            if !files.contains_key(&model) {
                files.insert(model.clone(), file_tree(d, &model));
            }
            let file = &files[&model];
            if !tables.contains_key(&model) {
                tables.insert(model.clone(), material_table(d, &model));
            }
            let table = &tables[&model];
            let mut seen: HashMap<u64, u32> = HashMap::new();
            let materials = materials.get(&(r.0, ModelView::Reference));
            let tree: Vec<SceneNode> = file
                .iter()
                .map(|f| {
                    let n = seen.entry(name_hash(&f.name)).or_insert(0);
                    let shown: Cow<'_, str> = if *n == 0 { Cow::Borrowed(f.name.as_str()) } else { Cow::Owned(format!("{}:{}", f.name, *n - 1)) };
                    *n += 1;
                    let h = held.get(&(r.0, ModelView::Reference, shown.as_ref().to_string())).copied().unwrap_or_default();
                    let (z, y, x) = h.rotation.unwrap_or(f.rotation).to_euler(EulerRot::ZYX);
                    let material = materials.and_then(|m| m.get(shown.as_ref())).or_else(|| table.get(&f.name)).copied();
                    SceneNode {
                        name: shown.into_owned(),
                        parent: f.parent,
                        translation: h.translation.unwrap_or(f.translation).to_array(),
                        rotation: [x.to_degrees(), y.to_degrees(), z.to_degrees()],
                        scale: h.scale.unwrap_or(f.scale),
                        flags: 0,
                        material,
                        info: None,
                    }
                })
                .collect();
            if logged.insert(r.0 ^ 0x4000_0000) {
                info!("nif mirror: {:08X} told from its model file {model:?} (drawn flat), {} nodes, first {:?}", r.0, tree.len(), tree.iter().take(4).map(|n| n.name.as_str()).collect::<Vec<_>>());
            }
            game.scene.set_tree(r, tree);
            continue;
        }
        let views: &[ModelView] = if r == FormId::PLAYER_REF {
            &[ModelView::ThirdPerson, ModelView::FirstPerson]
        } else { &[ModelView::Reference] };
        for &view in views {
            let key = (r.0, view);
            let Some(root) = *root_cache.entry(key).or_insert_with(|| roots.root_of(r.0, view, &rigs)) else {
                if logged.insert(r.0) {
                    info!("nif mirror: {:08X} watched, not drawn", r.0);
                }
                game.scene.forget_model(r, view);
                continue;
            };
            // A rig resource can outlive the root's drawable Transform query.
            // Observing that absence must not publish authority for a later node.
            if nodes.get(root).is_err() {
                game.scene.forget_model(r, view);
                continue;
            }
            let rig = rig_cache.entry(key).or_insert_with(|| rig_names(r.0, view, &rigs));
            // Per-view cache keys do not establish per-view file ownership. Until
            // the first-person model's actual shape source is supplied, metadata
            // from MODL/placed systems of the reference is unavailable for that rig.
            let model = if view == ModelView::FirstPerson { None }
                else { fnv_game::nif_blocks::model_of(game, r) };
            // Borrow the cached tables: they were cloned whole for every watched model on
            // every frame, which is what the profile shows as most of `nif_mirror::mirror`.
            // A `&str` lookup avoids a model String per reference per frame.
            let table = match (data.as_deref(), model.as_deref()) {
                (Some(d), Some(model)) => {
                    if !tables.contains_key(model) {
                        tables.insert(model.to_string(), material_table(d, model));
                    }
                    Some(&tables[model])
                }
                _ => None,
            };
            let props = match (data.as_deref(), model.as_deref()) {
                (Some(d), Some(model)) => {
                    if !props.contains_key(model) {
                        props.insert(model.to_string(), property_table(d, model));
                    }
                    Some(&props[model])
                }
                _ => None,
            };
            let systems: Vec<(String, Option<String>, [f32; 21])> = if view == ModelView::FirstPerson { Vec::new() } else { particles
                .as_deref_mut()
                .map(|p| crate::particles::placed_systems(p, r.0).into_iter().map(|d| (d.name.clone(), d.emitter.object.clone(), crate::particles::script_values(d))).collect())
                .unwrap_or_default() };
            let _tree = bevy::log::info_span!("nif_mirror.tree").entered();
            walk_scratch.clear();
            walk_into(root, &nodes, rig, &mut walk_scratch);
            let bounds = game.scene.bounds_wanted(r, view);
            // The published tree is index-aligned with the walk whenever the list and
            // parents are identical and no structural edit is in flight: update transforms,
            // flags, material and the existing `Box<NodeInfo>` in place, keeping names.
            let reusable = dirty.get(&key).is_none()
                && game.scene.identified_model_for(r, view) == Some(root.to_bits())
                && walks.get(&key).is_some_and(|old| old.as_slice() == walk_scratch.as_slice())
                // The cached list was published only when every node was readable; a node
                // that lost its query components since then must be dropped by a rebuild.
                && walk_scratch.iter().all(|(e, _)| nodes.get(*e).is_ok());
            if reusable {
                let model = root.to_bits();
                let updated = game.scene.update_identified_model_for(r, view, model, walk_scratch.len(), |tree| {
                    for (k, ((e, _), node)) in walk_scratch.iter().zip(tree.iter_mut()).enumerate() {
                        let Ok((_, t, _, hidden, _, attached)) = nodes.get(*e) else { continue };
                        let name = node.name.as_str();
                        let base = base_name(name);
                        let (z, y, x) = t.rotation.to_euler(EulerRot::ZYX);
                        let material = if let Some(attached) = attached { attachment_materials.get(e).copied().or(attached.material) }
                            else if view == ModelView::FirstPerson { None }
                            else { materials.get(&(r.0, view)).and_then(|m| m.get(name))
                                .or_else(|| table.and_then(|t| t.get(name).or_else(|| t.get(base)))).copied() };
                        let (alpha, stencil) = attached.map(|n| (n.source.alpha, n.source.stencil))
                            .unwrap_or_else(|| props.and_then(|p| p.get(name).or_else(|| p.get(base))).copied().unwrap_or_default());
                        let emitter = if attached.is_some() { None } else {
                            systems.iter().find(|(n, o, _)| n.eq_ignore_ascii_case(name) || o.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(name))
                                || n.eq_ignore_ascii_case(base) || o.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(base))).map(|s| s.2)
                        };
                        node.translation = t.translation.to_array();
                        node.rotation = [x.to_degrees(), y.to_degrees(), z.to_degrees()];
                        node.scale = t.scale.x;
                        node.flags = attached.map_or(0, |n| n.source.flags & !1) | u32::from(hidden);
                        node.material = material;
                        let info = node.info.get_or_insert_with(|| Box::new(NodeInfo::default()));
                        info.identity = Some(SceneIdentity { model, node: e.to_bits() });
                        info.bound = if bounds { node_bound(k, &walk_scratch, &globals, &boxes) } else { None };
                        info.emitter = emitter;
                        info.alpha = alpha;
                        info.stencil = stencil;
                    }
                });
                if updated {
                    let publishes = publishes.entry(key).or_default();
                    *publishes = publishes.saturating_add(1);
                    #[cfg(test)]
                    {
                        *in_place.entry(key).or_default() += 1;
                    }
                    continue;
                }
            }
            let mut seen: HashMap<u64, (usize, u32)> = HashMap::new();
            let mut collided: HashMap<String, u32> = HashMap::new();
            let mut complete = true;
            let mut tree: Vec<SceneNode> = Vec::with_capacity(walk_scratch.len());
            for (k, (e, parent)) in walk_scratch.iter().copied().enumerate() {
                let Ok((_, t, _, hidden, _, attached)) = nodes.get(e) else { complete = false; continue };
                let base = name_of(e, &nodes, rig);
                let hash = name_hash(&base);
                // A name seen before gets ":0", ":1" … [observed: "Object", "Object:0"];
                // the hash key allocates no lower-case String per node. A hash collision
                // falls back to an exact lower-case key.
                let mut shown: Cow<'_, str> = Cow::Borrowed(base.as_ref());
                match seen.get_mut(&hash) {
                    Some((first, count)) if tree[*first].name.eq_ignore_ascii_case(base.as_ref()) => {
                        if *count > 0 {
                            shown = Cow::Owned(format!("{base}:{}", *count - 1));
                        }
                        *count += 1;
                    }
                    Some(_) => {
                        let n = collided.entry(base.to_ascii_lowercase()).or_insert(0);
                        if *n > 0 {
                            shown = Cow::Owned(format!("{base}:{}", *n - 1));
                        }
                        *n += 1;
                    }
                    None => {
                        seen.insert(hash, (tree.len(), 1));
                    }
                }
                let (z, y, x) = t.rotation.to_euler(EulerRot::ZYX);
                let material = if let Some(attached) = attached { attachment_materials.get(&e).copied().or(attached.material) }
                    else if view == ModelView::FirstPerson { None }
                    else { materials.get(&(r.0, view)).and_then(|m| m.get(shown.as_ref())).or_else(|| table.and_then(|t| t.get(base.as_ref()))).copied() };
                let (alpha, stencil) = attached.map(|n| (n.source.alpha, n.source.stencil))
                    .unwrap_or_else(|| props.and_then(|p| p.get(base.as_ref())).copied().unwrap_or_default());
                let emitter = if attached.is_some() { None } else { systems.iter().find(|(n, o, _)| n.eq_ignore_ascii_case(&base) || o.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(&base))).map(|s| s.2) };
                let info = NodeInfo { identity: Some(SceneIdentity { model: root.to_bits(), node: e.to_bits() }), bound: if bounds { node_bound(k, &walk_scratch, &globals, &boxes) } else { None }, emitter, alpha, stencil };
                tree.push(SceneNode {
                    name: shown.into_owned(),
                    parent,
                    translation: t.translation.to_array(),
                    rotation: [x.to_degrees(), y.to_degrees(), z.to_degrees()],
                    scale: t.scale.x,
                    flags: attached.map_or(0, |n| n.source.flags & !1) | u32::from(hidden),
                    material,
                    info: Some(Box::new(info)),
                });
            }
            if logged.insert(r.0 | 0x8000_0000) {
                info!("nif mirror: {:08X} told, {} nodes, first {:?}", r.0, tree.len(), tree.iter().take(4).map(|n| n.name.as_str()).collect::<Vec<_>>());
            }
            drop(_tree);
            {
                let _publish = bevy::log::info_span!("nif_mirror.publish").entered();
                game.scene.set_identified_model_for(r, view, root.to_bits(), tree);
            }
            let publishes = publishes.entry(key).or_default();
            *publishes = publishes.saturating_add(1);
            #[cfg(test)]
            {
                *rebuilds.entry(key).or_default() += 1;
            }
            if complete {
                walks.insert(key, std::mem::take(&mut walk_scratch));
            } else {
                walks.remove(&key);
            }
            let left = dirty.get_mut(&key).map(|n| { *n = n.saturating_sub(1); *n });
            if left == Some(0) {
                dirty.remove(&key);
            }
        }
    }
    // The vertices of the shapes scripts asked about (SUP's NifBlockGetVerticles), in the
    // shape's own space as its mesh holds them; none for a mesh kept on the GPU only
    // [hypothesis: a skinned shape's are its bind pose].
    drop(_models);
    let _verts = bevy::log::info_span!("nif_mirror.vertices").entered();
    let wanted: Vec<(FormId, String)> = game.scene.wanted_vertices().cloned().collect();
    for (r, node) in wanted {
        let view = concrete_view(r.0, ModelView::Reference);
        let verts = root_of(r.0, view, &rigs, &visuals)
            .and_then(|root| find(root, &node, &nodes, &rig_names(r.0, view, &rigs)))
            .and_then(|e| shapes.get(e).ok())
            .and_then(|m| meshes.as_deref()?.get(&m.0))
            // `try_`: a mesh extracted to the render world gives none, where `attribute` panics (#2202).
            .and_then(|mesh| match mesh.try_attribute_option(Mesh::ATTRIBUTE_POSITION).ok()?? {
                bevy::mesh::VertexAttributeValues::Float32x3(v) => Some(v.clone()),
                _ => None,
            });
        game.scene.set_vertices(r, &node, verts);
    }
    drop(_verts);
}


#[cfg(test)]
#[path = "nif_mirror/player_models_tests.rs"]
mod player_models_tests;

#[cfg(test)]
#[path = "nif_attachments/tests.rs"]
mod attachment_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn a_light_source_is_not_a_references_root() {
        const R: u32 = 0x301;
        fn root(world: &mut World) -> Option<Entity> {
            world.run_system_once(|rigs: Rigs, visuals: Visuals| root_of(R, ModelView::Reference, &rigs, &visuals)).unwrap()
        }
        // Without a parent, so that each entity passes the test on its parent and only the
        // filter on light sources can leave it out.
        let mut world = World::new();
        world.spawn((PointLight::default(), RefVisual(R)));
        world.spawn((SpotLight::default(), RefVisual(R)));
        assert_eq!(root(&mut world), None, "its light sources alone");
        let drawn = world.spawn((Transform::IDENTITY, RefVisual(R))).id();
        assert_eq!(root(&mut world), Some(drawn), "not a light source beside it");
    }

    #[test]
    fn explicitly_selected_player_root_does_not_fall_back_to_another_rig() {
        let mut world = World::new();
        let third = world.spawn(Transform::IDENTITY).id();
        let first = world.spawn(Transform::IDENTITY).id();
        assert_eq!(selected_player_rig(ModelView::ThirdPerson, || Some(third), || Some(first)), Some(third));
        assert_eq!(selected_player_rig(ModelView::FirstPerson, || Some(third), || Some(first)), Some(first));
        assert_eq!(selected_player_rig(ModelView::FirstPerson, || Some(third), || None::<Entity>), None);
        assert_eq!(selected_player_rig(ModelView::ThirdPerson, || None::<Entity>, || Some(first)), None);
    }

    #[test]
    fn legacy_default_is_third_person_and_explicit_selection_stays_concrete() {
        assert_eq!(concrete_view(FormId::PLAYER_REF.0, ModelView::Reference), ModelView::ThirdPerson);
        assert_eq!(concrete_view(FormId::PLAYER_REF.0, ModelView::FirstPerson), ModelView::FirstPerson);
        assert_eq!(concrete_view(0x301, ModelView::FirstPerson), ModelView::Reference);
    }

    #[test]
    fn tagged_held_edits_use_each_rigs_names_and_transform_entities() {
        let mut world = World::new();
        let third = world.spawn(Transform::IDENTITY).id();
        let first = world.spawn(Transform::IDENTITY).id();
        // Skeleton entities have no Name. Both rigs reuse the same authored bone
        // name; choosing the right rig's skeleton map matters as much as its root.
        let third_bone = world.spawn((Transform::from_xyz(30.0, 0.0, 0.0), ChildOf(third))).id();
        let first_bone = world.spawn((Transform::from_xyz(10.0, 0.0, 0.0), ChildOf(first))).id();
        let third_names = RigNames { root: Some(third), names: [(third, "ThirdRoot".into()), (third_bone, "SharedBone".into())].into() };
        let first_names = RigNames { root: Some(first), names: [(first, "FirstRoot".into()), (first_bone, "SharedBone".into())].into() };
        let mut held = HeldModels::new();
        for (view, edit) in [
            (ModelView::FirstPerson, SceneEdit::Translation { r: FormId::PLAYER_REF, node: "SharedBone".into(), v: [1.0, 2.0, 3.0] }),
            (ModelView::FirstPerson, SceneEdit::Scale { r: FormId::PLAYER_REF, node: "SharedBone".into(), v: 2.0 }),
            (ModelView::ThirdPerson, SceneEdit::Scale { r: FormId::PLAYER_REF, node: "SharedBone".into(), v: 3.0 }),
        ] {
            let (view, edit) = SceneEdit::ForModel { view, edit: Box::new(edit) }.into_model();
            assert!(remember_transform(view, &edit, &mut held));
        }
        assert_eq!(held.len(), 2, "one held entry per concrete player model");
        world.run_system_once(move |mut nodes: NodeQuery| {
            for view in [ModelView::ThirdPerson, ModelView::FirstPerson] {
                let (root, names) = selected_player_rig(view, || Some((third, &third_names)), || Some((first, &first_names))).unwrap();
                assert_eq!(find(root, "SharedBone", &nodes, names), Some(if view == ModelView::FirstPerson { first_bone } else { third_bone }));
                apply_held(root, "SharedBone", held[&(FormId::PLAYER_REF.0, view, "SharedBone".into())], &mut nodes, names);
            }
        }).unwrap();
        assert_eq!(world.get::<Transform>(first_bone).unwrap().translation, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(world.get::<Transform>(third_bone).unwrap().translation, Vec3::new(30.0, 0.0, 0.0));
        assert_eq!(world.get::<Transform>(first_bone).unwrap().scale, Vec3::splat(2.0));
        assert_eq!(world.get::<Transform>(third_bone).unwrap().scale, Vec3::splat(3.0));
    }
}
