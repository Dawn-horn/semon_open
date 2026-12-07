//! 持续自由探索：cargo run --example render_demo
//! 自动验收：cargo run --example render_demo -- --benchmark --show-hud

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::tasks::{Task, TaskPool, TaskPoolBuilder};
use bevy::window::PrimaryWindow;

use semon::render::app::{build_terrain_app_带配置, 读取阴影配置};
use semon::render::chunk::{ChunkCoord, 所在块坐标};
use semon::render::density::{DensityField, sample_to_array_sequential, 体积密度场};
use semon::render::surface_nets::{SurfaceNetsResult, extract_interpolated};

const CHUNK_SIZE: f32 = 8.0;
const VOXEL_SIZE: f32 = 0.5;
const SAMPLE_DIMS: [usize; 3] = [18; 3];
const RADIUS: i32 = 6;
const MIN_Y: i32 = -2;
const MAX_Y: i32 = 0;
const FLIGHT_SECONDS: f32 = 8.0;
const FLIGHT_SPEED: f32 = 12.0;
const OUTPUT: &str = ".dsh/work/terrain-polish";
const BUDGET: Duration = Duration::from_millis(2);
const MAX_UPLOADS: usize = 2;
const MAX_READY: usize = 12;

#[derive(Resource)]
struct DemoConfig { benchmark: bool, show_hud: bool, shadows: bool }
#[derive(Resource)]
struct TerrainPool(TaskPool);
#[derive(Resource)]
struct TerrainMaterial(Handle<StandardMaterial>);

#[derive(Resource, Default)]
struct StreamState {
    loaded: HashMap<ChunkCoord, Option<Entity>>,
    running: HashMap<ChunkCoord, Task<Option<Mesh>>>,
    ready: VecDeque<(ChunkCoord, Mesh)>,
    wanted: Vec<ChunkCoord>,
    center: Option<ChunkCoord>,
    added: usize,
    removed: usize,
    max_running: usize,
    max_loaded: usize,
}

