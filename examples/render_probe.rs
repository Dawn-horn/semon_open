//! 保留远端 t11/t13/t14 性能诊断入口：cargo run --example render_probe
//! 日常自由探索入口见 render_demo；两者共享渲染与阴影配置。
//! Sprint 2 无限块流 demo（`t7` → `t8` 仪表 → `t9` 优化 → `t10` 永不阻塞 ∕ 帧预算 ∕ 延迟构建 → **`t11` 帧时间仪表墙钟化**）。
//!
//! **目标 = 飞到哪生成到哪 ∕ 无限世界 ∕ 0.1% low ≤ 16ms。**
//! 管线（每帧，`Update`；★ `t10` 四原则）：
//!   ① `块流调度`：`Camera Transform` → `所在块坐标` → 缺失块按契曼距离排序 → 每帧 ≤`4` 任务
//!      spawn 到 `ComputeTaskPool`；worker 侧产出**完整 `Mesh`**（顶点 ∕ 索引 ∕ 平滑法线全在
//!      worker ⇒ **A3 延迟构建**）；
//!   ② `提取收割`：**只收割 `is_finished` 任务**，`poll_once` 非阻塞取值（**`block_on` 全删**
//!      ⇒ **A1 永不阻塞**；未完成留队列下帧续收）⇒ 每帧 ≤`2`；
//!   ②′ `上传系统`：每帧 ≤`1` 个 `Mesh` → 主线程只做 `Assets::add` → `Commands::spawn` **延迟
//!      实体**（**A4**：下一帧应用 ⇒ 零帧内开销）；
//!   ③ `卸载系统`：`应卸载`（契曼 > R+1 迟滞）⇒ `despawn`；
//!   ④ **A2 帧预算**：本帧块流操作起点计时 ⇒ 任何一步超 `8ms` ⇒ 立即停止 ⇒ 下帧续。
//! **自动飞行验证**：加载稳定 → 截图 A → 自动飞行 `8 s` → 截图 B → 退出 ＋ 完整统计 ＋ t9 基线对照。
//! ★ **`t11` 仪表墙钟化**：帧时间来源 = `Instant` 相邻帧差（**不取自 `Time` ∕ `Time<Virtual>`** ⇒
//!   不受 `max_delta = 250 ms` 硬截断）；同帧另记 `Time<Virtual>` delta 作**可失败对照**；
//!   报告含**截断自检**告警行（存在恰好等于 `250.000` 的帧 ⇒ 响亮告警，不得静默）。
//! ★ **`t13` 启动尖峰归因 ∕ 消除**：新增**逐帧三段分解**（`上帧尾段(含渲染 ∕ present)` ∕
//!   `本帧前段(Update 其它系统)` ∕ `块流(三个块流系统)`，三段和 == 墙钟帧时间）＋ `[里程碑]`
//!   （进程起点 → `main` 各阶段 → `Startup` → 帧1）＋ **`SEMON_WARMUP=on|off` 预热开关**
//!   （`Startup` 期挂 1 枚**亚像素三角**，顶点布局与块流一致 ⇒ 预热首次 PBR 管线特化）。
//! ★ **口径未改**：统计仍逐字用 `t11` 的 `[全程]` ∕ `[稳态]` ∕ `[阶段·*]` 行。
//! ★ **只调用不改**：`surface_nets` ∕ `density` ∕ `chunk` ∕ `plugin` 均按现役契约（本单 `outOfScope`）。

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;
use std::time::Instant;

use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::tasks::{ComputeTaskPool, Task, TaskPool};

use semon::render::app::{build_terrain_app_带配置, 读取阴影配置, 阴影配置};
use semon::render::chunk::{所在块坐标, 应卸载, 块距离, ChunkCoord};
use semon::render::density::{sample_and_extract, 体积密度场};
use semon::render::surface_nets::SurfaceNetsResult;

/// 高度基准 ∕ 种子（`体积密度场`；同 `seed` ⇒ 三台 Perlin 确定 ⇒ 逐位可复现）。
const 高度基准: f32 = 0.0;
const 密度种子: u64 = 42;
/// 块世界尺寸（与 `plugin::CHUNK_WORLD_SIZE` 同值口径）。
const 块尺寸: f32 = 8.0;
/// 体素尺寸（= `块尺寸 / 32`，与 `chunk::Lod::Near` 口径一致）。
const 体素: f32 = 0.25;
/// 采样维度（= `CHUNK_DIMS + 2` 共享边界圈，与 `chunk::SAMPLE_DIMS` 同口径）。
const 采样维度: [usize; 3] = [34, 34, 34];
/// 渲染半径（块；契曼距离 ∕ 立方环 `−R..=R`；派单 A2 指定 `R = 3`）。
const 渲染半径: i32 = 3;
/// 每帧最多入队的提取任务数（`t9` A3：`8 → 4`，摊平 `ComputeTaskPool` 负载）。
const 每帧提取上限: usize = 4;
/// 每帧最多收割的已完成任务数（`t9` A1 ∕ `t10` A1：`poll_once` 非阻塞取值）。
const 每帧收割上限: usize = 2;
/// 每帧最多上传的 `Mesh` 数（`t9` A2 ∕ `t10` A4：`Commands::spawn` 延迟实体）。
const 每帧上传上限: usize = 1;
/// 已提取待上传队列容量（收割背压：队列满 ⇒ 暂停收割，已完成任务留 `提取中` 下帧续收）。
const 已提取上限: usize = 4;
/// 帧预算（`t10` A2）：本帧块流操作总时长上限 —— 超出 ⇒ 立即停止 ⇒ 下帧续。
const 帧预算ms: f64 = 8.0;
/// 自动飞行速度（世界单位 ∕ 秒）与时长（秒）。
const 飞行速度: f32 = 12.0;
const 飞行秒: f32 = 8.0;
/// 加载稳定兜底（秒）：加载阶段超时也进入飞行阶段（截图内容如实反映当时状态）。
const 加载兜底秒: u64 = 40;
const 截图A路径: &str = ".dsh/work/p3/screenshot-stream-a.png";
const 截图B路径: &str = ".dsh/work/p3/screenshot-stream-b.png";
/// 帧时间环形缓冲容量（`t8` A1）与报告目录（`t10` `p4fix2` → `t11` → `t13` → **`t14`**）。
/// ★ 报告文件名含阴影档与预热档 ⇒ **同一产物多跑互不覆盖**。
const 帧缓冲容量: usize = 1000;
const 报告目录: &str = ".dsh/work/t14";
/// `t13` 逐帧分解诊断的打印行数（`[帧诊断]` 只印前 N 帧；只影响 stdout，**不入统计**）。
const 诊断帧数: usize = 12;
/// ★ `t11` 截断自检的判别常数 = `bevy_time 0.18.1` `Time<Virtual>` 的 `DEFAULT_MAX_DELTA`
/// （= `Duration::from_millis(250)`，现场复核 `virt.rs`）。**仅**用于扫描「是否存在被截断的帧」，
/// **不参与**任何帧时间统计。
const 截断常数ms: f64 = 250.0;
/// 稳态口径（补充信息项）：跳过前 N 帧（启动 ∕ GPU 初始化抖动不计入稳态判定面）。
const 稳态起始帧: usize = 30;

/// ★ `t9` 基线读数（A4 对照基准；实测于 `t9` 同飞行路径，见 `.dsh/work/p4fix/性能报告-优化后.txt`）。
const 基线_平均帧ms: f64 = 16.08;
const 基线_low1ms: f64 = 150.66;
const 基线_low01ms: f64 = 250.00;
const 基线_p99ms: f64 = 37.67;
const 基线_提取帧ms: f64 = 18.97;
const 基线_非提取帧ms: f64 = 9.47;

/// 墙钟帧计时（**`t11` 核心**）：帧时间来源 = `Instant` 相邻帧差。
/// ★ **不取自** `Time` ∕ `Time<Virtual>` ⇒ **不受 `max_delta = 250 ms` 截断**。
#[derive(Resource)]
struct 墙钟计时 {
    /// 上一帧 `帧表系统` 执行时刻。
    上帧: Instant,
}

