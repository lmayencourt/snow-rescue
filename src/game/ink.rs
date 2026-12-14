//! Ink: a drawn look, in the manner of a comic book's line art over flat colour (outlines,
//! hatched shade, a hand-drawn wobble). A post-process pass over the camera's picture, reading
//! the depth buffer for the outlines (see `shaders/ink.wgsl`).
//!
//! It runs on WebGL2 too: there the depth prepass is not available, but the main depth buffer can
//! be read once the frame is drawn, as an unfilterable float texture, with MSAA off (FXAA smooths
//! the edges instead). It is a choice of style on the title screen (`Style`); with the plain
//! colours, the default, the camera is as it was without the ink (MSAA on, no pass).

use bevy::{
    anti_alias::fxaa::Fxaa,
    camera::ScalingMode,
    core_pipeline::{Core3d, Core3dSystems, FullscreenShader, tonemapping::tonemapping},
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin},
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState,
            ColorWrites, FragmentState, Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
            RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType,
            TextureFormat, TextureSampleType, TextureUsages,
            binding_types::{sampler, texture_2d, uniform_buffer},
        },
        renderer::{RenderContext, RenderDevice, ViewQuery},
        view::{ViewDepthStencilTexture, ViewTarget},
    },
    window::PrimaryWindow,
};

use super::camera::MainCamera;

/// The ink settings of a camera, as the shader reads them.
#[derive(Component, Clone, Copy, Default, ShaderType, ExtractComponent)]
#[extract_app(RenderApp)]
pub struct Ink {
    /// 0: off, 1: on.
    pub strength: f32,
    /// Width step of the lines, physical pixels.
    pub line_px: f32,
    /// Far minus near plane, metres.
    pub depth_range: f32,
    /// Metres per physical pixel.
    pub metres_per_px: f32,
    /// Distances from the camera where the lines fade into the haze.
    pub fade_start: f32,
    pub fade_end: f32,
    /// 1: black and white, 0: colour.
    pub mono: f32,
    pub _pad: f32,
}

/// The look of the game, chosen on the title screen.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    /// The plain baked colours.
    #[default]
    Colour,
    /// Ink lines and hatching over the colours.
    Ink,
    /// Black and white: ink on paper, the colours turned into grey washes.
    Sketch,
}

impl Style {
    pub const ALL: [Style; 3] = [Style::Colour, Style::Ink, Style::Sketch];

    pub fn label(self) -> &'static str {
        match self {
            Style::Colour => "Colour",
            Style::Ink => "Ink",
            Style::Sketch => "Sketch",
        }
    }
}

#[derive(Resource, Clone)]
struct InkShader(Handle<Shader>);

pub fn plugin(app: &mut App) {
    let shader = app
        .world_mut()
        .resource_mut::<Assets<Shader>>()
        .add(Shader::from_wgsl(include_str!("shaders/ink.wgsl"), "snow_rescue/ink.wgsl"));
    app.add_plugins((ExtractComponentPlugin::<Ink>::default(), UniformComponentPlugin::<Ink>::default()))
        .init_resource::<Style>()
        .add_systems(Update, (apply_style, update_ink).chain());
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
    render_app
        .insert_resource(InkShader(shader))
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(Core3d, ink_pass.in_set(Core3dSystems::PostProcess).before(tonemapping));
}

/// Sets the camera up for the style: the ink reads the depth buffer, which needs MSAA off (FXAA
/// smooths the edges instead) and the depth buffer readable; the plain colours keep MSAA (and on
/// WebGL2 a multisampled depth buffer must not be readable).
fn apply_style(style: Res<Style>, camera: Single<(&mut Camera3d, &mut Msaa, &mut Fxaa), With<MainCamera>>) {
    let (mut camera, mut msaa, mut fxaa) = camera.into_inner();
    if !style.is_changed() && !camera.is_added() {
        return;
    }
    let inked = *style != Style::Colour;
    *msaa = if inked { Msaa::Off } else { Msaa::default() };
    fxaa.enabled = inked;
    let mut usages = TextureUsages::RENDER_ATTACHMENT;
    if inked {
        usages |= TextureUsages::TEXTURE_BINDING;
    }
    camera.depth_texture_usages = usages.into();
}

