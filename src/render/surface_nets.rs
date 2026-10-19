//! Surface Nets 核心算法（② Bevy 移植主体 ①；波次 13 续做新队 `t18`；★ **纯 Rust ∕ 独立可测试**）。
//!
//! ★ **边界（机器可检）**：本件**不含** Bevy `ECS` ∕ `Mesh` ∕ `App`（无任何 `bevy` 依赖 ⇒ 只用 `std`）
//!   ⇒ 可独立编译 ∕ 测试（`rustc --test` ∕ `cargo test --lib render::surface_nets`）。
//! ★ **算法（派单 §一 逐字实现）**：
//!   ① 逐 `cell`（`[nx-1, ny-1, nz-1]` 个）检查 `8` 角密度：同时含正 ∕ 负 ⇒ 有零交叉；
//!   ② 每个有零交叉的 `cell` 放**一个顶点** = 该 `cell` 所有**零交边**中点的平均值；
//!   ③ 逐网格边（x ∕ y ∕ z 三方向；相邻 `4` 个 `cell` 共享）：该边密度跨越零 ⇒ 连四边形
//!      （连接 `4` 个 `cell` 各自的顶点；★ 任一 `cell` 越界 ⇒ 该边不产面 —— 见 §边界）；
//!   ④ 四边形 → 三角形（每四边形 = `2` 三角形）。
//! ★ **输出** = 顶点坐标数组 ＋ 三角形索引数组（**天然流形**：每条网格边至多一四边形 ⇒
//!   每条网格边恰 `2` 面；非流形边 = `0`）。
//! ★ **符号约定**：`正` = `d > 0.0`；`非正`（含 `0`）= `d ≤ 0.0`；**跨越** = 两端点正负性不同。
//! ★ **防御（要求句）**：`density.len() < nx*ny*nz` ⇒ 返回**空结果**（**响亮语义**：空网格 ∕ 静默缺面
//!   两害取其轻 —— 调用侧必须自行校验后传入；本件不为省事而 `panic`）。
//!
//! ## 性能（§二）
//! `32³` 体素 ∕ 块 ⇒ 提取 ≤ `2ms`（★ **先正确后优化**：现实现为直译朴素版，未做 SIMD ∕ 并行）。
//!
//! ## 坐标约定
//! 体素中心 `(i, j, k)` 的世界坐标 = `origin + [i, j, k] * voxel_size`；`cell` 角 = 体素中心。

/// Surface Nets 输出：顶点坐标数组 ＋ 三角形索引数组（可直接转 Bevy `Mesh`）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceNetsResult {
    /// 顶点世界坐标（每个有零交叉的 `cell` 恰一个）。
    pub vertices: Vec<[f32; 3]>,
    /// 三角形索引（每 `3` 个一个三角形；每四边形 = `2` 三角形）。
    pub indices: Vec<u32>,
}

/// `cell` 的 `12` 条边（角编号 = `x + 2y + 4z` 位编码；相差一位的角对）。
const CELL_EDGES: [[usize; 2]; 12] = [
    [0, 1], [0, 2], [0, 4], [1, 3], [1, 5], [2, 3], [2, 6], [3, 7], [4, 5], [4, 6], [5, 7], [6, 7],
];

/// 体素线性索引（口径 = `i * ny * nz + j * nz + k`；**z 变化最快**）。
#[inline]
fn 索引(dims: [usize; 3], i: usize, j: usize, k: usize) -> usize {
    (i * dims[1] + j) * dims[2] + k
}

/// 角位编码 → 角的体素索引（相对 `cell` 原点）。
#[inline]
fn 角索引(编码: usize) -> [usize; 3] {
    [编码 & 1, (编码 >> 1) & 1, (编码 >> 2) & 1]
}

