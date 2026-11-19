//! Screen-space reflections of the enhanced graphics (`graphics.rs`, the `ssr` switch;
//! docs/design/graphics-enhanced.md §3.16): glass, chrome, polished floors and wet stone
//! mirror what stands in front of them, from the picture the frame already holds.
//!
//! Bevy 0.20's own `ScreenSpaceReflections` needs the deferred G-buffer: it reads the
//! normals, roughness and metallic of every surface from `deferred_prepass_texture` and
//! fades between `min_perceptual_roughness` and `max_perceptual_roughness`
//! (engine/vendor/bevy_pbr/src/ssr.wesl). The game's views are forward and multisampled,
//! and their prepasses are the game's own, writing depth only (as `ssao.rs` explains), so
//! nothing fills that G-buffer and the pass would read garbage. This one reads the depth
//! prepass and the tonemapped picture instead, as the ambient occlusion and sun shafts do.
//!
//! ## What reflects, and how strongly
//!
//! The material's own data decides, per texel: a NIF shape writes its gloss and its
//! specular strength into the frame's alpha when the switch is on (`nvf_assets`
//! `ssr_mark.rs`, the `REFLECT_MASK` def of `nif_material.wesl`). The mark is 1.0 for
//! every pixel no such shape wrote — the sky, terrain, water, grass, decals, blended
//! effects — so those never mirror; 0.5..1.0 marks a mirroring material, smooth and
//! specular. The Fresnel term ([`fresnel`]) then weakens the reflection seen head-on and
//! strengthens it towards grazing angles, where a floor or a pane mirrors what the eye
//! sees in it. The default roughness of the game's materials (Glossiness 10, roughness
//! 0.64) is too rough to mirror anything: the effect shows on the polished and metal
//! surfaces, not on walls [engineering choice, by eye].
//!
//! ## The march
//!
//! The normal at each pixel comes from the neighbouring depths, as in `ssao.wesl`; the
//! reflected view ray marches with strides growing from [`FIRST_STEP`] by [`STEP_GROWTH`],
//! [`STEPS`] of them, and is refined by [`REFINE`] halvings where it crosses the surface
//! behind. A step whose sampled depth lies more than [`THICKNESS`] plus the stride's own
//! change along the view axis behind the ray passed behind something — a silhouette, the
//! side of a building, a lamp post — and the march ends with no reflection, so nothing
//! smears across an edge. A reflection also fades out at the picture's border (where the
//! march has nowhere to go) and with its distance ([`FADE_START`]).
//!
//! ## Cost
//!
//! At half resolution: 1.49 M texels on the owner's 3024 x 1964, each ~30 depth fetches
//! (the march's 20, the normal's 4, the refinement's 4) plus one picture fetch, and then
//! 5.94 M full-resolution pixels each 4 fetches (the reflection, the picture, and two
//! depths for the upsample's edge test): about 70 M texel fetches a frame, 280 MB of
//! traffic if every one missed the cache. The depth buffer is 6 MB and the march's
//! neighbouring taps mostly hit it, so most of them do not: the estimate is **0.8-1.5 ms**,
//! 15-25 % of the 4.5-6.4 ms engine-bound frame the machine runs at [estimate from the
//! fetch count, not measured]. `--log-frame-times` prints the pass's own span
//! (`nvf_screen_space_reflections`) next to the frame time, which settles it. If it is
//! over budget, the quarter-resolution march of `water.wesl`'s reflections is the next
//! step down (the composite and its upsample stay as they are).
//!
//! ## Where it runs
//!
//! After tonemapping, before the ambient occlusion's apply pass, so the occlusion darkens
//! the reflected surface and its blur and the image-space grade work on the result.
//! Without a temporal upscaler (see below). Off (`ssr` off, and vanilla), no component is
//! added and the material shader is not compiled with the mark: the picture is byte for
//! byte the one before.
//!
//! Under FSR or DLSS the pass stands still: the upscaler's output keeps no material alpha
//! to read the mark from, and its picture is at the display size while the depth is the
//! render size, so the march would have to run before the upscaler on the HDR picture (the
//! way `ssao::ao_before_fsr` does), which this pass does not do yet [known gap].

use crate::fly::FlyCam;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d, FilterMode, FragmentState,
    Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderStages, ShaderType, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ExtractedView, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};