impl StreamState {
    fn settled(&self) -> bool {
        !self.wanted.is_empty() && self.wanted.iter().all(|c| self.loaded.contains_key(c))
    }
    fn near_missing(&self) -> usize {
        let Some(center) = self.center else { return 0 };
        self.wanted.iter().filter(|c| {
            horizontal_distance(**c, center) <= 3 && !self.loaded.contains_key(c)
        }).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase { Loading, CaptureA, Warmup, Flight, Settle, CaptureB, Finished }

#[derive(Resource)]
struct BenchmarkState {
    phase: Phase,
    since: Instant,
    frames: u32,
    start: Vec3,
    screenshot_pending: bool,
    screenshot_error: Option<String>,
    screenshot_count: usize,
    missing_frames: usize,
    max_missing: usize,
    distance: f32,
}

impl BenchmarkState {
    fn enter(&mut self, phase: Phase) {
        self.phase = phase;
        self.since = Instant::now();
        self.frames = 0;
    }
}

#[derive(Clone, Copy)]
struct FrameSample { ms: f64, phase: Phase, uploads: usize }

#[derive(Resource, Default)]
struct FrameStats {
    previous: Option<Instant>,
    previous_phase: Option<Phase>,
    uploads: usize,
    recent: VecDeque<f64>,
    all: Vec<FrameSample>,
}

#[derive(Component)]
struct StatusText;
#[derive(Component)]
struct HelpPanel;

fn initial_view() -> Transform {
    Transform::from_xyz(-16.0, 7.5, -16.0)
        .looking_at(Vec3::new(8.0, -0.5, 12.0), Vec3::Y)
}

fn terrain_field() -> 体积密度场 {
    let mut field = 体积密度场::new(0.0, 42);
    field.位移振幅 = 5.5;
    field.位移频率 = 0.04;
    field
}

fn main() -> AppExit {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("Semon 地形探索\n默认：自由探索\n--benchmark：8 秒自动飞行、截图、报告并退出\n--show-hud：基准截图保留界面\n--no-shadows：关闭阴影作性能对照\nWASD 移动 / 左键拖动转向 / Space、E 上升 / Q、Ctrl 下降 / Shift 加速 / R 重置 / F1 提示 / F12 截图 / Esc 退出");
        return AppExit::Success;
    }
    for arg in &args {
        if !["--benchmark", "--show-hud", "--no-shadows"].contains(&arg.as_str()) {
            eprintln!("未知参数：{arg}；使用 --help 查看用法");
            std::process::exit(2);
        }
    }
    let benchmark = args.iter().any(|a| a == "--benchmark");
    let mut shadow_config = 读取阴影配置();
    if args.iter().any(|a| a == "--no-shadows") {
        shadow_config.开阴影 = false;
        shadow_config.档位 = "B";
    }
    let config = DemoConfig {
        benchmark,
        show_hud: !benchmark || args.iter().any(|a| a == "--show-hud"),
        shadows: shadow_config.开阴影,
    };
    if let Err(e) = std::fs::create_dir_all(OUTPUT) {
        eprintln!("无法创建输出目录 {OUTPUT}：{e}");
        std::process::exit(1);
    }
    let workers = std::thread::available_parallelism().map_or(2, |n| (n.get() / 4).clamp(2, 4));
    let pool = TaskPoolBuilder::new().num_threads(workers).thread_name("terrain".into()).build();
    println!("Semon 地形探索 · {} · {workers} 个地形线程 · 水平半径 {RADIUS}",
        if benchmark { "自动验收" } else { "自由探索：按 F1 查看操作，Esc 退出" });
    let mut app = build_terrain_app_带配置(shadow_config);
    app.insert_resource(config)
        .insert_resource(TerrainPool(pool))
        .insert_resource(StreamState::default())
        .insert_resource(FrameStats::default())
        .insert_resource(BenchmarkState {
            phase: Phase::Loading, since: Instant::now(), frames: 0,
            start: initial_view().translation, screenshot_pending: false,
            screenshot_error: None, screenshot_count: 0,
            missing_frames: 0, max_missing: 0, distance: 0.0,
        })
        .insert_resource(ClearColor(Color::srgb(0.47, 0.64, 0.77)))
        .add_systems(Startup, setup)
        .add_systems(Update, (
            measure_frame, camera_controls, benchmark_motion, stream_chunks,
            benchmark_flow, update_hud, keyboard_actions, stamp_phase,
        ).chain());
    app.run()
}

fn setup(
    mut commands: Commands, config: Res<DemoConfig>,
    mut materials: ResMut<Assets<StandardMaterial>>, mut fonts: ResMut<Assets<Font>>,
) {
    commands.insert_resource(TerrainMaterial(materials.add(StandardMaterial {
        base_color: Color::WHITE, perceptual_roughness: 1.0, reflectance: 0.12, ..default()
    })));
    if !config.show_hud { return; }
    // 嵌入仓库现有中文字体，直接运行 exe 时不依赖 assets 相对路径。
    let font = fonts.add(Font::try_from_bytes(
        include_bytes!("../fonts/HarmonyOS_SansSC_Semibold.ttf").to_vec()
    ).expect("仓库内中文字体必须有效"));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute, left: px(22), top: px(22),
            padding: UiRect::all(px(16)), flex_direction: FlexDirection::Column,
            row_gap: px(6), ..default()
        }, BackgroundColor(Color::srgba(0.025, 0.05, 0.055, 0.82)),
    )).with_children(|parent| {
        parent.spawn((Text::new("SEMON / 荒野漫游"),
            TextFont { font: font.clone(), font_size: 22.0, ..default() },
            TextColor(Color::srgb(0.88, 0.95, 0.84))));
        parent.spawn((Text::new("正在准备周围地形…"), StatusText,
            TextFont { font: font.clone(), font_size: 14.0, ..default() },
            TextColor(Color::srgb(0.72, 0.81, 0.80))));
    });
    commands.spawn((HelpPanel,
        Node {
            position_type: PositionType::Absolute, left: px(22), bottom: px(22),
            max_width: percent(95), padding: UiRect::all(px(16)), ..default()
        }, BackgroundColor(Color::srgba(0.025, 0.05, 0.055, 0.82)),
    )).with_children(|parent| {
        parent.spawn((Text::new("WASD  移动     左键拖动  转向     Shift  加速\n空格 / E  上升     Q / Ctrl  下降     R  回到起点\nF1  隐藏提示     F12  截图     Esc  退出"),
            TextFont { font, font_size: 15.0, ..default() },
            TextColor(Color::srgb(0.90, 0.94, 0.91))));
    });
}