/// Keeps the shader's scales in step with the camera (zoom, depth range, haze) and the screen.
fn update_ink(
    style: Res<Style>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut Ink, &Projection, Option<&DistanceFog>), With<MainCamera>>,
) {
    let (mut ink, projection, fog) = camera.into_inner();
    let Projection::Orthographic(ortho) = projection else { return };
    let view_height = match ortho.scaling_mode {
        ScalingMode::FixedVertical { viewport_height } => viewport_height,
        _ => ortho.area.height(),
    };
    let (fade_start, fade_end) = match fog.map(|f| &f.falloff) {
        Some(&FogFalloff::Linear { start, end }) => (start, end),
        _ => (f32::MAX / 4.0, f32::MAX / 2.0),
    };
    *ink = Ink {
        strength: if *style == Style::Colour { 0.0 } else { 1.0 },
        mono: if *style == Style::Sketch { 1.0 } else { 0.0 },
        line_px: window.scale_factor().max(1.0),
        depth_range: ortho.far - ortho.near,
        metres_per_px: view_height / (window.physical_height().max(1) as f32),
        fade_start,
        fade_end,
        ..default()
    };
}

#[derive(Resource)]
struct InkPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    pipeline: CachedRenderPipelineId,
}

fn init_pipeline(
    mut commands: Commands,
    render_device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    fullscreen: Res<FullscreenShader>,
    shader: Res<InkShader>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "ink_bind_group_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                // The depth buffer, read as plain numbers (all WebGL2 allows).
                texture_2d(TextureSampleType::Float { filterable: false }),
                uniform_buffer::<Ink>(true),
            ),
        ),
    );
    let sampler = render_device.create_sampler(&SamplerDescriptor::default());
    let pipeline = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("ink_pipeline".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: shader.0.clone(),
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba8UnormSrgb,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(InkPipeline { layout, sampler, pipeline });
}

fn ink_pass(
    view: ViewQuery<(&ViewTarget, &ViewDepthStencilTexture, &Ink, &DynamicUniformIndex<Ink>)>,
    ink: Res<InkPipeline>,
    pipeline_cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<Ink>>,
    render_device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (view_target, depth, settings, index) = view.into_inner();
    // Plain colours: no pass (and the depth buffer may be multisampled, not readable).
    if settings.strength <= 0.0 {
        return;
    }
    let Some(pipeline) = pipeline_cache.get_render_pipeline(ink.pipeline) else { return };
    let Some(settings) = uniforms.uniforms().binding() else { return };
    let Some(depth_view) = depth.attachment.depth_stencil_views().depth_only_view() else { return };
    let post_process = view_target.post_process_write();
    let bind_group = render_device.create_bind_group(
        "ink_bind_group",
        &pipeline_cache.get_bind_group_layout(&ink.layout),
        &BindGroupEntries::sequential((post_process.source, &ink.sampler, depth_view, settings)),
    );
    let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
        label: Some("ink_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: post_process.destination,
            depth_slice: None,
            resolve_target: None,
            ops: Operations::default(),
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[index.index()]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_compile_for_desktop_and_webgl2() {
        for source in [include_str!("shaders/ink.wgsl"), include_str!("shaders/figure.wgsl")] {
            compile(source);
        }
    }

    fn compile(source: &str) {
        use naga::{back::glsl, valid};
        let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{e}"));
        let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{e:?}"));
        let options = glsl::Options { version: glsl::Version::Embedded { version: 300, is_webgl: true }, ..Default::default() };
        let stage = glsl::PipelineOptions { shader_stage: naga::ShaderStage::Fragment, entry_point: "fragment".into(), multiview: None };
        let mut out = String::new();
        glsl::Writer::new(&mut out, &module, &info, &options, &stage, naga::proc::BoundsCheckPolicies::default())
            .and_then(|mut w| w.write())
            .unwrap_or_else(|e| panic!("{e:?}"));
    }
}
