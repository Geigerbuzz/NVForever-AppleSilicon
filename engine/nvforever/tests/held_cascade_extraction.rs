//! [NVForever held shadow maps, stage 2] Extraction must not re-copy the visible list of a
//! shadow cascade whose map the renderer holds: nothing reads it that frame (the shadow pass
//! and `gather_shadow_cascades_for_view` skip it), and the list the frame that drew the map
//! extracted is the one that map was drawn with. Only the drawn cascades are refreshed.

use bevy::camera::primitives::{CascadesFrusta, Frustum};
use bevy::camera::visibility::{CascadesVisibleEntities, ViewVisibility, VisibleMeshEntities};
use bevy::light::cascade::Cascade;
use bevy::light::{
    CascadeShadowConfig, Cascades, DirectionalLight, DirectionalLightShadowMap,
    PointLightShadowMap,
};
use bevy::mesh::Mesh3d;
use bevy::pbr::{extract_lights, HoldDirectionalShadowMaps};
use bevy::prelude::*;
use bevy::render::sync_world::{MainEntity, RenderEntity};
use bevy::render::view::{RenderExtractedShadowMapVisibleEntities, RetainedViewEntity};
use bevy::render::{ExtractSchedule, MainWorld};
use std::any::TypeId;

/// Runs `extract_lights` once, as `SubApp::extract` does: the main world is moved into the
/// sub world as `MainWorld`, the schedule runs, and the main world comes back.
fn extract(main: &mut World, render: &mut World, schedule: &mut Schedule) {
    let mut main_world = MainWorld::default();
    core::mem::swap(&mut *main_world, main);
    render.insert_resource(main_world);
    schedule.run(render);
    let mut main_world = render.remove_resource::<MainWorld>().unwrap();
    core::mem::swap(main, &mut *main_world);
}

fn cascade_list(
    render: &World,
    light: Entity,
    light_main: Entity,
    camera: Entity,
    cascade: u32,
) -> Vec<(Entity, MainEntity)> {
    let subview = RetainedViewEntity {
        main_entity: MainEntity::from(light_main),
        auxiliary_entity: Some(MainEntity::from(camera)),
        subview_index: cascade,
    };
    render
        .get::<RenderExtractedShadowMapVisibleEntities>(light)
        .expect("extract_lights installs the extracted visible lists on the render light")
        .subviews
        .get(&subview)
        .unwrap_or_else(|| panic!("cascade {cascade} was extracted"))
        .classes
        .get(&TypeId::of::<Mesh3d>())
        .expect("the cascade has a Mesh3d class")
        .entities
        .clone()
}

#[test]
fn a_held_cascade_keeps_the_visible_list_it_was_drawn_with() {
    let mut main = World::new();
    main.insert_resource(PointLightShadowMap::default());
    main.insert_resource(DirectionalLightShadowMap::default());
    main.insert_resource(HoldDirectionalShadowMaps::default());

    // Two casters, with the render-world entities `extract_lights` maps them to.
    let mut render = World::new();
    let mut casters = Vec::new();
    for _ in 0..2 {
        let render_entity = render.spawn_empty().id();
        let main_entity = main.spawn(RenderEntity::from(render_entity)).id();
        casters.push((main_entity, render_entity));
    }

    let camera = main.spawn_empty().id();
    let render_light = render.spawn_empty().id();

    let mut visible = CascadesVisibleEntities::default();
    visible.entities.insert(camera, vec![VisibleMeshEntities::default(); 2]);
    let mut cascades = Cascades::default();
    cascades.cascades.insert(camera, vec![Cascade::default(); 2]);
    let mut frusta = CascadesFrusta::default();
    frusta.frusta.insert(camera, vec![Frustum::default(); 2]);
    let cascade_config = CascadeShadowConfig {
        bounds: vec![10.0, 20.0],
        ..default()
    };

    let light = main
        .spawn((
            RenderEntity::from(render_light),
            DirectionalLight {
                shadow_maps_enabled: true,
                ..default()
            },
            visible,
            cascades,
            cascade_config,
            frusta,
            GlobalTransform::default(),
            ViewVisibility::VISIBLE,
        ))
        .id();

    let mut schedule = Schedule::new(ExtractSchedule);
    schedule.add_systems(extract_lights);

    // Frame 1, nothing held: both cascades see caster 0.
    {
        let mut visible = main.get_mut::<CascadesVisibleEntities>(light).unwrap();
        for cascade in visible.entities.get_mut(&camera).unwrap() {
            cascade.entities.push(casters[0].0);
        }
    }
    extract(&mut main, &mut render, &mut schedule);

    let drawn = vec![(casters[0].1, MainEntity::from(casters[0].0))];
    assert_eq!(cascade_list(&render, render_light, light, camera, 0), drawn);
    assert_eq!(cascade_list(&render, render_light, light, camera, 1), drawn);

    // Frame 2: cascade 1 is held; both cascades' main-world lists now also see caster 1.
    {
        let mut visible = main.get_mut::<CascadesVisibleEntities>(light).unwrap();
        for cascade in visible.entities.get_mut(&camera).unwrap() {
            cascade.entities.push(casters[1].0);
        }
    }
    main.resource_mut::<HoldDirectionalShadowMaps>().0 = 1 << 1;
    extract(&mut main, &mut render, &mut schedule);

    // The drawn cascade got its new list; the held one kept the list its map was drawn with.
    assert_eq!(
        cascade_list(&render, render_light, light, camera, 0),
        vec![
            (casters[0].1, MainEntity::from(casters[0].0)),
            (casters[1].1, MainEntity::from(casters[1].0)),
        ]
    );
    assert_eq!(cascade_list(&render, render_light, light, camera, 1), drawn);
}