/// `t13` 帧起点（`Update` 第一个系统打点）——供三段分解用。
/// ★ 用**具名字段**而非元组结构体：元组结构体的构造子在**值命名空间** ⇒ 与之同名的函数参数会
/// 触发 `E0530`（`P-22` 家族，本单实测 3 例）；具名字段结构体只在类型命名空间 ⇒ 无此冲突。
#[derive(Resource)]
struct 帧起点 {
    时: Instant,
}
/// `t13` 进程起点（`main` 第一行）——里程碑 `T+` 基准（同上：具名字段，避免 `E0530`）。
#[derive(Resource)]
struct 进程起点 {
    时: Instant,
}
/// `t13` 预热开关（`SEMON_WARMUP`）；`off` = 对照组。
#[derive(Resource)]
struct 预热开关(bool);
/// `t14` 本次运行的报告落盘路径（含阴影档 ＋ 预热档）。
#[derive(Resource)]
struct 报告落盘(String);
/// `t14` 本次阴影配置（逐字环境变量取值随报告落盘 ⇒ 抗污染：差异面必须逐字列出）。
#[derive(Resource)]
struct 本次阴影配置(阴影配置);
/// `t14` 上一帧 `帧表系统` 的执行时刻（= `t_R(N−1)`，供 `Last` 切分算 `Update 尾部`）。
#[derive(Resource)]
struct 上帧记录点 {
    时: Instant,
}
/// `t14` `Last` 调度起 ∕ 末打点（`有 = false` ⇒ 首帧尚无上一帧的 `Last` 打点）。
#[derive(Resource)]
struct Last打点 {
    起: Instant,
    末: Instant,
    有: bool,
}

/// `t13` 里程碑打印（`T+` 相对进程起点；只走 stdout）。
fn 里程碑(起点: Instant, 名: &str) {
    println!(
        "[里程碑] T+{:.2} ms :: {名}",
        起点.elapsed().as_secs_f64() * 1000.0
    );
}

/// `t13` 读取预热开关：`SEMON_WARMUP=on|off`（缺省 `off`）。
/// ★ 其它取值 ⇒ **响亮失败**（`panic!`），**不静默取缺省**（否则开关对照会变成假对照）。
fn 读取预热开关() -> bool {
    match std::env::var("SEMON_WARMUP").ok().as_deref() {
        None => false,
        Some("off") => false,
        Some("on") => true,
        Some(其它) => panic!("SEMON_WARMUP 只接受 on|off，实收 {其它:?}"),
    }
}

/// 单帧记录（`t8` A1 ∕ A3；`t11` 增虚拟对照列；**`t13` 增三段分解 ＋ 实体数**）。
#[derive(Clone, Copy, Debug)]
struct 帧记录 {
    /// 本帧**墙钟**时长 ms（`Instant` 相邻帧差；**`t11` 起 = 唯一统计口径**）。
    帧时间ms: f64,
    /// 同帧 `Time<Virtual>::delta_secs_f64() × 1000` ms（**仅作墙钟 ∕ 虚拟对照**，不入统计）。
    虚拟帧时间ms: f64,
    /// `t13` 三段分解①：`帧表系统(N−1)` → `帧起点(N)`（= 上帧剩余 `Update` ＋ 渲染 ＋ `present`）。
    上帧尾段ms: f64,
    /// `t13` 三段分解②：`帧起点(N)` → `块流调度` 起点（= 本帧 `Update` 的其它系统）。
    本帧前段ms: f64,
    /// `t13` 三段分解③：`块流调度` 起点 → `帧表系统(N)`（= 三个块流系统）。
    块流ms: f64,
    /// `t13`：本帧记录点时刻的 `Mesh3d` 实体数（延迟命令应用前 ⇒ 可能滞后 1 帧）。
    实体数: u32,
    /// `t14` `Last` 切分①：`帧表系统(N−1)` → `Last 起点(N−1)`（= `Update` 其余系统 ＋ `PostUpdate`）。
    上帧Update尾部ms: f64,
    /// `t14` `Last` 切分②：`Last 起点(N−1)` → `Last 末点(N−1)`（`Last` 调度内的系统）。
    上帧Last内ms: f64,
    /// `t14` `Last` 切分③：`Last 末点(N−1)` → `帧起点(N)`（= `render` 提取 ∕ 渲染 ∕ `present` ＋ winit 尾）。
    上帧渲染段ms: f64,
    /// `t14`：上述三列是否有效（首帧无「上一帧」⇒ `false`，三列写 0）。
    尾分解有效: bool,
    /// 本帧新入队提取任务数。
    入队: u32,
    /// 本帧完成提取的块数（含空结果）。
    完成: u32,
    /// 本帧生成实体的块数（上传 `Mesh`；空结果不计）。
    上传: u32,
    /// 本帧卸载的块数。
    卸载: u32,
    /// 阶段标记：`0` = 加载 ∕ `1` = 飞行 ∕ `2` = 收尾。
    阶段标记: u8,
}

/// 帧表（`t8` A1）：帧时间环形缓冲（容量 `1000`）＋ 全程向量（百分位判定面）＋ 本帧计数器。
#[derive(Resource)]
struct 帧表 {
    环形: VecDeque<f64>,
    全部: Vec<帧记录>,
    本帧入队: u32,
    本帧完成: u32,
    本帧上传: u32,
    本帧卸载: u32,
}

impl 帧表 {
    #[allow(clippy::too_many_arguments)]
    fn 记录(
        &mut self,
        墙钟ms: f64,
        虚拟ms: f64,
        上帧尾段ms: f64,
        本帧前段ms: f64,
        块流ms: f64,
        实体数: u32,
        上帧Update尾部ms: f64,
        上帧Last内ms: f64,
        上帧渲染段ms: f64,
        尾分解有效: bool,
        阶段标记: u8,
    ) {
        self.环形.push_back(墙钟ms);
        if self.环形.len() > 帧缓冲容量 {
            self.环形.pop_front();
        }
        self.全部.push(帧记录 {
            帧时间ms: 墙钟ms,
            虚拟帧时间ms: 虚拟ms,
            上帧尾段ms,
            本帧前段ms,
            块流ms,
            实体数,
            上帧Update尾部ms,
            上帧Last内ms,
            上帧渲染段ms,
            尾分解有效,
            入队: self.本帧入队,
            完成: self.本帧完成,
            上传: self.本帧上传,
            卸载: self.本帧卸载,
            阶段标记,
        });
        self.本帧入队 = 0;
        self.本帧完成 = 0;
        self.本帧上传 = 0;
        self.本帧卸载 = 0;
    }
}

/// 帧时间统计（`t8` A2）：口径见派单 §一 —— `1% low` = 最差 `1%` 帧的帧时间均值
/// （`FPS = 1000 ∕ 帧时间ms`）∕ `p` 分位 = 升序第 `⌈n·p⌉` 位（最差侧）。
#[derive(Clone, Copy, Debug)]
struct 帧统计 {
    n: usize,
    平均帧ms: f64,
    fps: f64,
    low1ms: f64,
    low01ms: f64,
    p99ms: f64,
    p999ms: f64,
    最大ms: f64,
}

/// 对帧记录切片做统计（`帧` 必须非空；调用侧保证）。
fn 统计帧(帧: &[帧记录]) -> 帧统计 {
    assert!(!帧.is_empty(), "统计帧：空切片（调用侧必须保证非空）");
    let mut t: Vec<f64> = 帧.iter().map(|r| r.帧时间ms).collect();
    t.sort_by(|a, b| a.partial_cmp(b).expect("帧时间无 NaN"));
    let n = t.len();
    let 总: f64 = t.iter().sum();
    let 平均帧ms = 总 / n as f64;
    let k1 = (((n as f64) * 0.01).ceil() as usize).max(1);
    let k01 = (((n as f64) * 0.001).ceil() as usize).max(1);
    let low1ms = t[n - k1..].iter().sum::<f64>() / k1 as f64;
    let low01ms = t[n - k01..].iter().sum::<f64>() / k01 as f64;
    let i99 = (((n as f64) * 0.99).ceil() as usize).clamp(1, n) - 1;
    let i999 = (((n as f64) * 0.999).ceil() as usize).clamp(1, n) - 1;
    帧统计 {
        n,
        平均帧ms,
        fps: 1000.0 / 平均帧ms,
        low1ms,
        low01ms,
        p99ms: t[i99],
        p999ms: t[i999],
        最大ms: t[n - 1],
    }
}

