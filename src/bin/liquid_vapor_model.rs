use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_graph::{self, RenderGraph, RenderLabel},
        render_resource::{
            binding_types::{texture_storage_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue},
        texture::GpuImage,
        Render, RenderApp, RenderStartup, RenderSystems,
    },
    shader::PipelineCacheError,
};
use std::borrow::Cow;

/// This example uses a shader source file from the assets subdirectory
const SHADER_ASSET_PATH: &str = "shaders/liquid_vapor_model.wgsl";

const DISPLAY_FACTOR: u32 = 4;
const SIZE: UVec2 = UVec2::new(3200 / DISPLAY_FACTOR, 1800 / DISPLAY_FACTOR);
const WORKGROUP_SIZE: u32 = 8;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::WHITE))
        .add_plugins((
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        resolution: (SIZE * DISPLAY_FACTOR).into(),
                        // uncomment for unthrottled FPS
                        // present_mode: bevy::window::PresentMode::AutoNoVsync,
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
            LiquidVaporModelPlugin,
        ))
        .add_systems(Startup, setup)
        .add_systems(Update, (switch_textures, update_time, update_params))
        .run();
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut image = Image::new_target_texture(SIZE.x, SIZE.y, TextureFormat::Rgba32Float, None);
    image.asset_usage = RenderAssetUsages::RENDER_WORLD;
    image.texture_descriptor.usage =
        TextureUsages::COPY_DST | TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
    let image0 = images.add(image.clone());
    let image1 = images.add(image);

    commands.spawn((
        Sprite {
            image: image0.clone(),
            custom_size: Some(SIZE.as_vec2()),
            ..default()
        },
        Transform::from_scale(Vec3::splat(DISPLAY_FACTOR as f32)),
    ));
    commands.spawn(Camera2d);

    commands.insert_resource(LiquidVaporModelImages {
        texture_a: image0,
        texture_b: image1,
    });

    commands.insert_resource(LiquidVaporModelUniforms {
        liquid_color: LinearRgba::rgb(0.4, 0.5, 0.8),
        temperature: 0.62,
        chemical_potential: 0.0,
        time: 0.5,
    });
}

fn update_time(time: Res<Time>, mut uniforms: ResMut<LiquidVaporModelUniforms>) {
    uniforms.time = time.elapsed_secs();
}

fn update_params(
    window: Single<&Window>,
    mut uniforms: ResMut<LiquidVaporModelUniforms>,
) {
    if let Some(cursor_pos) = window.cursor_position() {
        let uv_x = cursor_pos.x / window.width();
        let uv_y = cursor_pos.y / window.height();
        uniforms.temperature = uv_x;
        uniforms.chemical_potential = -uv_y * 4.0;
    }
}

// Switch texture to display every frame to show the one that was written to most recently.
fn switch_textures(images: Res<LiquidVaporModelImages>, mut sprite: Single<&mut Sprite>) {
    if sprite.image == images.texture_a {
        sprite.image = images.texture_b.clone();
    } else {
        sprite.image = images.texture_a.clone();
    }
}

struct LiquidVaporModelPlugin;

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct LiquidVaporModelLabel;

impl Plugin for LiquidVaporModelPlugin {
    fn build(&self, app: &mut App) {
        // Extract the game of life image resource from the main world into the render world
        // for operation on by the compute shader and display on the sprite.
        app.add_plugins((
            ExtractResourcePlugin::<LiquidVaporModelImages>::default(),
            ExtractResourcePlugin::<LiquidVaporModelUniforms>::default(),
        ));
        let render_app = app.sub_app_mut(RenderApp);
        render_app
            .add_systems(RenderStartup, initialize_liquid_vapor_pipeline)
            .add_systems(
                Render,
                prepare_bind_group.in_set(RenderSystems::PrepareBindGroups),
            );

        let mut render_graph = render_app.world_mut().resource_mut::<RenderGraph>();
        render_graph.add_node(LiquidVaporModelLabel, LiquidVaporModelProcessingNode::default());
        render_graph.add_node_edge(LiquidVaporModelLabel, bevy::render::graph::CameraDriverLabel);
    }
}

#[derive(Resource, Clone, ExtractResource)]
struct LiquidVaporModelImages {
    texture_a: Handle<Image>,
    texture_b: Handle<Image>,
}

#[derive(Resource, Clone, ExtractResource, ShaderType)]
struct LiquidVaporModelUniforms {
    liquid_color: LinearRgba,
    temperature: f32,
    chemical_potential: f32,
    time: f32,
}

#[derive(Resource)]
struct LiquidVaporModelBindGroups([BindGroup; 2]);

fn prepare_bind_group(
    mut commands: Commands,
    pipeline: Res<LiquidVaporPipeline>,
    gpu_images: Res<RenderAssets<GpuImage>>,
    liquid_vapor_images: Res<LiquidVaporModelImages>,
    liquid_vapor_uniforms: Res<LiquidVaporModelUniforms>,
    render_device: Res<RenderDevice>,
    pipeline_cache: Res<PipelineCache>,
    queue: Res<RenderQueue>,
) {
    let view_a = gpu_images.get(&liquid_vapor_images.texture_a).unwrap();
    let view_b = gpu_images.get(&liquid_vapor_images.texture_b).unwrap();

    // Uniform buffer is used here to demonstrate how to set up a uniform in a compute shader
    // Alternatives such as storage buffers or push constants may be more suitable for your use case
    let mut uniform_buffer = UniformBuffer::from(liquid_vapor_uniforms.into_inner());
    uniform_buffer.write_buffer(&render_device, &queue);

    let bind_group_0 = render_device.create_bind_group(
        None,
        &pipeline_cache.get_bind_group_layout(&pipeline.texture_bind_group_layout),
        &BindGroupEntries::sequential((
            &view_a.texture_view,
            &view_b.texture_view,
            &uniform_buffer,
        )),
    );
    let bind_group_1 = render_device.create_bind_group(
        None,
        &pipeline_cache.get_bind_group_layout(&pipeline.texture_bind_group_layout),
        &BindGroupEntries::sequential((
            &view_b.texture_view,
            &view_a.texture_view,
            &uniform_buffer,
        )),
    );
    commands.insert_resource(LiquidVaporModelBindGroups([bind_group_0, bind_group_1]));
}