/// How far a reflected ray marches, in game units (about 42 m) [engineering choice: the
/// Strip's street, a polished corridor and a lake's shore fit; a longer march is both
/// costlier and likelier to find something that is not really there].
pub const MAX_DISTANCE: f32 = 3000.0;
/// The first stride of the march, in game units: near enough that a pane of glass a
/// couple of metres away still finds what it reflects.
pub const FIRST_STEP: f32 = 8.0;
/// How much longer each stride is than the one before: [`STEPS`] of them reach a little
/// past [`MAX_DISTANCE`], so a reflection a few metres off is sampled finely and one at
/// the far end of the street coarsely [engineering choice].
pub const STEP_GROWTH: f32 = 1.28;
/// The strides a reflection may march, and the halvings of the stride a crossing is
/// refined by.
pub const STEPS: u32 = 20;
pub const REFINE: u32 = 4;
/// How far behind a surface (game units) the ray may pass and still count as a hit: a ray
/// that is deeper than that at the sampled texel went behind something, and the reflection
/// stays out [engineering choice: 40 units is a wall's thickness, a door, a crate].
pub const THICKNESS: f32 = 40.0;
/// Reflections fade out between this distance and [`MAX_DISTANCE`] [engineering choice:
/// what is that far away is small on the screen and the march has few strides left].
pub const FADE_START: f32 = 2000.0;
/// The most a reflection may replace the surface (0..1): a grazing pane keeps some of its
/// own colour, as a real reflection adds to what is under the glass rather than replacing
/// it.
pub const MAX_WEIGHT: f32 = 0.8;
/// Reflectance at normal incidence for the dielectric surfaces the game has: glass,
/// polished stone and lacquer are about 0.04, water 0.02 [documented: Fresnel]; the game's
/// specular strength is not the same number, so this is the usual 0.06 of a dielectric
/// and the mark's strength comes on top [engineering choice].
pub const F0: f32 = 0.06;

/// Screen-space reflections on a camera. The projection is kept up to date by
/// [`follow_projection`].
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct ScreenSpaceReflections {
    /// x the farthest a ray marches, y the thickness a hit allows, z the most of the
    /// picture a reflection may replace, w the distance the fade starts at.
    pub params: Vec4,
    /// The projection's x and y scale, its near plane, and the march's first stride.
    pub proj: Vec4,
}

impl Default for ScreenSpaceReflections {
    fn default() -> Self {
        ScreenSpaceReflections {
            params: Vec4::new(MAX_DISTANCE, THICKNESS, MAX_WEIGHT, FADE_START),
            proj: Vec4::new(1.0, 1.0, 5.0, FIRST_STEP),
        }
    }
}

pub struct SsrPlugin;

impl Plugin for SsrPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "ssr.wesl");
        app.add_plugins((ExtractComponentPlugin::<ScreenSpaceReflections>::default(), UniformComponentPlugin::<ScreenSpaceReflections>::default()))
            .add_systems(PostUpdate, follow_projection.after(bevy::camera::CameraUpdateSystems));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init_pipelines)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources));
        if crate::lights::hdr_chain() {
            // Linear HDR: the reflection is added to the scene before bloom and tonemap.
            render_app.add_systems(
                Core3d,
                ssr_pass
                    .in_set(Core3dSystems::PostProcess)
                    .after(crate::ssao::ao_pass)
                    .before(bevy::post_process::bloom::bloom)
                    .before(tonemapping)
                    .before(crate::imagespace::blur_pass),
            );
        } else {
            render_app.add_systems(
                Core3d,
                ssr_pass
                    .in_set(Core3dSystems::PostProcess)
                    .after(tonemapping)
                    // The occlusion darkens the reflected surface and blurs over the half
                    // resolution texture; the sun shafts and the grade come after both.
                    .before(crate::ssao::ao_pass)
                    .before(crate::taa::taa_pass)
                    .before(bevy::anti_alias::fxaa::fxaa)
                    .before(bevy::anti_alias::smaa::smaa)
                    .before(crate::shafts::shafts_pass)
                    .before(crate::imagespace::blur_pass),
            );
        }
    }
}

/// The camera's projection into the uniform (the aspect follows the window), as the
/// occlusion's does.
fn follow_projection(mut cams: Query<(&Projection, &mut ScreenSpaceReflections), With<FlyCam>>) {
    for (proj, mut ssr) in &mut cams {
        let Projection::Perspective(p) = proj else { continue };
        let y = 1.0 / (p.fov * 0.5).tan();
        let x = y / p.aspect_ratio.max(1e-3);
        let projv = Vec4::new(x, y, p.near, FIRST_STEP);
        if ssr.proj != projv {
            ssr.proj = projv;
        }
    }
}

