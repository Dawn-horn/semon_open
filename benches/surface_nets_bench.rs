//! Surface Nets `32³` 提取性能基准（`t26`；★ 只测 ∕ 不优化 —— 优化等 `captain` 根据数据裁定）。
//!
//! 基准面（三个，拆相以便定位热点在哪一相）：
//!   ① `sample_only`   —— `NoiseDensity` 采样 `32³`（纯采样相）；
//!   ② `extract_only`  —— 预采样数组上的 `surface_nets::extract`（纯提取相）；
//!   ③ `sample_and_extract` —— 全管线（采样 ＋ 提取）。
//! ★ 另打印一次实测的顶点数 ∕ 索引数 ∕ 是否满足 ≤ `2ms` 目标（§二；先正确后优化）。

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use semon::render::chunk::Lod;
use semon::render::density::{sample_to_array, NoiseDensity};

const DIMS: [usize; 3] = [32; 3];
const ORIGIN: [f32; 3] = [-8.0; 3];
const VOXEL: f32 = 0.5;

fn 场() -> NoiseDensity {
    NoiseDensity::new(0.15, 3.0, 3, 0.0, 42)
}

fn bench_sample_only(c: &mut Criterion) {
    let field = 场();
    c.bench_function("sn_32_sample_only", |b| {
        b.iter(|| {
            let arr = sample_to_array(black_box(&field), black_box(ORIGIN), black_box(DIMS), black_box(VOXEL));
            black_box(&arr);
        })
    });
}

fn bench_extract_only(c: &mut Criterion) {
    let field = 场();
    let density = sample_to_array(&field, ORIGIN, DIMS, VOXEL);
    c.bench_function("sn_32_extract_only", |b| {
        b.iter(|| {
            let r = semon::render::surface_nets::extract(
                black_box(&density),
                black_box(DIMS),
                black_box(ORIGIN),
                black_box(VOXEL),
            );
            black_box(&r);
        })
    });
}

fn bench_sample_and_extract(c: &mut Criterion) {
    let field = 场();
    c.bench_function("sn_32_sample_and_extract", |b| {
        b.iter(|| {
            let r = semon::render::density::sample_and_extract(
                black_box(&field),
                black_box(ORIGIN),
                black_box(DIMS),
                black_box(VOXEL),
            );
            black_box(&r);
        })
    });
}

/// 基线报告（顶点 ∕ 索引 ∕ `≤ 2ms` 目标判定；`criterion` 主循环外单次直测）。
fn 基线报告() {
    let field = 场();
    let t0 = std::time::Instant::now();
    let arr = sample_to_array(&field, ORIGIN, DIMS, VOXEL);
    let 采样ms = t0.elapsed().as_secs_f64() * 1000.0;
    let t1 = std::time::Instant::now();
    let r = semon::render::surface_nets::extract(&arr, DIMS, ORIGIN, VOXEL);
    let 提取ms = t1.elapsed().as_secs_f64() * 1000.0;
    let 全ms = 采样ms + 提取ms;
    println!("[基线报告] 32³ ∕ dims = {DIMS:?} ∕ origin = {ORIGIN:?} ∕ voxel = {VOXEL}");
    println!("[基线报告] 顶点数 = {} ∥ 索引数 = {} ∥ 三角形 = {}", r.vertices.len(), r.indices.len(), r.indices.len() / 3);
    println!("[基线报告] 单次直测：采样 = {采样ms:.3} ms ∥ 提取 = {提取ms:.3} ms ∥ 全管线 = {全ms:.3} ms");
    println!(
        "[基线报告] ≤ 2ms 目标：提取 {} ∥ 全管线 {}（判定口径 = 单次直测；criterion 均值见上方基准输出）",
        if 提取ms <= 2.0 { "满足" } else { "★ 超标" },
        if 全ms <= 2.0 { "满足" } else { "★ 超标" }
    );
    // LOD 对照（信息项）：Mid ∕ Far 的提取耗时 ∕ 顶点数
    for (名, lod) in [("Mid", Lod::Mid), ("Far", Lod::Far)] {
        let dims = lod.sample_dims();
        let vs = VOXEL * lod.step() as f32;
        let t = std::time::Instant::now();
        let arr = sample_to_array(&field, ORIGIN, dims, vs);
        let 采样 = t.elapsed().as_secs_f64() * 1000.0;
        let t = std::time::Instant::now();
        let r = semon::render::surface_nets::extract(&arr, dims, ORIGIN, vs);
        let 提取 = t.elapsed().as_secs_f64() * 1000.0;
        println!(
            "[LOD 对照·{名}] dims = {dims:?} ∥ 采样 = {采样:.3} ms ∥ 提取 = {提取:.3} ms ∥ 顶点 = {} ∥ 索引 = {}",
            r.vertices.len(),
            r.indices.len()
        );
    }
}

fn bench_all(c: &mut Criterion) {
    基线报告();
    bench_sample_only(c);
    bench_extract_only(c);
    bench_sample_and_extract(c);
}

criterion_group!(benches, bench_all);
criterion_main!(benches);