fn horizontal_distance(a: ChunkCoord, b: ChunkCoord) -> i32 {
    (a.0[0] - b.0[0]).abs().max((a.0[2] - b.0[2]).abs())
}

fn desired_chunks(center: ChunkCoord) -> Vec<ChunkCoord> {
    let mut wanted = Vec::new();
    for dx in -RADIUS..=RADIUS {
        for dz in -RADIUS..=RADIUS {
            for y in MIN_Y..=MAX_Y {
                wanted.push(ChunkCoord([center.0[0] + dx, y, center.0[2] + dz]));
            }
        }
    }
    wanted.sort_by_key(|c| {
        let dx = c.0[0] - center.0[0];
        let dz = c.0[2] - center.0[2];
        (dx * dx + dz * dz, -c.0[1])
    });
    wanted
}

fn poll_ready<T>(task: &mut Task<T>) -> Option<T> {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match std::pin::Pin::new(task).poll(&mut cx) {
        std::task::Poll::Ready(value) => Some(value),
        std::task::Poll::Pending => None,
    }
}

fn stream_chunks(
    mut commands: Commands, cameras: Query<&Transform, With<Camera3d>>,
    mut state: ResMut<StreamState>, pool: Res<TerrainPool>, material: Res<TerrainMaterial>,
    mut meshes: ResMut<Assets<Mesh>>, mut stats: ResMut<FrameStats>,
) {
    let start = Instant::now();
    let Ok(camera) = cameras.single() else { return };
    let center = 所在块坐标(camera.translation.to_array(), CHUNK_SIZE);
    let horizontal = ChunkCoord([center.0[0], 0, center.0[2]]);
    if state.center != Some(horizontal) {
        state.center = Some(horizontal);
        state.wanted = desired_chunks(horizontal);
        let stale: Vec<_> = state.loaded.keys().copied()
            .filter(|c| horizontal_distance(*c, horizontal) > RADIUS + 2).collect();
        for coord in stale {
            if let Some(Some(entity)) = state.loaded.remove(&coord) { commands.entity(entity).despawn(); }
            state.removed += 1;
        }
        state.ready.retain(|(c, _)| horizontal_distance(*c, horizontal) <= RADIUS + 2);
        state.running.retain(|c, _| horizontal_distance(*c, horizontal) <= RADIUS + 2);
    }
    // 按距离收割，避免 HashMap 随机顺序让近块排在远块后面。
    let mut finished: Vec<_> = state.running.iter().filter(|(_, t)| t.is_finished())
        .map(|(c, _)| *c).collect();
    finished.sort_by_key(|c| horizontal_distance(*c, horizontal));
    for coord in finished.into_iter().take(8) {
        if state.ready.len() >= MAX_READY || start.elapsed() >= BUDGET { break; }
        let Some(mut task) = state.running.remove(&coord) else { continue };
        match poll_ready(&mut task) {
            Some(Some(mesh)) => state.ready.push_back((coord, mesh)),
            Some(None) => { state.loaded.insert(coord, None); state.added += 1; }
            None => { state.running.insert(coord, task); }
        }
    }
    for _ in 0..MAX_UPLOADS {
        if start.elapsed() >= BUDGET { break; }
        let Some((coord, mesh)) = state.ready.pop_front() else { break };
        let entity = commands.spawn((Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.0.clone()), Transform::default())).id();
        state.loaded.insert(coord, Some(entity));
        state.added += 1;
        stats.uploads += 1;
    }
    let ready_coords: HashSet<_> = state.ready.iter().map(|(c, _)| *c).collect();
    let capacity = (pool.0.thread_num() * 2).saturating_sub(state.running.len());
    let missing: Vec<_> = state.wanted.iter().copied().filter(|c|
        !state.loaded.contains_key(c) && !state.running.contains_key(c) && !ready_coords.contains(c)
    ).take(capacity.min(4)).collect();
    if state.ready.len() < MAX_READY {
        for coord in missing {
            if start.elapsed() >= BUDGET { break; }
            state.running.insert(coord, pool.0.spawn(async move { build_chunk(coord) }));
        }
    }
    state.max_running = state.max_running.max(state.running.len());
    state.max_loaded = state.max_loaded.max(state.loaded.len());
}