#[derive(Resource)]
struct LiquidVaporPipeline {
    texture_bind_group_layout: BindGroupLayoutDescriptor,
    init_pipeline: CachedComputePipelineId,
    update_pipeline: CachedComputePipelineId,
}

fn initialize_liquid_vapor_pipeline(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    pipeline_cache: Res<PipelineCache>,
) {
    let texture_bind_group_layout = BindGroupLayoutDescriptor::new(
        "LiquidVaporMadelLabel",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_storage_2d(TextureFormat::Rgba32Float, StorageTextureAccess::ReadOnly),
                texture_storage_2d(TextureFormat::Rgba32Float, StorageTextureAccess::WriteOnly),
                uniform_buffer::<LiquidVaporModelUniforms>(false),
            ),
        ),
    );
    let shader = asset_server.load(SHADER_ASSET_PATH);
    let init_pipeline = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
        layout: vec![texture_bind_group_layout.clone()],
        shader: shader.clone(),
        entry_point: Some(Cow::from("init")),
        ..default()
    });
    let update_pipeline = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
        layout: vec![texture_bind_group_layout.clone()],
        shader,
        entry_point: Some(Cow::from("update")),
        ..default()
    });

    commands.insert_resource(LiquidVaporPipeline {
        texture_bind_group_layout,
        init_pipeline,
        update_pipeline,
    });
}

enum LiquidVaporModelState {
    Loading,
    Init,
    Update(usize),
}

struct LiquidVaporModelProcessingNode {
    state: LiquidVaporModelState,
}

impl Default for LiquidVaporModelProcessingNode {
    fn default() -> Self {
        Self {
            state: LiquidVaporModelState::Loading,
        }
    }
}

impl render_graph::Node for LiquidVaporModelProcessingNode {
    fn update(&mut self, world: &mut World) {
        let pipeline = world.resource::<LiquidVaporPipeline>();
        let pipeline_cache = world.resource::<PipelineCache>();

        // if the corresponding pipeline has loaded, transition to the next stage
        match self.state {
            LiquidVaporModelState::Loading => {
                match pipeline_cache.get_compute_pipeline_state(pipeline.init_pipeline) {
                    CachedPipelineState::Ok(_) => {
                        self.state = LiquidVaporModelState::Init;
                    }
                    // If the shader hasn't loaded yet, just wait.
                    CachedPipelineState::Err(PipelineCacheError::ShaderNotLoaded(_)) => {}
                    CachedPipelineState::Err(err) => {
                        panic!("Initializing assets/{SHADER_ASSET_PATH}:\n{err}")
                    }
                    _ => {}
                }
            }
            LiquidVaporModelState::Init => {
                if let CachedPipelineState::Ok(_) =
                    pipeline_cache.get_compute_pipeline_state(pipeline.update_pipeline)
                {
                    self.state = LiquidVaporModelState::Update(1);
                }
            }
            LiquidVaporModelState::Update(0) => {
                self.state = LiquidVaporModelState::Update(1);
            }
            LiquidVaporModelState::Update(1) => {
                self.state = LiquidVaporModelState::Update(0);
            }
            LiquidVaporModelState::Update(_) => unreachable!(),
        }
    }

    fn run(
        &self,
        _graph: &mut render_graph::RenderGraphContext,
        render_context: &mut RenderContext,
        world: &World,
    ) -> Result<(), render_graph::NodeRunError> {
        let bind_groups = &world.resource::<LiquidVaporModelBindGroups>().0;
        let pipeline_cache = world.resource::<PipelineCache>();
        let pipeline = world.resource::<LiquidVaporPipeline>();

        let mut pass = render_context
            .command_encoder()
            .begin_compute_pass(&ComputePassDescriptor::default());

        // select the pipeline based on the current state
        match self.state {
            LiquidVaporModelState::Loading => {}
            LiquidVaporModelState::Init => {
                let init_pipeline = pipeline_cache
                    .get_compute_pipeline(pipeline.init_pipeline)
                    .unwrap();
                pass.set_bind_group(0, &bind_groups[0], &[]);
                pass.set_pipeline(init_pipeline);
                pass.dispatch_workgroups(SIZE.x / WORKGROUP_SIZE, SIZE.y / WORKGROUP_SIZE, 1);
            }
            LiquidVaporModelState::Update(index) => {
                let update_pipeline = pipeline_cache
                    .get_compute_pipeline(pipeline.update_pipeline)
                    .unwrap();
                pass.set_bind_group(0, &bind_groups[index], &[]);
                pass.set_pipeline(update_pipeline);
                pass.dispatch_workgroups(SIZE.x / WORKGROUP_SIZE, SIZE.y / WORKGROUP_SIZE, 1);
            }
        }

        Ok(())
    }
}