/// 统计块 → 报告行（`t8` A2 ∕ A5）。
fn 统计行(名: &str, s: 帧统计) -> String {
    format!(
        "{名}：n={}｜平均帧 {:.2} ms（FPS {:.1}）｜1% low {:.2} ms（FPS {:.1}）｜0.1% low {:.2} ms（FPS {:.1}）｜p99 {:.2} ms｜p99.9 {:.2} ms｜最大 {:.2} ms",
        s.n,
        s.平均帧ms,
        s.fps,
        s.low1ms,
        1000.0 / s.low1ms,
        s.low01ms,
        1000.0 / s.low01ms,
        s.p99ms,
        s.p999ms,
        s.最大ms
    )
}

/// 共享地形材质（`Startup` 期注册）。
#[derive(Resource)]
struct 地形材质(Handle<StandardMaterial>);

/// 块流状态：已加载（`None` = 已提取但空网格 ∕ 不生成实体）∕ 已提取待上传 ∕ 提取中任务 ∕ 累计计数。
#[derive(Resource)]
struct 块流状态 {
    起: Instant,
    已加载: HashMap<ChunkCoord, Option<Entity>>,
    /// 已收割、排队等待上传（`t9` A2 分帧；容量 = `已提取上限` 背压；`t10`：存完整 `Mesh`）。
    已提取: VecDeque<(ChunkCoord, Option<Mesh>)>,
    提取中: HashMap<ChunkCoord, Task<Option<Mesh>>>,
    累计新增: usize,
    累计卸载: usize,
}

/// 帧预算（`t10` A2）：本帧块流操作起点 ⇒ 各块流系统查 `起.elapsed()` 超 `帧预算ms` 即停。
#[derive(Resource)]
struct 帧预算 {
    起: Instant,
}

/// 流程阶段：加载（静止）→ 飞行（自动 +x）→ 收尾（稳定 20 帧 → 退出）。
#[derive(PartialEq, Clone, Copy, Debug)]
enum 阶段 {
    加载,
    飞行,
    收尾,
}

#[derive(Resource)]
struct 流程 {
    帧: u32,
    阶段: 阶段,
    阶段起帧: u32,
    已存A: bool,
    已存B: bool,
}

fn main() {
    let t0 = Instant::now();
    let 打点 = |名: &str| 里程碑(t0, 名);
    打点("main 进入");
    if let Err(e) = std::fs::create_dir_all(".dsh/work/p3") {
        panic!("创建 .dsh/work/p3 失败：{e}");
    }
    if let Err(e) = std::fs::create_dir_all(报告目录) {
        panic!("创建 {报告目录} 失败：{e}");
    }
    println!(
        "=== Sprint 2 无限块流（examples/render_demo.rs；R={渲染半径} ∕ 每帧提取上限 {每帧提取上限}）==="
    );
    println!(
        "=== 截图 A → {截图A路径}｜截图 B → {截图B路径}（飞行 {飞行秒}s @ {飞行速度} u/s）==="
    );
    // ★ `t13`：预热开关（`SEMON_WARMUP`）—— 逐字打印取值（对照臂；本单保留）。
    let 预热 = 读取预热开关();
    let 预热原文 = std::env::var("SEMON_WARMUP").unwrap_or_else(|_| "<未设置>".to_string());
    // ★ `t14`：阴影 ∕ 级联档（`SEMON_SHADOW` ∕ `SEMON_CASCADE` ∕ `SEMON_SHADOWMAP`）—— 逐字打印取值。
    let 阴影 = 读取阴影配置();
    let 报告路径 = format!(
        "{报告目录}/性能报告-阴影{}-预热{}.txt",
        阴影.档位,
        if 预热 { "on" } else { "off" }
    );
    println!(
        "=== t13 开关：SEMON_WARMUP={预热原文}（逐字）⇒ 解析为 {}｜报告 → {报告路径} ===",
        if 预热 { "on" } else { "off" }
    );
    println!("=== t14 阴影档：{}｜逐字环境变量取值：===", 阴影.档位);
    for (名, 值) in &阴影.环境变量取值 {
        println!("  {名}={值}");
    }
    println!(
        "=== t14 解析结果：shadows_enabled={}｜num_cascades={}｜shadow_map={} ===",
        阴影.开阴影, 阴影.级联数, 阴影.阴影图尺寸
    );
    let mut app = build_terrain_app_带配置(阴影.clone());
    打点("build_terrain_app_带配置 返回（含 RenderPlugin::build 内 `block_on` 的渲染器初始化 ∕ AdapterInfo）");
    app.insert_resource(ClearColor(Color::srgb(0.47, 0.65, 0.85)));
    app.insert_resource(块流状态 {
        起: Instant::now(),
        已加载: HashMap::new(),
        已提取: VecDeque::new(),
        提取中: HashMap::new(),
        累计新增: 0,
        累计卸载: 0,
    });
    app.insert_resource(帧预算 {
        起: Instant::now(),
    });
    app.insert_resource(流程 {
        帧: 0,
        阶段: 阶段::加载,
        阶段起帧: 0,
        已存A: false,
        已存B: false,
    });
    app.insert_resource(帧表 {
        环形: VecDeque::with_capacity(帧缓冲容量),
        全部: Vec::new(),
        本帧入队: 0,
        本帧完成: 0,
        本帧上传: 0,
        本帧卸载: 0,
    });
    // ★ `t11`：墙钟计时起点（首帧 = 从本次插入到首次 `帧表系统` 的墙钟间隔）。
    app.insert_resource(墙钟计时 { 上帧: Instant::now() });
    // ★ `t13`：进程起点 ∕ 帧起点 ∕ 预热开关 ∕ 报告落盘路径。
    app.insert_resource(进程起点 { 时: t0 });
    app.insert_resource(帧起点 { 时: Instant::now() });
    app.insert_resource(预热开关(预热));
    app.insert_resource(报告落盘(报告路径));
    // ★ `t14`：本次阴影配置（入报告）＋ `Last` 切分打点资源。
    app.insert_resource(本次阴影配置(阴影));
    app.insert_resource(上帧记录点 { 时: Instant::now() });
    app.insert_resource(Last打点 { 起: Instant::now(), 末: Instant::now(), 有: false });
    app.add_systems(Startup, (准备材质, 预热管线).chain());
    app.add_systems(
        Update,
        (
            帧起点标记,
            首帧校正,
            (块流调度, 提取收割, 上传系统, 卸载系统, 帧表系统).chain(),
            阶段调度,
            自动飞行,
            飞行相机,
            进度日志,
            退出调度,
        ),
    );
    // ★ `t14`：`Last` 起 ∕ 末各打一个墙钟标记 ⇒ 把「上帧尾段」切成 `Update 尾部` 与 `render+present`。
    app.add_systems(Last, (Last起点标记, Last终点标记).chain());
    打点(
        "资源插入完毕 ⇒ 即将 app.run()（后方到「Startup·准备材质」里程碑的差额 = winit 事件循环 ∕ 窗口创建 ∕ 交换链配置）",
    );
    app.run();
}

/// 注册共享材质（`Startup`）。
fn 准备材质(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    进程起点: Res<进程起点>,
) {
    里程碑(进程起点.时, "Startup·准备材质（⇒ 窗口 ∕ 交换链 ∕ winit 事件循环均在此前）");
    let h = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.52, 0.26), // 绿棕（草地基调）
        perceptual_roughness: 0.95,
        ..default()
    });
    commands.insert_resource(地形材质(h));
}