fn build_chunk(coord: ChunkCoord) -> Option<Mesh> {
    let field = terrain_field();
    let origin = coord.0.map(|v| v as f32 * CHUNK_SIZE);
    let density = sample_to_array_sequential(&field, origin, SAMPLE_DIMS, VOXEL_SIZE);
    let SurfaceNetsResult { vertices, indices } =
        extract_interpolated(&density, SAMPLE_DIMS, origin, VOXEL_SIZE);
    if indices.is_empty() { return None; }
    let mut normals = Vec::with_capacity(vertices.len());
    let mut colors = Vec::with_capacity(vertices.len());
    for &v in &vertices {
        // 正密度为固体，外法线取负梯度。共享位置采样相同，避免块边明暗接缝。
        let e = 0.12;
        let mut gradient = [0.0; 3];
        for axis in 0..3 {
            let mut lo = v;
            let mut hi = v;
            lo[axis] -= e;
            hi[axis] += e;
            gradient[axis] = field.sample(lo) - field.sample(hi);
        }
        let normal = Vec3::from_array(gradient).try_normalize().unwrap_or(Vec3::Y);
        normals.push(normal.to_array());
        let grass_weight = ((normal.y - 0.65) / 0.28).clamp(0.0, 1.0);
        let variation = ((v[0] * 0.18).sin() * (v[2] * 0.13).cos() * 0.5 + 0.5).clamp(0.0, 1.0);
        let grass = Vec3::new(0.16, 0.27, 0.10).lerp(Vec3::new(0.32, 0.42, 0.15), variation);
        let c = Vec3::new(0.31, 0.29, 0.25).lerp(grass, grass_weight);
        // Bevy 顶点色用线性空间；直接填 sRGB 会发白。
        colors.push(Color::srgb(c.x, c.y, c.z).to_linear().to_f32_array());
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    Some(mesh)
}

fn measure_frame(
    mut stats: ResMut<FrameStats>, config: Res<DemoConfig>,
) {
    let now = Instant::now();
    if let Some(previous) = stats.previous {
        let ms = now.duration_since(previous).as_secs_f64() * 1000.0;
        stats.recent.push_back(ms);
        if stats.recent.len() > 120 { stats.recent.pop_front(); }
        if config.benchmark {
            // 上一 Update 上传次数归入刚结束的帧，不标到当前帧。
            let sample = FrameSample {
                ms, phase: stats.previous_phase.unwrap_or(Phase::Loading), uploads: stats.uploads,
            };
            stats.all.push(sample);
        }
    }
    stats.previous = Some(now);
    stats.uploads = 0;
    // 当前帧阶段在 Update 末尾记录，包含本帧发生的阶段切换。
}

fn stamp_phase(mut stats: ResMut<FrameStats>, run: Res<BenchmarkState>) {
    stats.previous_phase = Some(run.phase);
}

fn camera_controls(
    config: Res<DemoConfig>, time: Res<Time>, keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>, mouse: Res<AccumulatedMouseMotion>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
    mut initialized: Local<bool>,
) {
    let Ok(mut camera) = cameras.single_mut() else { return };
    if !*initialized {
        *camera = initial_view();
        *initialized = true;
    }
    if config.benchmark || !windows.single().is_ok_and(|w| w.focused) { return; }
    if keys.just_pressed(KeyCode::KeyR) { *camera = initial_view(); return; }
    if buttons.pressed(MouseButton::Left) {
        let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
        camera.rotation = Quat::from_euler(EulerRot::YXZ,
            yaw - mouse.delta.x * 0.0022, (pitch - mouse.delta.y * 0.0022).clamp(-1.5, 1.5), 0.0);
    }
    let f = *camera.forward();
    let r = *camera.right();
    let forward = Vec3::new(f.x, 0.0, f.z).normalize_or_zero();
    let right = Vec3::new(r.x, 0.0, r.z).normalize_or_zero();
    let mut direction = Vec3::ZERO;
    for (key, delta) in [(KeyCode::KeyW, forward), (KeyCode::KeyS, -forward),
        (KeyCode::KeyD, right), (KeyCode::KeyA, -right)] {
        if keys.pressed(key) { direction += delta; }
    }
    if keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::KeyE) { direction.y += 1.0; }
    if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::KeyQ) { direction.y -= 1.0; }
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 24.0 } else { 8.0 };
    camera.translation += direction.normalize_or_zero() * speed * time.delta_secs().min(0.05);
}

