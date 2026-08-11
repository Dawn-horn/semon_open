use bevy::prelude::*;
use bevy::render::render_resource::*;
use bevy::shader::ShaderRef;

/// 霓虹描边材质 — 自定义 UiMaterial
///
/// 使用 WGSL fragment shader 在 UI 元素边缘产生辉光效果。
/// 顶点着色器复用 Bevy 内置（`ShaderRef::Default`）。
#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct 霓虹材质 {
    #[uniform(0)]
    pub 辉光颜色: LinearRgba,
    #[uniform(0)]
    pub radius: f32,
    #[uniform(0)]
    pub opacity: f32,
    #[uniform(0)]
    pub time_offset: f32,
    #[uniform(0)]
    pub pulse_freq: f32,
    #[uniform(0)]
    pub time: f32,
}

impl UiMaterial for 霓虹材质 {
    fn vertex_shader() -> ShaderRef {
        // 复用 Bevy 内置 UI 顶点着色器
        ShaderRef::Default
    }

    fn fragment_shader() -> ShaderRef {
        "ui/shaders/neon_border.wgsl".into()
    }
}

/// 注册霓虹 UiMaterial 的 Bevy Plugin
pub struct 霓虹材质Plugin;

impl Plugin for 霓虹材质Plugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<霓虹材质>::default());
        app.add_systems(Update, 时间同步系统);
    }
}

/// 每帧将 `Time<Real>::elapsed_secs()` 写入所有霓虹材质实例的 `time` 字段，
/// 使 WGSL shader 中的呼吸脉冲动画与真实时间同步。
fn 时间同步系统(
    time: Res<Time<Real>>,
    mut materials: ResMut<Assets<霓虹材质>>,
) {
    let t = time.elapsed_secs();
    for (_id, material) in materials.iter_mut() {
        material.time = t;
    }
}