/// 首帧校正（`t4` 沿用）：视角斜上方 ∕ 环境光 500。★ `app.rs` 不在本单 inScope ⇒ 在本件改。
fn 首帧校正(
    mut 完成: Local<bool>,
    mut 相机: Query<(&mut Transform, &mut AmbientLight), (With<Camera3d>, With<AmbientLight>)>,
) {
    if *完成 {
        return;
    }
    *完成 = true;
    if let Ok((mut tf, mut 环境光)) = 相机.single_mut() {
        *tf = Transform::from_xyz(-26.0, 20.0, -26.0).looking_at(Vec3::new(0.0, -1.0, 0.0), Vec3::Y);
        环境光.brightness = 500.0;
        println!("[首帧校正] 视角 → (-26,20,-26) 斜上朝 (0,-1,0)｜环境光 300 → 500");
    }
}

/// ① 块流调度（A1 ∕ A2）：玩家块 → 立方环缺失块按契曼距离排序 → 分帧入队并行提取。
fn 块流调度(
    相机: Query<&Transform, With<Camera3d>>,
    mut 状态: ResMut<块流状态>,
    mut 帧表: ResMut<帧表>,
    mut 预算: ResMut<帧预算>,
) {
    预算.起 = Instant::now(); // A2：本帧块流预算起点
    let Ok(tf) = 相机.single() else {
        return;
    };
    let player = 所在块坐标([tf.translation.x, tf.translation.y, tf.translation.z], 块尺寸);
    // 收集缺失块（不在已加载 ∕ 不在已提取 ∕ 不在提取中）＋ 距离排序（近者先提取）。
    let mut 缺失: Vec<(i32, ChunkCoord)> = Vec::new();
    for dx in -渲染半径..=渲染半径 {
        for dy in -渲染半径..=渲染半径 {
            for dz in -渲染半径..=渲染半径 {
                let c = ChunkCoord([player.0[0] + dx, player.0[1] + dy, player.0[2] + dz]);
                let 在已提取 = 状态.已提取.iter().any(|(k, _)| *k == c);
                if !状态.已加载.contains_key(&c) && !在已提取 && !状态.提取中.contains_key(&c) {
                    缺失.push((块距离(c, player), c));
                }
            }
        }
    }
    if 缺失.is_empty() {
        return;
    }
    缺失.sort_by_key(|(d, _)| *d);
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    for (_, c) in 缺失.into_iter().take(每帧提取上限) {
        if 预算.起.elapsed().as_secs_f64() * 1000.0 > 帧预算ms {
            break; // A2：超帧预算 ⇒ 立即停止 ⇒ 下帧续
        }
        let origin = [
            c.0[0] as f32 * 块尺寸,
            c.0[1] as f32 * 块尺寸,
            c.0[2] as f32 * 块尺寸,
        ];
        // 每任务就地构造密度场（三台 Perlin 构造 ≈ 微秒级；任务自持 ⇒ `Send` 无碍）。
        // ★ `t10` A3 延迟构建：worker 侧产出**完整 `Mesh`**（顶点 ∕ 索引 ∕ 平滑法线计算全在
        //   worker thread）⇒ 主线程只做 `Assets::add`（数据已就绪 ⇒ 上传极快）。
        let task = pool.spawn(async move {
            let field = 体积密度场::new(高度基准, 密度种子);
            let r = sample_and_extract(&field, origin, 采样维度, 体素);
            if r.vertices.is_empty() {
                return None;
            }
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, r.vertices);
            mesh.insert_indices(Indices::U32(r.indices));
            Some(mesh.with_computed_smooth_normals())
        });
        状态.提取中.insert(c, task);
        帧表.本帧入队 += 1;
    }
}

/// ② 提取收割（`t9` A1 分帧）：每帧**最多 `每帧收割上限`（=2）个**已完成任务 `block_on`
/// ⇒ 消除单帧全量收割阻塞；非空结果进 `已提取` 待上传队列（背压：队列满 ⇒ 暂停收割）；
/// 空结果只记账不生成。
/// 单次非阻塞轮询（`t10` A1）：`no-op Waker` ＋ `Future::poll` 一次 —— 就绪 ⇒ `Some(输出)` ∕
/// 未就绪 ⇒ `None` ∕ **零等待**（派单伪码 `task.extract()` 的现役等价实现：`bevy_tasks 0.18.1`
/// 的 `Task` 无 `extract` ⇒ 以 `Future::poll` 一次实现同语义 ∕ `block_on` 已全删）。
fn 轮询一次<T>(task: &mut Task<T>) -> Option<T> {
    let waker = std::task::Waker::noop();
    let mut cx = std::task::Context::from_waker(waker);
    match std::pin::Pin::new(task).poll(&mut cx) {
        std::task::Poll::Ready(v) => Some(v),
        std::task::Poll::Pending => None,
    }
}

/// ② 提取收割（`t9` 分帧 ∕ **`t10` A1 永不阻塞**）：每帧**最多 `每帧收割上限`（=2）个**已完成
/// 任务，`轮询一次` 非阻塞取值（未完成任务留 `提取中` 下帧续收）；预算超限即停（A2）；
/// 非空 `Mesh` 进 `已提取` 待上传队列（背压）；空结果（`None`）只记账。
fn 提取收割(
    mut 状态: ResMut<块流状态>,
    mut 帧表: ResMut<帧表>,
    预算: Res<帧预算>,
) {
    let mut 收割数 = 0usize;
    while 收割数 < 每帧收割上限 && 状态.已提取.len() < 已提取上限 {
        if 预算.起.elapsed().as_secs_f64() * 1000.0 > 帧预算ms {
            break; // A2：超帧预算 ⇒ 立即停止 ⇒ 下帧续
        }
        let Some(c) = 状态.提取中.iter().find(|(_, t)| t.is_finished()).map(|(c, _)| *c) else {
            break;
        };
        let Some(mut task) = 状态.提取中.remove(&c) else { break };
        // ★ A1：`轮询一次`（任务已 `is_finished` ⇒ 立即返回 `Some` ∕ **零等待 ∕ 零阻塞**）。
        match 轮询一次(&mut task) {
            Some(r) => {
                状态.累计新增 += 1;
                收割数 += 1;
                帧表.本帧完成 += 1;
                if let Some(mesh) = r {
                    状态.已提取.push_back((c, Some(mesh))); // 排队等上传（≤ 每帧上传上限 ∕ 帧）
                } else {
                    状态.已加载.insert(c, None); // 全空 ∕ 全实块：记账不生成
                }
            }
            None => {
                状态.提取中.insert(c, task); // 未就绪 ⇒ 原样放回 ∕ 下帧续收
                break;
            }
        }
    }
}

/// ②′ `Mesh` 上传（`t9` A2 ∕ **`t10` A3 ∕ A4**）：每帧**最多 `每帧上传上限`（=1）个**；
/// `Mesh` **已含法线**（worker 侧构建）⇒ 主线程只做 `Assets::add`；实体经 `Commands::spawn`
/// **延迟**到下一帧应用 ⇒ 零帧内开销；预算超限即停。
fn 上传系统(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    材质: Option<Res<地形材质>>,
    mut 状态: ResMut<块流状态>,
    mut 帧表: ResMut<帧表>,
    预算: Res<帧预算>,
) {
    let Some(材质) = 材质 else { return };
    for _ in 0..每帧上传上限 {
        if 预算.起.elapsed().as_secs_f64() * 1000.0 > 帧预算ms {
            break; // A2：超帧预算 ⇒ 立即停止 ⇒ 下帧续
        }
        let Some((c, mesh)) = 状态.已提取.pop_front() else { break };
        if let Some(mesh) = mesh {
            let handle = meshes.add(mesh);
            let eid = commands
                .spawn((Mesh3d(handle), MeshMaterial3d(材质.0.clone()), Transform::default()))
                .id();
            状态.已加载.insert(c, Some(eid));
        } else {
            状态.已加载.insert(c, None);
        }
        帧表.本帧上传 += 1;
    }
}