fn benchmark_motion(
    config: Res<DemoConfig>, mut run: ResMut<BenchmarkState>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    if !config.benchmark || run.phase != Phase::Flight { return; }
    if let Ok(mut camera) = cameras.single_mut() {
        let distance = run.since.elapsed().as_secs_f32().min(FLIGHT_SECONDS) * FLIGHT_SPEED;
        camera.translation = run.start + Vec3::X * distance;
        run.distance = distance;
    }
}

fn capture(commands: &mut Commands, run: &mut BenchmarkState, name: &str) {
    let path = format!("{OUTPUT}/{name}.png");
    run.screenshot_pending = true;
    commands.spawn(Screenshot::primary_window()).observe(
        move |event: On<ScreenshotCaptured>, mut state: ResMut<BenchmarkState>| {
            let result = event.image.clone().try_into_dynamic()
                .map_err(|e| format!("{e:?}"))
                .and_then(|img| img.to_rgb8().save(&path).map_err(|e| e.to_string()));
            if let Err(e) = result { state.screenshot_error = Some(format!("{path}: {e}")); }
            else { state.screenshot_count += 1; println!("[截图] {path}"); }
            state.screenshot_pending = false;
        }
    );
}

fn benchmark_flow(
    mut commands: Commands, config: Res<DemoConfig>, mut run: ResMut<BenchmarkState>,
    stream: Res<StreamState>, stats: Res<FrameStats>, mut exit: MessageWriter<AppExit>,
) {
    if !config.benchmark || run.phase == Phase::Finished { return; }
    run.frames += 1;
    if let Some(error) = &run.screenshot_error {
        eprintln!("[验收失败] 截图写入失败：{error}");
        exit.write(AppExit::error()); run.enter(Phase::Finished); return;
    }
    if run.since.elapsed() > Duration::from_secs(60) {
        eprintln!("[验收失败] {:?} 阶段超时；未加载 {} 块", run.phase,
            stream.wanted.iter().filter(|c| !stream.loaded.contains_key(c)).count());
        exit.write(AppExit::error()); run.enter(Phase::Finished); return;
    }
    match run.phase {
        Phase::Loading if stream.settled() && run.frames >= 60 => {
            println!("[阶段] 已加载 {} 块，拍摄起点", stream.loaded.len());
            run.enter(Phase::CaptureA); capture(&mut commands, &mut run, "start");
        }
        Phase::CaptureA if !run.screenshot_pending => run.enter(Phase::Warmup),
        Phase::Warmup if run.frames >= 30 && run.since.elapsed().as_secs_f32() >= 0.5 => {
            run.enter(Phase::Flight); println!("[阶段] 真实计时飞行 8 秒 / 96 单位");
        }
        Phase::Flight => {
            let missing = stream.near_missing();
            if missing > 0 { run.missing_frames += 1; }
            run.max_missing = run.max_missing.max(missing);
            if run.since.elapsed().as_secs_f32() >= FLIGHT_SECONDS { run.enter(Phase::Settle); }
        }
        Phase::Settle if stream.settled() && run.frames >= 10 => {
            run.enter(Phase::CaptureB); capture(&mut commands, &mut run, "finish");
        }
        Phase::CaptureB if !run.screenshot_pending => {
            let report = build_report(&stats, &stream, &run, &config);
            println!("{report}");
            let path = format!("{OUTPUT}/performance.txt");
            let success = match std::fs::write(&path, report) {
                Ok(()) => { println!("[报告] {path}"); run.missing_frames == 0 && run.screenshot_count == 2 }
                Err(e) => { eprintln!("报告写入失败：{e}"); false }
            };
            exit.write(if success { AppExit::Success } else { AppExit::error() });
            run.enter(Phase::Finished);
        }
        _ => {}
    }
}