/// Surface Nets 提取：体素密度场 → 流形网格（顶点 ＋ 三角形索引）。
///
/// * `density`：体素中心密度值（长度 ≥ `nx*ny*nz`；**不足 ⇒ 返回空结果**，见模块文档防御条）。
/// * `dims`：网格维度 `[nx, ny, nz]`（`0` ∕ `1` 维度 ⇒ 无 `cell` ⇒ 空结果）。
/// * `origin`：体素 `(0,0,0)` 中心的世界坐标。
/// * `voxel_size`：体素边长（体素中心间距）。
pub fn extract(density: &[f32], dims: [usize; 3], origin: [f32; 3], voxel_size: f32) -> SurfaceNetsResult {
    extract_impl(density, dims, origin, voxel_size, false)
}

/// 按密度线性插值零交点，避免中点量化造成的地形台阶。
/// 与 `extract` 共用拓扑与绕向；原入口保留已有中点契约。
pub fn extract_interpolated(
    density: &[f32], dims: [usize; 3], origin: [f32; 3], voxel_size: f32,
) -> SurfaceNetsResult {
    extract_impl(density, dims, origin, voxel_size, true)
}

fn extract_impl(
    density: &[f32], dims: [usize; 3], origin: [f32; 3], voxel_size: f32, interpolate: bool,
) -> SurfaceNetsResult {
    let [nx, ny, nz] = dims;
    let need = nx * ny * nz;
    if nx < 2 || ny < 2 || nz < 2 || density.len() < need {
        return SurfaceNetsResult::default();
    }

    let cell_dims = [nx - 1, ny - 1, nz - 1];
    let ncell = cell_dims[0] * cell_dims[1] * cell_dims[2];
    // cell → 顶点索引（`u32::MAX` = 该 cell 无顶点）
    let mut cell_vertex = vec![u32::MAX; ncell];
    let mut result = SurfaceNetsResult::default();

    // ── 步骤 ① ∕ ②：逐 cell 检测零交叉 ⇒ 放顶点（零交边中点平均） ──
    let mut 角密度 = [0.0f32; 8];
    let mut 角世界 = [[0.0f32; 3]; 8];
    for cx in 0..cell_dims[0] {
        for cy in 0..cell_dims[1] {
            for cz in 0..cell_dims[2] {
                let mut 有正 = false;
                let mut 有负 = false;
                for 编 in 0..8usize {
                    let 角 = 角索引(编);
                    let (i, j, k) = (cx + 角[0], cy + 角[1], cz + 角[2]);
                    let d = density[索引(dims, i, j, k)];
                    角密度[编] = d;
                    角世界[编] = [
                        origin[0] + i as f32 * voxel_size,
                        origin[1] + j as f32 * voxel_size,
                        origin[2] + k as f32 * voxel_size,
                    ];
                    有正 |= d > 0.0;
                    有负 |= d <= 0.0;
                }
                if !(有正 && 有负) {
                    continue;
                }
                // 零交边中点平均
                let mut 和 = [0.0f32; 3];
                let mut 交边数 = 0usize;
                for e in CELL_EDGES {
                    let (a, b) = (e[0], e[1]);
                    if (角密度[a] > 0.0) != (角密度[b] > 0.0) {
                        let t = if interpolate {
                            (角密度[a] / (角密度[a] - 角密度[b])).clamp(0.0, 1.0)
                        } else {
                            0.5
                        };
                        for m in 0..3 {
                            和[m] += if interpolate {
                                角世界[a][m] + (角世界[b][m] - 角世界[a][m]) * t
                            } else {
                                (角世界[a][m] + 角世界[b][m]) * 0.5
                            };
                        }
                        交边数 += 1;
                    }
                }
                if 交边数 == 0 {
                    continue; // 理论不可达（有正有负必有交边）；防御
                }
                let ci = (cx * cell_dims[1] + cy) * cell_dims[2] + cz;
                cell_vertex[ci] = result.vertices.len() as u32;
                // ★ `t23` 修复（`F-SN-1`）：`和` 已是**世界坐标**零交边中点之和 ⇒ 顶点 = `和/交边数`
                //   （旧实现此处多加一次 `origin` ⇒ `origin ≠ 0` 时顶点整体偏移 `+origin`，实测见
                //   `.w13-chunk-preimage/读数件.md`；修正前该缺陷在 `origin = [0,0,0]` 测试下不可见）。
                result.vertices.push([
                    和[0] / 交边数 as f32,
                    和[1] / 交边数 as f32,
                    和[2] / 交边数 as f32,
                ]);
            }
        }
    }

    // ── 步骤 ③ ∕ ④：逐零交网格边连四边形 ⇒ 三角化 ──
    //   三方向（axis = 0:x ∕ 1:y ∕ 2:z）；面内两轴 = (u, v) = ((d+1)%3, (d+2)%3)。
    //   网格边从体素 `p` 到 `p + e_d`；共享 `4` 个 cell：`c[d] = p[d]`，`c[u] ∈ {p[u]-1, p[u]}`，`c[v] ∈ {p[v]-1, p[v]}`。
    //   ★ 翻转规则（定向一致，`t4` 订正）：`density[p] > 0` 与否决定四边形顶点序 ⇒
    //     **外法线**（正面在空气侧可见；旧实现反接成内法线 ⇒ 见下方步骤 ③④ 的 `t4` 注解）。
    for axis in 0..3usize {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let mut p = [0usize; 3];
        for pd in 0..dims[axis] - 1 {
            p[axis] = pd;
            for pu in 1..dims[u] - 1 {
                p[u] = pu;
                for pv in 1..dims[v] - 1 {
                    p[v] = pv;
                    let a = density[索引(dims, p[0], p[1], p[2])];
                    let mut q = p;
                    q[axis] += 1;
                    let b = density[索引(dims, q[0], q[1], q[2])];
                    if (a > 0.0) == (b > 0.0) {
                        continue; // 该边无零交叉
                    }
                    // 共享 4 cell（任一越界 ∕ 无顶点 ⇒ 跳过；★ 只发生在与边界相关的边上）
                    let mut 角点 = [0u32; 4];
                    let mut 可用 = true;
                    for 编 in 0..4usize {
                        let du = 编 & 1;
                        let dv = (编 >> 1) & 1;
                        let mut c = p;
                        c[u] = p[u] - 1 + du;
                        c[v] = p[v] - 1 + dv;
                        let vi = cell_vertex[(c[0] * cell_dims[1] + c[1]) * cell_dims[2] + c[2]];
                        if vi == u32::MAX {
                            可用 = false;
                            break;
                        }
                        角点[编] = vi;
                    }
                    if !可用 {
                        continue;
                    }
                    // 四边形 → 三角形。★ **`t4` 源头修复（F-SN-2 · 绕向反）**：旧实现两分支反接 ⇒
                    //   法线**指向固体内部**（内法线）—— 从空气侧看全为背面被剔除（实测 `t4`：单面
                    //   渲染地形隐形，只剩掠射发丝线；`double_sided` 对照显形 ⇒ 定罪）；
                    //   t2 视觉报告的「透空 ∕ 漂浮碎块 ∕ 视角似在地形内壁」全部由此而来（相机在
                    //   噪声固体内部时内壁恰为正面）。正确约定 = **外法线（由固体侧指向空气侧，
                    //   即正面在空气侧可见）**：`u × v = +axis` ⇒ `[a0,b0,c0,…]` 序法线 = `+axis` ⇒
                    //   仅当 `density[p] > 0`（固体在 `p` 侧 ⇒ 空气在 `+axis` 侧）时用之。
                    //   ★ 判别力 = `世界方向` 测试（下方 ⑥）：解析平面场上断言法线朝空气侧。
                    let (a0, b0, c0, d0) = (角点[0], 角点[1], 角点[3], 角点[2]);
                    if a > 0.0 {
                        result.indices.extend_from_slice(&[a0, b0, c0, a0, c0, d0]);
                    } else {
                        result.indices.extend_from_slice(&[a0, d0, c0, a0, c0, b0]);
                    }
                }
            }
        }
    }

    result
}