/// What one stride of the march finds at the texel it projects to. The CPU mirror of what
/// `ssr.wesl` decides inline; pinned by this module's tests, which the shader cannot be.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// The ray is still in front of the surface there: march on.
    Front,
    /// The ray crossed the surface by no more than the thickness: a hit, refined.
    Crossed,
    /// The ray is deeper than the surface by more than the thickness and the stride's own
    /// change: it went behind something (a silhouette), and the march ends with no
    /// reflection rather than smearing one across the edge.
    Behind,
}

/// What the march finds at one stride: the CPU mirror of the decision `ssr.wesl`'s `march`
/// makes inline. `ray_z` and `scene_z` are distances down the view axis (positive, game
/// units) of the ray's point and of the surface the depth buffer holds there; `step_z` is
/// how much the stride changes along that axis (its length times the ray's z component),
/// which is how far apart two neighbouring samples of the same flat surface can be.
#[cfg_attr(not(test), allow(dead_code))]
pub fn reach(ray_z: f32, scene_z: f32, thickness: f32, step_z: f32) -> Reach {
    if ray_z <= scene_z {
        return Reach::Front;
    }
    if ray_z - scene_z <= thickness + step_z {
        Reach::Crossed
    } else {
        Reach::Behind
    }
}

/// Where each stride of the march ends, in game units (the CPU mirror of `ssr.wesl`'s
/// loop). The last is a little past [`MAX_DISTANCE`], where the march stops anyway.
#[cfg_attr(not(test), allow(dead_code))]
pub fn march_steps() -> Vec<f32> {
    let mut ends = Vec::with_capacity(STEPS as usize);
    let (mut t, mut stride) = (FIRST_STEP, FIRST_STEP);
    for _ in 0..STEPS {
        ends.push(t);
        stride *= STEP_GROWTH;
        t += stride;
    }
    ends
}

/// Schlick's Fresnel reflectance of a dielectric of [`F0`] at normal incidence, for `cos`,
/// the cosine between the surface's normal and the view: 0.06 seen square on, about 0.6 at
/// 75 degrees, 1 at grazing. The CPU mirror of `ssr.wesl` `fresnel`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn fresnel(cos: f32) -> f32 {
    let c = (1.0 - cos.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    F0 + (1.0 - F0) * c * c * c * c * c
}

#[derive(Resource)]
pub(crate) struct SsrPipelines {
    /// The march's layouts with a single-sampled and a multisampled depth.
    march_layouts: [BindGroupLayoutDescriptor; 2],
    /// The composite's (the same, and the reflection texture).
    composite_layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    base: RenderPipelineDescriptor,
    march: HashMap<bool, CachedRenderPipelineId>,
    composite: HashMap<(TextureFormat, bool), CachedRenderPipelineId>,
}

/// A view's pipelines, whether its depth is multisampled, its format, and its
/// half-resolution reflection texture (colour in rgb, trust in a).
#[derive(Component)]
pub(crate) struct SsrView {
    march: CachedRenderPipelineId,
    composite: CachedRenderPipelineId,
    multi: bool,
    /// The picture's format the composite pipeline was built for.
    format: TextureFormat,
    reflection: CachedTexture,
}

/// The reflection texture's format: the reflected colour (tonemapped, from the picture) and
/// the trust in it.
const REFLECTION_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

fn init_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, fullscreen: Res<FullscreenShader>) {
    let tex = || texture_2d(TextureSampleType::Float { filterable: true });
    let depth_layout = |multi: bool| if multi { texture_depth_2d_multisampled() } else { texture_depth_2d() };
    // The same binding numbers as ssao.wesl's apply: depth, uniform, picture, sampler, and
    // the pass's own texture last (unused by the march's entry point, which the layout it
    // is built with leaves out).
    let march_layout = |multi: bool| {
        BindGroupLayoutDescriptor::new(
            "ssr_march_layout",
            &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (depth_layout(multi), uniform_buffer::<ScreenSpaceReflections>(true), tex(), sampler(SamplerBindingType::Filtering))),
        )
    };
    let composite_layout = |multi: bool| {
        BindGroupLayoutDescriptor::new(
            "ssr_composite_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (depth_layout(multi), uniform_buffer::<ScreenSpaceReflections>(true), tex(), sampler(SamplerBindingType::Filtering), texture_2d(TextureSampleType::Float { filterable: false })),
            ),
        )
    };
    let sampler = device.create_sampler(&SamplerDescriptor {
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        address_mode_u: bevy::render::render_resource::AddressMode::ClampToEdge,
        address_mode_v: bevy::render::render_resource::AddressMode::ClampToEdge,
        ..default()
    });
    let base = RenderPipelineDescriptor {
        label: Some("ssr_pipeline".into()),
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState { shader: assets.load("embedded://nvforever/ssr.wesl"), ..default() }),
        ..default()
    };
    commands.insert_resource(SsrPipelines {
        march_layouts: [march_layout(false), march_layout(true)],
        composite_layouts: [composite_layout(false), composite_layout(true)],
        sampler,
        base,
        march: HashMap::default(),
        composite: HashMap::default(),
    });
}

fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SsrPipelines>,
    mut textures: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    views: Query<(Entity, &ExtractedView, &Msaa), With<ScreenSpaceReflections>>,
) {
    for (entity, view, msaa) in &views {
        let multi = msaa.samples() > 1;
        let format = view.target_format;
        let march = match pipelines.march.get(&multi) {
            Some(id) => *id,
            None => {
                let mut d = pipelines.base.clone();
                d.layout = vec![pipelines.march_layouts[multi as usize].clone()];
                if let Some(f) = d.fragment.as_mut() {
                    f.entry_point = Some("march".into());
                    f.targets = vec![Some(ColorTargetState { format: REFLECTION_FORMAT, blend: None, write_mask: ColorWrites::ALL })];
                    if multi {
                        f.shader_defs.push("MULTISAMPLED".into());
                    }
                }
                let id = cache.queue_render_pipeline(d);
                pipelines.march.insert(multi, id);
                id
            }
        };
        let composite = match pipelines.composite.get(&(format, multi)) {
            Some(id) => *id,
            None => {
                let mut d = pipelines.base.clone();
                d.layout = vec![pipelines.composite_layouts[multi as usize].clone()];
                if let Some(f) = d.fragment.as_mut() {
                    f.entry_point = Some("composite".into());
                    f.targets = vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })];
                    if multi {
                        f.shader_defs.push("MULTISAMPLED".into());
                    }
                }
                let id = cache.queue_render_pipeline(d);
                pipelines.composite.insert((format, multi), id);
                id
            }
        };
        let size = ((view.viewport.zw() + UVec2::ONE) / 2).max(UVec2::ONE);
        let reflection = textures.get(
            &device,
            TextureDescriptor {
                label: Some("ssr_reflection"),
                size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: REFLECTION_FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        );
        commands.entity(entity).insert(SsrView { march, composite, multi, format, reflection });
    }
}

/// The reflection into the view's half-resolution texture, then the picture with it mixed
/// in where it is trusted.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ssr_pass(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<ScreenSpaceReflections>, &ScreenSpaceReflections, &SsrView, &ViewPrepassTextures, Has<crate::upscaler::prep::PreparedUpscale>)>,
    pipelines: Res<SsrPipelines>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<ScreenSpaceReflections>>,
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, index, _ssr, sv, prepass, upscaled) = view.into_inner();
    // The upscaler's picture keeps no material alpha for the mark and its depth is the
    // render size (module notes).
    if upscaled || crate::ssao::depth_multisampled(prepass) != Some(sv.multi) || !crate::ssao::format_matches(target, sv.format) {
        return;
    }
    let Some(depth) = prepass.depth_only_view() else { return };
    let (Some(march), Some(composite)) = (cache.get_render_pipeline(sv.march), cache.get_render_pipeline(sv.composite)) else { return };
    let Some(binding) = uniforms.uniforms().binding() else { return };
    // GPU time of the pass (recorded with --log-frame-times, graphics.rs).
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let span = diagnostics.time_span(ctx.command_encoder(), "nvf_screen_space_reflections");
    let offset = index.index();
    let post = target.post_process_write();
    // The reflection at half resolution, from the depth and the picture after tonemapping.
    let layout = cache.get_bind_group_layout(&pipelines.march_layouts[sv.multi as usize]);
    let bg = device.create_bind_group("ssr_march", &layout, &BindGroupEntries::sequential((depth, binding.clone(), post.source, &pipelines.sampler)));
    draw(&mut ctx, "ssr_march_pass", &sv.reflection.default_view, march, &bg, offset);
    // The picture with it mixed in: the half-resolution texel of this pixel's block, when
    // the block's surface is this pixel's.
    let layout = cache.get_bind_group_layout(&pipelines.composite_layouts[sv.multi as usize]);
    let bg = device.create_bind_group("ssr_composite", &layout, &BindGroupEntries::sequential((depth, binding, post.source, &pipelines.sampler, &sv.reflection.default_view)));
    draw(&mut ctx, "ssr_composite_pass", post.destination, composite, &bg, offset);
    span.end(ctx.command_encoder());
}

