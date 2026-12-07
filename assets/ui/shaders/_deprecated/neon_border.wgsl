// 霓虹描边 fragment shader — Bevy 0.15 UiMaterial
//
// 在 UI 元素边缘计算像素距离，做 smoothstep 衰减 + 时间呼吸脉冲，
// 产生霓虹辉光效果。

struct UiMaterialVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@group(1) @binding(0) var<uniform> material: NeonMaterial;

struct NeonMaterial {
    辉光颜色: vec4<f32>,
    radius: f32,
    opacity: f32,
    time_offset: f32,
    pulse_freq: f32,
    time: f32,
};

@fragment
fn fragment(in: UiMaterialVertexOutput) -> @location(0) vec4<f32> {
    // 像素到边缘最小距离（归一化 UV，范围 0.0–0.5）
    let edge = min(min(in.uv.x, 1.0 - in.uv.x), min(in.uv.y, 1.0 - in.uv.y));
    // smoothstep 衰减：边缘处 glow==1.0，远离边缘 glow==0.0
    let glow = 1.0 - smoothstep(0.0, material.radius, edge);
    // 呼吸脉冲（时间由 Rust 端每帧同步）
    var pulse = 0.5 + 0.5 * sin(material.time * material.pulse_freq + material.time_offset);
    // 最终输出：辉光颜色 × 强度 × 脉冲 × alpha
    return vec4<f32>(material.辉光颜色.rgb * glow * pulse, glow * material.opacity);
}