/// ③ 卸载系统（A3）：`应卸载`（契曼 > R+1 迟滞）⇒ `despawn` ∕ 移出表（`Mesh` 句柄随实体
/// 丢弃 ⇒ bevy 资产引用计数归零 ⇒ GPU 资源释放；提取中超距的任务完成后再被本系统卸载）。
fn 卸载系统(
    mut commands: Commands,
    相机: Query<&Transform, With<Camera3d>>,
    mut 状态: ResMut<块流状态>,
    mut 帧表: ResMut<帧表>,
) {
    let Ok(tf) = 相机.single() else { return };
    let player = 所在块坐标([tf.translation.x, tf.translation.y, tf.translation.z], 块尺寸);
    let mut 卸下: Vec<ChunkCoord> = Vec::new();
    for (c, _) in &状态.已加载 {
        if 应卸载(*c, player, 渲染半径) {
            卸下.push(*c);
        }
    }
    for c in 卸下 {
        if let Some(Some(e)) = 状态.已加载.remove(&c) {
            commands.entity(e).despawn();
        }
        状态.累计卸载 += 1;
        帧表.本帧卸载 += 1;
    }
}

/// ④ 帧表系统（`t8` A1 ∕ A3；`t11` 墙钟化；**`t13` 逐帧三段分解**）：记录本帧**墙钟**时长 ＋
/// 同帧 `Time<Virtual>` delta（对照）＋ 三段分解 ＋ 块流操作计数（链在三个块流系统之后 ⇒ 计数完整）。
/// ★ 帧时间来源 = `Instant` 相邻帧差 —— `Time<Virtual>` 的 delta 被 `max_delta = 250 ms`
/// 硬截断（`bevy_time 0.18.1` `DEFAULT_MAX_DELTA`）⇒ **不得**再作帧时间统计来源。
/// ★ `t13` 分解口径（同一 `现在` 采样）：`墙钟 = 上帧尾段(含渲染 ∕ present) ＋ 本帧前段 ＋ 块流`。
fn 帧表系统(
    虚拟时间: Res<Time>,
    流程: Res<流程>,
    预算: Res<帧预算>,
    起点: Res<帧起点>,
    进程起点: Res<进程起点>,
    mut 帧表: ResMut<帧表>,
    mut 墙钟: ResMut<墙钟计时>,
    实体: Query<Entity, With<Mesh3d>>,
    last: Res<Last打点>,
    mut 上帧打点: ResMut<上帧记录点>,
) {
    let 现在 = Instant::now();
    let 墙钟ms = 现在.saturating_duration_since(墙钟.上帧).as_secs_f64() * 1000.0;
    墙钟.上帧 = 现在;
    // ★ `t11` §一.4：同一批帧同时记录 `Time::delta_secs_f64()`（**只作对照** ⇒
    //   「截断确实生效过」的可失败证据）；统计一律走上面的墙钟值。
    let 虚拟ms = 虚拟时间.delta_secs_f64() * 1000.0;
    let 标记 = match 流程.阶段 {
        阶段::加载 => 0u8,
        阶段::飞行 => 1u8,
        阶段::收尾 => 2u8,
    };
    // ★ `t13` 三段分解（同一 `现在` 采样 ⇒ 三段和 == `墙钟ms`，除浮点舍入）。
    let 本帧已用ms = 现在.saturating_duration_since(起点.时).as_secs_f64() * 1000.0;
    let 块流ms = 现在.saturating_duration_since(预算.起).as_secs_f64() * 1000.0;
    let 本帧前段ms = 预算
        .起
        .saturating_duration_since(起点.时)
        .as_secs_f64()
        * 1000.0;
    let 上帧尾段ms = (墙钟ms - 本帧已用ms).max(0.0);
    let 实体数 = 实体.iter().count() as u32;
    // ★ `t14` `Last` 切分：把「上帧尾段」再切成 `Update 尾部` ∕ `Last 内` ∕ `render+present` 三段。
    //   同一批时刻：`上帧打点.时` = `t_R(N−1)`；`last` = 第 N−1 帧 `Last` 的起 ∕ 末点；`起点.时` = `t_U(N)`。
    //   ★ 恒等式：`上帧尾段 == 更新尾部 ＋ Last内 ＋ 渲染段`（同一时间轴，除浮点舍入）。
    let (上帧更新尾ms, 上帧Lastms, 上帧渲染ms, 尾有效) = if last.有 {
        (
            last.起
                .saturating_duration_since(上帧打点.时)
                .as_secs_f64()
                * 1000.0,
            last.末.saturating_duration_since(last.起).as_secs_f64() * 1000.0,
            起点
                .时
                .saturating_duration_since(last.末)
                .as_secs_f64()
                * 1000.0,
            true,
        )
    } else {
        (0.0, 0.0, 0.0, false)
    };
    帧表.记录(
        墙钟ms,
        虚拟ms,
        上帧尾段ms,
        本帧前段ms,
        块流ms,
        实体数,
        上帧更新尾ms,
        上帧Lastms,
        上帧渲染ms,
        尾有效,
        标记,
    );
    上帧打点.时 = 现在;
    let n = 帧表.全部.len();
    if n == 1 {
        里程碑(
            进程起点.时,
            &format!("帧1 记录点（T0 → 帧1 帧表系统；该段即「帧1」读数 {墙钟ms:.2} ms）"),
        );
    }
    if n <= 诊断帧数 {
        let r = 帧表.全部[n - 1];
        println!(
            "[帧诊断] 帧{n}｜墙钟 {:.2} ms ＝ 上帧尾段 {:.2} ＋ 本帧前段 {:.2} ＋ 块流 {:.2}｜尾段切分：Update 尾 {:.2} ＋ Last 内 {:.2} ＋ render+present {:.2}（有效={}）｜入队 {} 完成 {} 上传 {} 卸载 {}｜Mesh3d 实体 {}",
            r.帧时间ms,
            r.上帧尾段ms,
            r.本帧前段ms,
            r.块流ms,
            r.上帧Update尾部ms,
            r.上帧Last内ms,
            r.上帧渲染段ms,
            r.尾分解有效,
            r.入队,
            r.完成,
            r.上传,
            r.卸载,
            r.实体数
        );
    }
}

/// `t14` `Last` 起点打点（`Last` 调度**第一个**系统）——把「上帧尾段」切成两段用。
fn Last起点标记(mut 打点: ResMut<Last打点>) {
    打点.起 = Instant::now();
}

/// `t14` `Last` 末点打点（`Last` 调度**最后一个**系统；与起点 `.chain()` 保证顺序）。
/// ★ 口径披露：若本 App 的 `Last` 调度内还有其它系统，它们会被计入「`Last` 内」段。
fn Last终点标记(mut 打点: ResMut<Last打点>) {
    打点.末 = Instant::now();
    打点.有 = true;
}

/// `t13` 帧起点标记：`Update` 的**第一个**系统 ⇒ 打点供 `帧表系统` 做三段分解
/// （⇒「本帧前段」把 `首帧校正` 等其它 `Update` 系统与块流系统分开）。
fn 帧起点标记(
    mut 起点: ResMut<帧起点>,
    进程起点: Res<进程起点>,
    mut 首次: Local<bool>,
) {
    let 现在 = Instant::now();
    if !*首次 {
        *首次 = true;
        里程碑(
            进程起点.时,
            "帧1 Update 起点（⇒ 窗口创建 ∕ 交换链配置 ∕ Startup 均在此里程碑之前）",
        );
    }
    起点.时 = 现在;
}