fn draw(ctx: &mut RenderContext, label: &'static str, target: &TextureView, pipeline: &bevy::render::render_resource::RenderPipeline, bind_group: &bevy::render::render_resource::BindGroup, offset: u32) {
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: Operations::default() })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[offset]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nvf_assets::ssr_mark;

    #[test]
    fn the_march_grows_and_ends_past_the_farthest_distance() {
        let steps = march_steps();
        assert_eq!(steps.len(), STEPS as usize);
        assert_eq!(steps[0], FIRST_STEP);
        assert!(steps.windows(2).all(|w| w[1] > w[0]), "every stride is longer");
        // It reaches past MAX_DISTANCE before its last stride, so the far end of the
        // street is marched without paying for strides nothing uses.
        let used = steps.iter().take_while(|t| **t <= MAX_DISTANCE).count();
        assert!(used + 1 < steps.len(), "{used} of {}", steps.len());
        assert!(*steps.last().unwrap() > MAX_DISTANCE);
    }

    #[test]
    fn a_ray_in_front_of_the_surface_marches_on() {
        // 100 units down the view axis, a surface 40 units further: still in front.
        assert_eq!(reach(100.0, 140.0, THICKNESS, 10.0), Reach::Front);
        // The sky (no depth) is never a hit either: the caller treats depth 0 as Front.
        assert_eq!(reach(100.0, f32::MAX, THICKNESS, 10.0), Reach::Front);
    }

    #[test]
    fn a_ray_that_crossed_the_surface_reflects_what_is_there() {
        // Just past the surface, well within the thickness.
        assert_eq!(reach(120.0, 100.0, THICKNESS, 10.0), Reach::Crossed);
        // The stride's own change along the view axis is allowed on top: a coarse stride
        // over a floor 45 units deeper than the previous sample is still that floor.
        assert_eq!(reach(100.0 + 45.0, 100.0, THICKNESS, 20.0), Reach::Crossed);
        assert_eq!(reach(100.0 + 45.0, 100.0, THICKNESS, 4.0), Reach::Behind);
    }

    #[test]
    fn a_ray_that_went_behind_a_silhouette_finds_nothing_to_reflect() {
        // The ray passed behind a wall: 900 units deeper than the surface it sampled, far
        // more than the thickness and the stride account for. Reflecting the wall's texel
        // would smear its colour across the wall's edge.
        assert_eq!(reach(1000.0, 100.0, THICKNESS, 20.0), Reach::Behind);
    }

    #[test]
    fn fresnel_mirrors_little_head_on_and_almost_everything_at_grazing() {
        assert!((fresnel(1.0) - F0).abs() < 1e-6);
        // 15 degrees above the surface (75 from its normal) reflects a quarter, and a
        // pane seen nearly edge-on most of what falls on it.
        assert!(fresnel(0.26) > 0.25, "{}", fresnel(0.26));
        assert!(fresnel(0.1) > 0.5, "{}", fresnel(0.1));
        assert!((fresnel(0.0) - 1.0).abs() < 1e-6);
        // Monotonic in the angle, and inside 0..1 for a clamp's worth of safety.
        let mut last = fresnel(1.0);
        for i in 0..=20 {
            let f = fresnel(1.0 - i as f32 / 20.0);
            assert!(f >= last - 1e-6 && (0.0..=1.0).contains(&f), "{i}: {f}");
            last = f;
        }
        assert_eq!(fresnel(-2.0), 1.0);
        assert_eq!(fresnel(9.0), F0);
    }

    #[test]
    fn only_the_marked_surfaces_reflect_and_never_at_full_replacement() {
        // What the composite multiplies together: the mark from the frame's alpha, the
        // Fresnel term and the cap. A wall (no mark) reflects nothing however grazing.
        let weight = |alpha: f32, cos: f32| (ssr_mark::decode(alpha) * fresnel(cos) * MAX_WEIGHT).min(MAX_WEIGHT);
        assert_eq!(weight(1.0, 0.05), 0.0);
        // A pane seen square on: weak. The same pane at grazing: most of it.
        let pane = ssr_mark::encode(1.0);
        assert!(weight(pane, 1.0) < 0.06);
        assert!(weight(pane, 0.1) > 0.45);
        assert!(weight(pane, 0.0) <= MAX_WEIGHT + 1e-6);
        // The Pip-Boy's own alpha mark is not a mirror.
        assert_eq!(weight(0.25, 0.1), 0.0);
    }
}