fn summarize(values: &[f64]) -> String {
    if values.is_empty() { return "无样本".into(); }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let worst_count = ((n as f64 * 0.01).ceil() as usize).max(1);
    let low_ms = sorted[n - worst_count..].iter().sum::<f64>() / worst_count as f64;
    let p99 = sorted[((n as f64 * 0.99).ceil() as usize).clamp(1, n) - 1];
    format!("n={n} | 平均 {mean:.2} ms / {:.1} FPS | 1% low {:.1} FPS ({low_ms:.2} ms) | p99 {p99:.2} ms | 最大 {:.2} ms",
        1000.0 / mean, 1000.0 / low_ms, sorted[n - 1])
}

fn build_report(stats: &FrameStats, stream: &StreamState, run: &BenchmarkState, config: &DemoConfig) -> String {
    let mut report = format!("Semon 地形探索 / 墙钟帧时间报告\n计时：连续 Update 起点 Instant 差值，无 250 ms 截断。\n飞行单列：截图、加载、预热不混入飞行样本；旧 Time 口径不可直接对比。\n构建：{} | 阴影：{} | 体素：{VOXEL_SIZE} | 半径：{RADIUS}\n",
        if cfg!(debug_assertions) { "debug" } else { "release" }, config.shadows);
    for (name, phase) in [("加载", Phase::Loading), ("截图 A", Phase::CaptureA),
        ("预热", Phase::Warmup), ("飞行", Phase::Flight), ("补齐", Phase::Settle), ("截图 B", Phase::CaptureB)] {
        let values: Vec<_> = stats.all.iter().filter(|f| f.phase == phase).map(|f| f.ms).collect();
        let _ = writeln!(report, "[{name}] {}", summarize(&values));
    }
    for (name, uploaded) in [("飞行/上传帧", true), ("飞行/无上传帧", false)] {
        let values: Vec<_> = stats.all.iter().filter(|f| f.phase == Phase::Flight && (f.uploads > 0) == uploaded)
            .map(|f| f.ms).collect();
        let _ = writeln!(report, "[{name}] {}", summarize(&values));
    }
    let _ = writeln!(report, "[流送验收] 实际位移 {:.2} / 96.00 | 近处缺块帧 {} | 最大缺块 {} | 截图成功 {} / 2\n[资源] 在途任务峰值 {} | 在载峰值 {} | 累计新增 {} | 累计卸载 {}",
        run.distance, run.missing_frames, run.max_missing, run.screenshot_count,
        stream.max_running, stream.max_loaded, stream.added, stream.removed);
    report
}

fn update_hud(
    config: Res<DemoConfig>, time: Res<Time<Real>>, stream: Res<StreamState>, stats: Res<FrameStats>,
    run: Res<BenchmarkState>,
    cameras: Query<&Transform, With<Camera3d>>, mut labels: Query<&mut Text, With<StatusText>>,
    mut next: Local<f64>,
) {
    let taking_picture = matches!(run.phase, Phase::CaptureA | Phase::CaptureB);
    if !config.show_hud || (time.elapsed_secs_f64() < *next && !taking_picture) { return; }
    *next = time.elapsed_secs_f64() + 0.2;
    let Ok(camera) = cameras.single() else { return };
    let mean = stats.recent.iter().sum::<f64>() / stats.recent.len().max(1) as f64;
    let ready = stream.wanted.iter().filter(|c| stream.loaded.contains_key(c)).count();
    let state = if ready == stream.wanted.len() { "视野已就绪" } else { "地形生成中" };
    for mut label in &mut labels {
        label.0 = format!("{state}  {ready}/{}   ·   {:.0} FPS\n位置  {:.0} / {:.0} / {:.0}   ·   {}",
            stream.wanted.len(), if mean > 0.0 { 1000.0 / mean } else { 0.0 },
            camera.translation.x, camera.translation.y, camera.translation.z,
            if config.benchmark { "自动验收" } else { "自由飞行" });
    }
}