// ═════════════════════ 测试（派单 A3：≥ 3 个；★ 每边恰 2 面 ∕ 定向一致） ═════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn 插值_非格点斜面精确且保持旧拓扑() {
        let dims = [10usize; 3];
        let origin = [8.0f32, -8.0, 16.0];
        let step = 0.5;
        let plane = |p: [f32; 3]| -5.87 + 0.17 * (p[0] - 8.0)
            - 0.09 * (p[2] - 16.0) - p[1];
        let mut values = Vec::new();
        for x in 0..10 {
            for y in 0..10 {
                for z in 0..10 {
                    values.push(plane([origin[0] + x as f32 * step,
                        origin[1] + y as f32 * step, origin[2] + z as f32 * step]));
                }
            }
        }
        let smooth = extract_interpolated(&values, dims, origin, step);
        let midpoint = extract(&values, dims, origin, step);
        assert!(!smooth.indices.is_empty());
        assert_eq!(smooth.indices, midpoint.indices);
        let max_error = smooth.vertices.iter().map(|&p| plane(p).abs()).fold(0.0f32, f32::max);
        assert!(max_error < 0.00001, "插值顶点应落在解析斜面：{max_error}");
        assert!(midpoint.vertices.iter().any(|&p| plane(p).abs() > 0.01), "中点对照必须暴露量化误差");
    }

    /// ① `2×2×2` 单 `cell` 全负 ⇒ 空网格。
    #[test]
    fn 单cell全负_空网格() {
        let density = vec![-1.0f32; 8];
        let r = extract(&density, [2, 2, 2], [0.0; 3], 1.0);
        assert!(r.vertices.is_empty(), "顶点应空：{:?}", r.vertices);
        assert!(r.indices.is_empty(), "索引应空：{:?}", r.indices);
    }

    /// ② `2×2×2` 单 `cell` 有交叉 ⇒ ≥ 1 顶点 ∕ 索引数是 3 的倍数。
    /// ★ **拓扑事实（`t18` 实测修正派单预期，等级 = 可复现）**：派单原写「≥ 4 索引」—— 但四边形需要
    ///   **4 个 `cell` 环绕一条共享网格边**，`2×2×2` 网格只有 **1** 个 `cell` ⇒ **无边可连** ⇒
    ///   正确输出 = `1` 顶点 ∕ **`0` 面**（索引空）。「≥ 4 索引」的能力由 ③（`4×4×4` 闭曲面，`48` 索引）覆盖。
    #[test]
    fn 单cell有交叉_顶点非空_面拓扑为空() {
        let mut density = vec![-1.0f32; 8];
        density[0] = 1.0;
        let r = extract(&density, [2, 2, 2], [0.0; 3], 1.0);
        assert!(r.vertices.len() >= 1, "至少 1 顶点：{}", r.vertices.len());
        assert!(r.indices.is_empty(), "1-cell 网格无边可连 ⇒ 索引应空：{:?}", r.indices);
    }

    /// ③ `4×4×4` 闭曲面密度场（正区 = 体素 `[1,2]³`，边界全负 ⇒ 曲面全在网格内部）
    ///    ⇒ 连通流形网格：**每条无向边恰 `2` 面** ＋ **每条有向边恰 `1` 次**（定向一致）。
    #[test]
    fn 闭曲面_流形_每边恰2面() {
        let dims = [4usize; 3];
        let mut density = Vec::with_capacity(64);
        for i in 0..4 {
            for j in 0..4 {
                for k in 0..4 {
                    let d = 2.0f32
                        - (i as f32 - 1.5).abs()
                        - (j as f32 - 1.5).abs()
                        - (k as f32 - 1.5).abs();
                    density.push(d);
                }
            }
        }
        let r = extract(&density, dims, [0.0; 3], 1.0);
        assert!(!r.vertices.is_empty(), "闭曲面应有顶点");
        assert_eq!(r.indices.len() % 3, 0, "索引数必须是 3 的倍数");

        let mut 无向: HashMap<(u32, u32), u32> = HashMap::new();
        let mut 有向: HashMap<(u32, u32), u32> = HashMap::new();
        for tri in r.indices.chunks_exact(3) {
            let e = [[tri[0], tri[1]], [tri[1], tri[2]], [tri[2], tri[0]]];
            for [a, b] in e {
                let key = if a < b { (a, b) } else { (b, a) };
                *无向.entry(key).or_insert(0) += 1;
                *有向.entry((a, b)).or_insert(0) += 1;
            }
        }
        assert!(!无向.is_empty(), "网格应有边");
        for (边, 面) in &无向 {
            assert_eq!(*面, 2, "边 {:?} 的面数 = {}（≠ 2 ⇒ 非流形或开口）", 边, 面);
        }
        for (边, 次) in &有向 {
            assert_eq!(*次, 1, "有向边 {:?} 出现 {} 次（≠ 1 ⇒ 定向不一致）", 边, 次);
        }
    }

    /// ④ 防御：`density.len()` 不足 ⇒ 空结果（不 `panic`，模块文档防御条）。
    #[test]
    fn 密度长度不足_防御性空结果() {
        let density = vec![1.0f32; 3]; // 需要 27（3³）⇒ 不足
        let r = extract(&density, [3, 3, 3], [0.0; 3], 1.0);
        assert!(r.vertices.is_empty());
        assert!(r.indices.is_empty());
    }

    /// ⑥ 回归测试（`t23` ∕ `F-SN-1`）：`origin ≠ [0,0,0]` ⇒ 全部顶点落在
    ///    `[origin, origin + dims × voxel_size]` 盒内（旧实现顶点 = `2·origin + …` ⇒ 此测试**必红**）。
    #[test]
    fn 非零原点_顶点在盒内() {
        let dims = [4usize; 3];
        let origin = [8.0f32, 0.0, 0.0];
        let voxel_size = 1.0f32;
        let mut density = Vec::with_capacity(64);
        for i in 0..4 {
            for j in 0..4 {
                for k in 0..4 {
                    let d = 2.0f32
                        - (i as f32 - 1.5).abs()
                        - (j as f32 - 1.5).abs()
                        - (k as f32 - 1.5).abs();
                    density.push(d);
                }
            }
        }
        let r = extract(&density, dims, origin, voxel_size);
        assert!(!r.vertices.is_empty());
        let 上界 = [
            origin[0] + dims[0] as f32 * voxel_size,
            origin[1] + dims[1] as f32 * voxel_size,
            origin[2] + dims[2] as f32 * voxel_size,
        ];
        for (n, v) in r.vertices.iter().enumerate() {
            for m in 0..3 {
                assert!(
                    v[m] >= origin[m] && v[m] <= 上界[m],
                    "顶点 {n} 分量 {m} = {} 超出盒 [{}, {}]（origin 双加 ⇒ 必然超上界）",
                    v[m], origin[m], 上界[m]
                );
            }
        }
    }

    /// ⑤ 对照臂（`P-24`：判别力）＋ **定向翻转不变量**——翻转全部密度符号：
    ///    零交叉边集合**不变** ⇒ **顶点逐位相同**（Surface Nets 的算法性质）；
    ///    而四边形**绕向翻转** ⇒ 每条**有向边反向**（索引不同 ⇒ 判别力成立 ∕ 定向一致性证明）。
    #[test]
    fn 对照臂_翻转符号_顶点同_绕向反() {
        let dims = [4usize; 3];
        let mut 密度 = Vec::new();
        for i in 0..4 {
            for j in 0..4 {
                for k in 0..4 {
                    let d = 2.0f32
                        - (i as f32 - 1.5).abs()
                        - (j as f32 - 1.5).abs()
                        - (k as f32 - 1.5).abs();
                    密度.push(d);
                }
            }
        }
        let 正场 = extract(&密度, dims, [0.0; 3], 1.0);
        let 负场密度: Vec<f32> = 密度.iter().map(|d| -d).collect();
        let 负场 = extract(&负场密度, dims, [0.0; 3], 1.0);
        assert_eq!(正场.vertices, 负场.vertices, "翻转符号 ⇒ 零交叉集不变 ⇒ 顶点逐位相同（算法性质）");
        assert_eq!(正场.indices.len(), 负场.indices.len(), "面数不变");
        assert_ne!(正场.indices, 负场.indices, "绕向翻转 ⇒ 索引必不同（判别力）");
        // 每条有向边逐条反向
        let mut 负向: HashMap<(u32, u32), u32> = HashMap::new();
        for tri in 负场.indices.chunks_exact(3) {
            let e = [[tri[0], tri[1]], [tri[1], tri[2]], [tri[2], tri[0]]];
            for [a, b] in e {
                *负向.entry((a, b)).or_insert(0) += 1;
            }
        }
        for tri in 正场.indices.chunks_exact(3) {
            let e = [[tri[0], tri[1]], [tri[1], tri[2]], [tri[2], tri[0]]];
            for [a, b] in e {
                assert!(负向.contains_key(&(b, a)), "正场有向边 ({a},{b}) 的反向应在负场");
            }
        }
    }

    /// ⑦ **世界方向测试**（`t4` · F-SN-2 的判别力钉）：解析平面场 `sample = 1 − y`
    ///    （`y < 1` 固体 ∕ `y > 1` 空气 ⇒ 表面 ≈ 水平面）⇒ 提取后逐三角形算**世界法线**
    ///    （叉积）⇒ 断言**法线 y 分量 > 0**（指向空气侧 ⇒ 从上方看为正面）。
    ///    ★ 旧实现（内法线）在本测试下**必红**（实测 `t4` 定罪路径）；对照臂 ⑧ 保证判据可失败。
    #[test]
    fn 世界方向_法线朝空气侧() {
        let dims = [8usize; 3];
        let mut density = Vec::with_capacity(512);
        for i in 0..8 {
            for j in 0..8 {
                for k in 0..8 {
                    density.push(1.0 - j as f32); // 平面 y=1：j<1 固体 ∕ j≥1 空气
                }
            }
        }
        let r = extract(&density, dims, [0.0; 3], 1.0);
        assert!(!r.vertices.is_empty() && !r.indices.is_empty(), "平面场应有非空网格");
        let mut 三角形数 = 0usize;
        for tri in r.indices.chunks_exact(3) {
            let (p0, p1, p2) = (
                r.vertices[tri[0] as usize],
                r.vertices[tri[1] as usize],
                r.vertices[tri[2] as usize],
            );
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            // 叉积（右手）：法线 = e1 × e2
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            assert!(n[1] > 0.0, "三角形 {tri:?} 法线 y = {} 必须 > 0（朝空气侧）", n[1]);
            三角形数 += 1;
        }
        assert!(三角形数 > 0, "判定面非 0（`§11.17`）");
    }

    /// ⑧ 对照臂（判别力）：同一世界方向判据作用于**符号翻转场**（`sample = y − 1`：
    ///    固体在上）⇒ 法线 y 分量必须**全部 < 0** ⇒ 判据 ⑦ 会随输入翻转而翻转（非恒真）。
    #[test]
    fn 世界方向_对照臂翻转场反向() {
        let dims = [8usize; 3];
        let mut density = Vec::with_capacity(512);
        for i in 0..8 {
            for j in 0..8 {
                for k in 0..8 {
                    density.push(j as f32 - 1.0); // 平面 y=1：j>1 固体（在上）∕ j<1 空气
                }
            }
        }
        let r = extract(&density, dims, [0.0; 3], 1.0);
        assert!(!r.vertices.is_empty() && !r.indices.is_empty(), "翻转平面场应有非空网格");
        let mut 三角形数 = 0usize;
        for tri in r.indices.chunks_exact(3) {
            let (p0, p1, p2) = (
                r.vertices[tri[0] as usize],
                r.vertices[tri[1] as usize],
                r.vertices[tri[2] as usize],
            );
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let ny = e1[2] * e2[0] - e1[0] * e2[2];
            assert!(ny < 0.0, "翻转场三角形 {tri:?} 法线 y = {} 必须 < 0（朝下方空气侧）", ny);
            三角形数 += 1;
        }
        assert!(三角形数 > 0, "判定面非 0（`§11.17`）");
    }
}