/// `t13` 预热（`SEMON_WARMUP=on`）：`Startup` 期用**与块流完全相同的构造路径**建 1 枚**亚像素三角**
/// （`TriangleList` ＋ `ATTRIBUTE_POSITION` ＋ 索引 ＋ `with_computed_smooth_normals` ⇒ 顶点布局与
/// 块流 `Mesh` 一致）并挂一枚**设置逐字相同**的 `StandardMaterial`（= 与 `地形材质` 同特化 ⇒
/// 命中**同一条 PBR 管线特化**；不依赖 `准备材质` 的 `Commands` 落盘时序）置于相机前 `1e-4` 缩放
/// ⇒ 让「首次 PBR 管线（主通道 ＋ 阴影通道）」的首次使用发生在**帧1 的渲染**里，
/// 而不是等到第一块真地形上屏的那一帧（帧3）。
/// ★ `off`（缺省）⇒ 本系统**不产生任何实体**（严格对照组）。
fn 预热管线(
    mut commands: Commands,
    预热: Res<预热开关>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if !预热.0 {
        println!("[预热] SEMON_WARMUP=off ⇒ 不挂预热实体（对照组）");
        return;
    }
    let 材质 = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.52, 0.26),
        perceptual_roughness: 0.95,
        ..default()
    });
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
    );
    mesh.insert_indices(Indices::U32(vec![0, 1, 2]));
    let 网格 = meshes.add(mesh.with_computed_smooth_normals());
    commands.spawn((
        Mesh3d(网格),
        MeshMaterial3d(材质),
        Transform::from_xyz(-26.0, 20.0, -26.0).with_scale(Vec3::splat(1e-4)),
    ));
    println!("[预热] SEMON_WARMUP=on ⇒ Startup 期已挂 1 枚亚像素三角（顶点布局 ＋ 材质特化与块流一致）");
}

/// 阶段调度 + 截图触发（A5）：加载稳定 → 截图 A → 飞行 `8s` → 截图 B → 收尾。
fn 阶段调度(mut 流程: ResMut<流程>, mut 状态: ResMut<块流状态>, mut commands: Commands) {
    流程.帧 += 1;
    match 流程.阶段 {
        阶段::加载 => {
            let 稳定 = 状态.提取中.is_empty() && 状态.已提取.is_empty() && !状态.已加载.is_empty();
            let 超时 = 状态.起.elapsed().as_secs() > 加载兜底秒;
            if (稳定 && 流程.帧 > 60) || 超时 {
                if !流程.已存A {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(截图A路径));
                    流程.已存A = true;
                    println!(
                        "[阶段] 加载稳定（块 {}）⇒ 截图 A → {截图A路径} ⇒ 进入自动飞行",
                        状态.已加载.len()
                    );
                }
                流程.阶段 = 阶段::飞行;
                流程.阶段起帧 = 流程.帧;
            }
        }
        阶段::飞行 => {
            if 流程.帧 - 流程.阶段起帧 >= (飞行秒 * 60.0) as u32 {
                if !流程.已存B {
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(截图B路径));
                    流程.已存B = true;
                    println!("[阶段] 飞行结束 ⇒ 截图 B → {截图B路径}");
                }
                流程.阶段 = 阶段::收尾;
                流程.阶段起帧 = 流程.帧;
            }
        }
        阶段::收尾 => {}
    }
}

/// 自动飞行（A5）：飞行阶段沿 `+x` 匀速平移相机（手动 `WASD` 叠加可用）。
fn 自动飞行(流程: Res<流程>, time: Res<Time>, mut 相机: Query<&mut Transform, With<Camera3d>>) {
    if 流程.阶段 != 阶段::飞行 {
        return;
    }
    if let Ok(mut tf) = 相机.single_mut() {
        tf.translation.x += 飞行速度 * time.delta_secs();
    }
}