fn keyboard_actions(
    mut commands: Commands, keys: Res<ButtonInput<KeyCode>>, config: Res<DemoConfig>,
    mut run: ResMut<BenchmarkState>, mut help: Query<&mut Visibility, With<HelpPanel>>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) { exit.write(AppExit::Success); }
    if config.benchmark { return; }
    if keys.just_pressed(KeyCode::F1) {
        for mut visibility in &mut help {
            *visibility = if *visibility == Visibility::Hidden { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
    if keys.just_pressed(KeyCode::F12) && !run.screenshot_pending {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default().as_millis();
        capture(&mut commands, &mut run, &format!("explore-{stamp}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_retains_surface_at_altitude_and_detects_missing_chunks() {
        let center = ChunkCoord([-5, 100, 3]);
        let wanted = desired_chunks(center);
        assert_eq!(wanted.len(), 13 * 13 * 3);
        assert_eq!(wanted.iter().copied().collect::<HashSet<_>>().len(), wanted.len());
        assert!(wanted.contains(&ChunkCoord([-5, 0, 3])));
        assert!(wanted.iter().all(|c| (MIN_Y..=MAX_Y).contains(&c.0[1])));
        assert_eq!(wanted[0], ChunkCoord([-5, 0, 3]));
        let mut state = StreamState { wanted, center: Some(center), ..default() };
        assert!(!state.settled());
        for c in &state.wanted { state.loaded.insert(*c, None); }
        assert!(state.settled());
        state.loaded.remove(&ChunkCoord([-5, 0, 3]));
        assert!(!state.settled());
        assert_eq!(state.near_missing(), 1);
    }

    #[test]
    fn frame_statistics_keep_long_stalls() {
        let result = summarize(&[10.0, 10.0, 10.0, 900.0]);
        assert!(result.contains("232.50 ms"));
        assert!(result.contains("最大 900.00 ms"));
        assert!(summarize(&[]).contains("无样本"));
    }

    #[test]
    fn wall_clock_sampler_preserves_long_frame_and_upload_attribution() {
        let mut app = App::new();
        app.insert_resource(DemoConfig { benchmark: true, show_hud: false, shadows: false });
        app.insert_resource(FrameStats {
            previous: Some(Instant::now() - Duration::from_millis(900)),
            previous_phase: Some(Phase::Flight), uploads: 2, ..default()
        });
        app.add_systems(Update, measure_frame);
        app.update();
        let stats = app.world().resource::<FrameStats>();
        assert_eq!(stats.all.len(), 1);
        assert!(stats.all[0].ms >= 900.0);
        assert_eq!(stats.all[0].phase, Phase::Flight);
        assert_eq!(stats.all[0].uploads, 2);
        assert_eq!(stats.uploads, 0);
    }

    #[test]
    fn controls_normalize_diagonals_stop_unfocused_and_reset() {
        let mut app = App::new();
        app.insert_resource(DemoConfig { benchmark: false, show_hud: false, shadows: false });
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.insert_resource(ButtonInput::<MouseButton>::default());
        app.insert_resource(AccumulatedMouseMotion::default());
        let window = app.world_mut().spawn((Window { focused: true, ..default() }, PrimaryWindow)).id();
        let camera = app.world_mut().spawn((Camera3d::default(), Transform::default())).id();
        app.add_systems(Update, camera_controls);
        app.update();
        let start = app.world().get::<Transform>(camera).unwrap().translation;
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(16));
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::KeyW); keys.press(KeyCode::KeyD);
        }
        app.update();
        let moved = app.world().get::<Transform>(camera).unwrap().translation;
        assert!(((moved - start).length() - 0.128).abs() < 0.00001);
        assert_eq!(moved.y, start.y);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        app.update();
        assert_eq!(app.world().get::<Transform>(camera).unwrap().translation, moved);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyR);
        app.update();
        assert_eq!(app.world().get::<Transform>(camera).unwrap().translation, start);
    }
}