/// 性能报告（`t8` A2 ∕ A3 ∕ A5）：全程 ∕ 最近 1000 帧 ∕ 分阶段 ∕ **提取帧 vs 非提取帧对照** ∕
/// Top-10 最差帧归因（每帧的块流操作计数 ⇒ 定位卡顿操作）。
fn 生成报告(帧表: &帧表, 预热: bool, 阴影: &阴影配置) -> String {
    let mut r = String::new();
    let _ = writeln!(r, "=== Sprint 2 基准报告（t9 → t10 → t11 墙钟化 → t13 尖峰归因 → **t14 帧3 子因鉴定：Last 切分 ＋ 阴影三档**）===");
    let _ = writeln!(
        r,
        "[统计口径] ★ 冻结未改（`t14` §口径冻结）：帧时间 = `Instant` 相邻帧差；`1% low` ∕ `0.1% low` = 最差 1% ∕ 0.1% 帧均值；判定面 = `帧表.全部`（**含帧1**）。"
    );
    let _ = writeln!(
        r,
        "[阴影配置] 档位 {}｜shadows_enabled={}｜num_cascades={}｜shadow_map={}（生效实读见 stdout 的 `[阴影自检]` 行）",
        阴影.档位, 阴影.开阴影, 阴影.级联数, 阴影.阴影图尺寸
    );
    let _ = writeln!(
        r,
        "[阴影配置] 环境变量逐字：{}",
        阴影
            .环境变量取值
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("｜")
    );
    let _ = writeln!(
        r,
        "[开关] SEMON_WARMUP = {}（本次运行；逐字取值见 stdout 的「t13 开关」行）⇒ 预热{}",
        if 预热 { "on" } else { "off" },
        if 预热 { "开" } else { "关（对照组）" }
    );
    if 帧表.全部.is_empty() {
        let _ = writeln!(r, "（无帧记录）");
        return r;
    }
    let 全 = 统计帧(&帧表.全部);
    let _ = writeln!(r, "[全程] {}", 统计行("全程", 全));
    // ★ `t14`：口径冻结**不变**；另**同时报出**「排除帧1 的序列」供用户裁定（信息项，同一 `0.1% low` 算法）。
    if 帧表.全部.len() > 1 {
        let 无帧1: Vec<帧记录> = 帧表.全部[1..].to_vec();
        let _ = writeln!(
            r,
            "[全程·排除帧1（**信息项**：供口径裁定，非判据；同一 `1% low` ∕ `0.1% low` 算法，判定面 = 帧2..n）] {}",
            统计行("排除帧1", 统计帧(&无帧1))
        );
    }
    // ★ `t14` 逐帧切分（口径：墙钟帧时间 = 上帧尾段 ＋ 本帧前段 ＋ 块流；**上帧尾段**再切为
    //   `Update 尾部` ∕ `Last 内` ∕ `render+present` 三段；`Update 尾 ＋ Last 内 ＋ render+present == 上帧尾段`）。
    let _ = writeln!(
        r,
        "[启动尖峰分解] 前 {} 帧（口径：墙钟 ＝ 上帧尾段 ＋ 本帧前段 ＋ 块流；上帧尾段 ＝ Update 尾 ＋ Last 内 ＋ render+present）",
        诊断帧数.min(帧表.全部.len())
    );
    let _ = writeln!(
        r,
        "  帧号｜墙钟 ms｜上帧尾段｜本帧前段｜块流｜Update 尾｜Last 内｜render+present｜尾段有效｜入队｜完成｜上传｜卸载｜Mesh3d 实体"
    );
    for (i, f) in 帧表.全部.iter().take(诊断帧数).enumerate() {
        let _ = writeln!(
            r,
            "  帧{}｜{:.2}｜{:.2}｜{:.2}｜{:.2}｜{:.2}｜{:.2}｜{:.2}｜{}｜{}｜{}｜{}｜{}｜{}",
            i + 1,
            f.帧时间ms,
            f.上帧尾段ms,
            f.本帧前段ms,
            f.块流ms,
            f.上帧Update尾部ms,
            f.上帧Last内ms,
            f.上帧渲染段ms,
            f.尾分解有效,
            f.入队,
            f.完成,
            f.上传,
            f.卸载,
            f.实体数
        );
    }
    // ★ `t14` 帧3（首次真实呈现帧）两段主控判定 —— 本单的核心判据。
    if let Some(f) = 帧表.全部.get(2) {
        let 段 = [
            ("Update 尾部", f.上帧Update尾部ms),
            ("Last 内", f.上帧Last内ms),
            ("render+present", f.上帧渲染段ms),
        ];
        let (名, 值) = 段
            .iter()
            .copied()
            .fold(("", f64::NEG_INFINITY), |acc, x| if x.1 > acc.1 { x } else { acc });
        let _ = writeln!(
            r,
            "[帧3 两段切分] 墙钟 {:.2} ms｜主控段 = **{名}**（{值:.2} ms，占 {:.1}%）｜三段 = Update 尾 {:.2} ∕ Last 内 {:.2} ∕ render+present {:.2}｜上帧尾段合计 {:.2}｜本帧前段 {:.2}｜块流 {:.2}",
            f.帧时间ms,
            值 / f.帧时间ms * 100.0,
            f.上帧Update尾部ms,
            f.上帧Last内ms,
            f.上帧渲染段ms,
            f.上帧尾段ms,
            f.本帧前段ms,
            f.块流ms
        );
    }
    // ★ `t13` 归因摘要：逐个点名帧1 ∕ 帧3 ∕ 帧5 的主控段（三段取最大者）。
    for 目标 in [1usize, 3, 5] {
        if let Some(f) = 帧表.全部.get(目标 - 1) {
            let 段 = [
                ("上帧尾段(含渲染 ∕ present)", f.上帧尾段ms),
                ("本帧前段(Update 其它系统)", f.本帧前段ms),
                ("块流(三个块流系统)", f.块流ms),
            ];
            let (名, 值) = 段
                .iter()
                .copied()
                .fold(("", f64::NEG_INFINITY), |acc, x| if x.1 > acc.1 { x } else { acc });
            let _ = writeln!(
                r,
                "[启动归因摘要] 帧{目标}｜墙钟 {:.2} ms｜主控段 = {名}（{值:.2} ms，占 {:.1}%）｜三段 = 上帧尾段 {:.2} ∕ 本帧前段 {:.2} ∕ 块流 {:.2}",
                f.帧时间ms,
                值 / f.帧时间ms * 100.0,
                f.上帧尾段ms,
                f.本帧前段ms,
                f.块流ms
            );
        }
    }
    // ★ `t11` 截断自检（**可失败判据**）：扫描**虚拟帧时间**序列，统计**恰好等于** `截断常数ms`
    // 的帧（口径 = `Time<Virtual>::delta_secs_f64() × 1000`，逐位相等 `==`）；>0 ⇒ 响亮告警。
    let 虚拟恰等: Vec<usize> = 帧表
        .全部
        .iter()
        .enumerate()
        .filter(|(_, f)| f.虚拟帧时间ms == 截断常数ms)
        .map(|(i, _)| i)
        .collect();
    let 墙钟恰等: Vec<usize> = 帧表
        .全部
        .iter()
        .enumerate()
        .filter(|(_, f)| f.帧时间ms == 截断常数ms)
        .map(|(i, _)| i)
        .collect();
    let _ = writeln!(
        r,
        "[截断自检] 判定面规模 = {} 帧（全部帧；规模 0 ⇒ 本判据无效）｜扫描口径 = 逐位相等 `==`｜判别常数 = {:.3} ms（`Time<Virtual>` `DEFAULT_MAX_DELTA`）",
        全.n, 截断常数ms
    );
    let _ = writeln!(
        r,
        "[截断自检] 虚拟序列（`Time<Virtual>` delta）中恰好等于 {:.3} ms 的帧数 = {}",
        截断常数ms,
        虚拟恰等.len()
    );
    let _ = writeln!(
        r,
        "[截断自检] 判别力对照：墙钟序列（`Instant` 相邻帧差）中恰好等于 {:.3} ms 的帧数 = {}（若帧时间仍取自虚拟时间，本行计数 = 上一行计数）",
        截断常数ms,
        墙钟恰等.len()
    );
    if 虚拟恰等.is_empty() {
        let _ = writeln!(
            r,
            "[截断自检] 无 —— 本批帧的虚拟帧时间中**不存在**恰好等于 {:.3} ms 的帧 ⇒ 该批 `Time<Virtual>` 截断未触发（墙钟口径独立于此判据）",
            截断常数ms
        );
    } else {
        let 样例: Vec<usize> = 虚拟恰等.iter().take(10).map(|i| i + 1).collect();
        let _ = writeln!(
            r,
            "[截断自检] ⚠ 告警 —— 虚拟帧时间中恰好等于 {:.3} ms 上限的帧数 = {}（帧号前 10：{:?}）⇒ `Time<Virtual>` 的 `max_delta` 截断**确实生效过**；该批帧在虚拟口径下 >{:.3} ms 段为**盲区**，只有墙钟口径可判",
            截断常数ms,
            虚拟恰等.len(),
            样例,
            截断常数ms
        );
    }
    // ★ `t11` §一.4：墙钟 vs 虚拟对照（**「截断确实生效过」的可失败证据**）。
    let 虚拟max = 帧表
        .全部
        .iter()
        .map(|f| f.虚拟帧时间ms)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut 差值序: Vec<usize> = (0..帧表.全部.len()).collect();
    差值序.sort_by(|a, b| {
        let da = 帧表.全部[*a].帧时间ms - 帧表.全部[*a].虚拟帧时间ms;
        let db = 帧表.全部[*b].帧时间ms - 帧表.全部[*b].虚拟帧时间ms;
        db.partial_cmp(&da).expect("差值无 NaN")
    });
    let _ = writeln!(r, "[墙钟 vs 虚拟对照]");
    let _ = writeln!(
        r,
        "  墙钟 max = {:.2} ms（`Instant` 相邻帧差）｜虚拟 max = {:.2} ms（`Time<Virtual>::delta_secs_f64() × 1000`）｜两者 max 差 = {:+.2} ms",
        全.最大ms,
        虚拟max,
        全.最大ms - 虚拟max
    );
    let _ = writeln!(r, "  差值 top-3（墙钟 − 虚拟，降序）—— 帧号 ∕ 墙钟 ms ∕ 虚拟 ms ∕ 差值 ms");
    for (排名, i) in 差值序.iter().take(3).enumerate() {
        let f = &帧表.全部[*i];
        let _ = writeln!(
            r,
            "    #{} 帧{}｜{:.2}｜{:.2}｜{:+.2}",
            排名 + 1,
            i + 1,
            f.帧时间ms,
            f.虚拟帧时间ms,
            f.帧时间ms - f.虚拟帧时间ms
        );
    }
    // ★ 稳态口径（补充信息项）：跳过前 `稳态起始帧` 帧（启动 ∕ GPU 初始化抖动）。
    if 帧表.全部.len() > 稳态起始帧 {
        let 稳: Vec<帧记录> = 帧表.全部[稳态起始帧..].to_vec();
        let _ = writeln!(r, "[稳态（跳过前 {} 帧）] {}", 稳态起始帧, 统计行("稳态", 统计帧(&稳)));
    }
    let 起点 = 帧表.全部.len().saturating_sub(帧缓冲容量);
    let 窗口: Vec<帧记录> = 帧表.全部[起点..].to_vec();
    let _ = writeln!(
        r,
        "[最近 {} 帧（环形缓冲）] {}",
        窗口.len(),
        统计行("窗口", 统计帧(&窗口))
    );
    for (标, 名) in [(0u8, "加载"), (1u8, "飞行"), (2u8, "收尾")] {
        let 段: Vec<帧记录> = 帧表.全部.iter().copied().filter(|f| f.阶段标记 == 标).collect();
        if !段.is_empty() {
            let _ = writeln!(r, "[阶段·{名}] {}", 统计行(名, 统计帧(&段)));
        }
    }
    // A3 关联：提取帧 = 本帧有任何块流操作（入队 ∨ 完成 ∕ 上传 ∨ 卸载）；否则 = 非提取帧。
    let 提取帧: Vec<帧记录> = 帧表
        .全部
        .iter()
        .copied()
        .filter(|f| f.入队 > 0 || f.完成 > 0 || f.上传 > 0 || f.卸载 > 0)
        .collect();
    let 非提取帧: Vec<帧记录> = 帧表
        .全部
        .iter()
        .copied()
        .filter(|f| f.入队 == 0 && f.完成 == 0 && f.上传 == 0 && f.卸载 == 0)
        .collect();
    if !提取帧.is_empty() {
        let _ = writeln!(r, "[提取帧] {}", 统计行("提取帧", 统计帧(&提取帧)));
    }
    if !非提取帧.is_empty() {
        let _ = writeln!(r, "[非提取帧] {}", 统计行("非提取帧", 统计帧(&非提取帧)));
    }
    if !提取帧.is_empty() && !非提取帧.is_empty() {
        let 本次 = 统计帧(&提取帧);
        let 本次非 = 统计帧(&非提取帧);
        let 倍数 = 本次.平均帧ms / 本次非.平均帧ms;
        let _ = writeln!(
            r,
            "[对照] 提取帧均值 ∕ 非提取帧均值 = {:.2}×（>1 ⇒ 块流操作与帧时间正相关）",
            倍数
        );
        // ★ `t10` A4 基线对照（基线 = `t9` 同路径实测，见 `.dsh/work/p4fix/性能报告-优化后.txt`）。
        let _ = writeln!(r, "[基线对照（t9 → t10 优化后）]");
        let _ = writeln!(
            r,
            "  ⚠ 口径断裂声明：基线 = `t9` **截断仪表**（`Time<Virtual>`，>250 ms 段为盲区）读数；本节现役读数 = `t11` **墙钟仪表**读数 ⇒ **两者不同源、不得同比**（下列百分比仅作登记，**不构成判据**）。"
        );
        let _ = writeln!(
            r,
            "  平均帧：{:.2} → {:.2} ms（{:.1}%）",
            基线_平均帧ms,
            全.平均帧ms,
            (1.0 - 全.平均帧ms / 基线_平均帧ms) * 100.0
        );
        let _ = writeln!(
            r,
            "  1% low：{:.2} → {:.2} ms（{:.1}%）",
            基线_low1ms,
            全.low1ms,
            (1.0 - 全.low1ms / 基线_low1ms) * 100.0
        );
        let _ = writeln!(
            r,
            "  0.1% low：{:.2} → {:.2} ms（{:.1}%）",
            基线_low01ms,
            全.low01ms,
            (1.0 - 全.low01ms / 基线_low01ms) * 100.0
        );
        let _ = writeln!(
            r,
            "  p99：{:.2} → {:.2} ms（{:.1}%）",
            基线_p99ms,
            全.p99ms,
            (1.0 - 全.p99ms / 基线_p99ms) * 100.0
        );
        let _ = writeln!(
            r,
            "  提取帧均值：{:.2} → {:.2} ms（{:.1}%）",
            基线_提取帧ms,
            本次.平均帧ms,
            (1.0 - 本次.平均帧ms / 基线_提取帧ms) * 100.0
        );
        let _ = writeln!(
            r,
            "  非提取帧均值：{:.2} → {:.2} ms（{:.1}%）",
            基线_非提取帧ms,
            本次非.平均帧ms,
            (1.0 - 本次非.平均帧ms / 基线_非提取帧ms) * 100.0
        );
    }
    // Top-10 最差帧（归因：看最差帧在做什么块流操作）。
    let _ = writeln!(r, "[Top-10 最差帧] 帧号 ∕ 帧时间ms ∕ 入队 ∕ 完成 ∕ 上传 ∕ 卸载 ∕ 阶段");
    let mut 序: Vec<usize> = (0..帧表.全部.len()).collect();
    序.sort_by(|a, b| {
        帧表.全部[*b]
            .帧时间ms
            .partial_cmp(&帧表.全部[*a].帧时间ms)
            .expect("帧时间无 NaN")
    });
    for (排名, i) in 序.iter().take(10).enumerate() {
        let f = &帧表.全部[*i];
        let 名 = match f.阶段标记 {
            0 => "加载",
            1 => "飞行",
            _ => "收尾",
        };
        let _ = writeln!(
            r,
            "  #{} 帧{} {:.2} ms｜入队 {}｜完成 {}｜上传 {}｜卸载 {}｜{}",
            排名 + 1,
            i + 1,
            f.帧时间ms,
            f.入队,
            f.完成,
            f.上传,
            f.卸载,
            名
        );
    }
    r
}

/// 退出调度：先落性能报告（stdout ∕ `.dsh/work/t13/性能报告-预热{on|off}.txt`）再写 `AppExit::Success`。
fn 退出调度(
    mut 状态: ResMut<块流状态>,
    mut 流程: ResMut<流程>,
    帧表: Res<帧表>,
    预热: Res<预热开关>,
    阴影: Res<本次阴影配置>,
    路径: Res<报告落盘>,
    mut exit: MessageWriter<AppExit>,
) {
    if 流程.阶段 == 阶段::收尾 && 流程.帧 - 流程.阶段起帧 >= 20 {
        let 报告 = 生成报告(&帧表, 预热.0, &阴影.0);
        println!("{报告}");
        if let Err(e) = std::fs::create_dir_all(报告目录).and_then(|_| std::fs::write(&路径.0, &报告))
        {
            println!("[性能报告] 落盘失败：{e}");
        } else {
            println!("[性能报告] 已落盘 → {}", 路径.0);
        }
        println!(
            "[退出] 累计新增 {} ∕ 累计卸载 {} ∕ 在载 {}",
            状态.累计新增,
            状态.累计卸载,
            状态.已加载.len()
        );
        exit.write(AppExit::Success);
        流程.阶段 = 阶段::加载; // 防重复写（幂等，但日志干净）
    }
}

/// 进度日志（每 120 帧）：玩家块 ∕ 已加载 ∕ 提取中 ∕ 累计新增 ∕ 累计卸载（A5 机器证据）。
fn 进度日志(
    相机: Query<&Transform, With<Camera3d>>,
    状态: Res<块流状态>,
    帧表: Res<帧表>,
    mut 流程: ResMut<流程>,
) {
    if 流程.帧 % 120 != 0 || 流程.帧 == 0 {
        return;
    }
    let Ok(tf) = 相机.single() else { return };
    let player = 所在块坐标([tf.translation.x, tf.translation.y, tf.translation.z], 块尺寸);
    // 实时 FPS（`t8` A4）= 最近 120 帧（环形缓冲尾部）帧时间均值的倒数；无 Text overlay ⇒ 走 stdout。
    let 尾: Vec<f64> = 帧表.环形.iter().rev().take(120).copied().collect();
    let fps = if 尾.is_empty() {
        0.0
    } else {
        1000.0 / (尾.iter().sum::<f64>() / 尾.len() as f64)
    };
    let 帧时间 = 帧表.环形.back().copied().unwrap_or(0.0);
    println!(
        "[块流] 帧 {}｜FPS {:.1}（帧 {:.2} ms）｜玩家块 {:?}｜已加载 {}（提取中 {}）｜累计新增 {} ∕ 累计卸载 {}",
        流程.帧,
        fps,
        帧时间,
        player.0,
        状态.已加载.len(),
        状态.提取中.len(),
        状态.累计新增,
        状态.累计卸载
    );
}

/// 飞行相机（`t4` 沿用）：`WASD` 移动 ∕ 左键拖动控制朝向（叠加在自动飞行之上）。
fn 飞行相机(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut 相机: Query<&mut Transform, With<Camera3d>>,
) {
    let Ok(mut tf) = 相机.single_mut() else {
        return;
    };
    if mouse_buttons.pressed(MouseButton::Left) {
        let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
        let 灵敏度 = 0.0022;
        let pitch = (pitch - mouse.delta.y * 灵敏度).clamp(-1.55, 1.55);
        let yaw = yaw - mouse.delta.x * 灵敏度;
        tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    }
    let 前 = *tf.forward();
    let 右 = *tf.right();
    let mut delta = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        delta += 前;
    }
    if keys.pressed(KeyCode::KeyS) {
        delta -= 前;
    }
    if keys.pressed(KeyCode::KeyD) {
        delta += 右;
    }
    if keys.pressed(KeyCode::KeyA) {
        delta -= 右;
    }
    if keys.pressed(KeyCode::Space) || keys.pressed(KeyCode::KeyE) {
        delta += Vec3::Y;
    }
    if keys.pressed(KeyCode::KeyQ) || keys.pressed(KeyCode::ControlLeft) {
        delta -= Vec3::Y;
    }
    let 速度 = if keys.pressed(KeyCode::ShiftLeft) { 24.0 } else { 8.0 };
    tf.translation += delta * (速度 * time.delta_secs());
}
