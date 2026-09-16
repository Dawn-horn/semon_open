//! 分块系统（② Bevy 移植主体 ③；波次 13 续做新队 `t22`；★ **纯 Rust ∕ 零 bevy 依赖**）。
//!
//! ★ **分块 ∕ 共享面设计（派单 §一 逐字）**：`CHUNK_DIMS = [32,32,32]` = 每块**步长**（每轴 `32` 个 cell）；
//!   **采样维度 = `CHUNK_DIMS + 2`**（每块沿 `+x`∕`+y`∕`+z` 各多采样 `1` 行）⇒ **相邻块共享面密度逐位相同**
//!   （`chunk (0,0,0)` 的 `+x` 面体素 ＝ `chunk (1,0,0)` 的 `-x` 面体素 ＝ 同一世界位置 ⇒ 同一密度值）
//!   ⇒ `Surface Nets` 提取的面**一致 ⇒ 无缝**。
//! ★ **四边形所有权规则（无缝 ∕ 无重复的依据）**：某零交网格边的共享 `4 cell` **全部在本块采样范围内**
//!   才发面 ⇒ 每条内部零交边**恰被一个块**发出（缝上边归 `-x` 侧块）⇒ 无裂缝 ∕ 无重复面；
//!   共享列 `cell`（如世界 `cell 32`）被相邻两块各算一次 ⇒ 顶点**逐位相同**（同一世界角点 ∕ 同一
//!   运算顺序）⇒ 集成期按位置去重即可。
//! ★ **纯 Rust**：不含 Bevy `ECS` ∕ 多线程（多线程在核心 ④ Bevy 集成时加）。

use crate::render::density::{sample_to_array, DensityField};
use crate::render::surface_nets::{self, SurfaceNetsResult};

/// 每块步长（每轴 `32` 个 cell；★ 采样维度 = 此值 `+ 2`，见模块文档）。
pub const CHUNK_DIMS: [usize; 3] = [32, 32, 32];

/// 采样维度 = `CHUNK_DIMS + 2`（共享边界圈；测试 ③ 的共享面逐位断言基于此）。
pub const SAMPLE_DIMS: [usize; 3] = [
    CHUNK_DIMS[0] + 2,
    CHUNK_DIMS[1] + 2,
    CHUNK_DIMS[2] + 2,
];

/// 块坐标（块步进索引；可为负）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkCoord(pub [i32; 3]);

/// 一个块的提取结果。
#[derive(Debug, Clone)]
pub struct ChunkMesh {
    pub coord: ChunkCoord,
    pub result: SurfaceNetsResult,
}

/// 细节层级：`Near` = 全分辨率（步长 `1`）∕ `Mid` = 每隔 `1` 采样（步长 `2`）∕ `Far` = 每隔 `3`（步长 `4`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lod {
    Near,
    Mid,
    Far,
}

impl Lod {
    /// 采样步长（每 `step` 个体素取一点）。
    pub fn step(self) -> usize {
        match self {
            Lod::Near => 1,
            Lod::Mid => 2,
            Lod::Far => 4,
        }
    }

    /// 该 `LOD` 的采样维度（= `CHUNK_DIMS / step + 2`；`+2` = 共享边界圈）。
    pub fn sample_dims(self) -> [usize; 3] {
        [
            CHUNK_DIMS[0] / self.step() + 2,
            CHUNK_DIMS[1] / self.step() + 2,
            CHUNK_DIMS[2] / self.step() + 2,
        ]
    }
}

/// 块原点（块局部体素 `(0,0,0)` 的世界坐标）＝ `coord × chunk_size`。
pub fn chunk_origin(coord: ChunkCoord, chunk_size: f32) -> [f32; 3] {
    [
        coord.0[0] as f32 * chunk_size,
        coord.0[1] as f32 * chunk_size,
        coord.0[2] as f32 * chunk_size,
    ]
}

/// 按 `LOD` 提取一块（组合 `density::sample_to_array` ＋ `surface_nets::extract`）。
///
/// * 采样维度 = `lod.sample_dims()`；采样间距 = `chunk_size / 32 × step`
///   （⇒ 采样点落在与 `Near` **相同的全局体素格点**上 ⇒ 跨块 ∕ 跨 `LOD` 密度一致）。
pub fn extract_chunk_lod(
    field: &dyn DensityField,
    coord: ChunkCoord,
    lod: Lod,
    chunk_size: f32,
) -> ChunkMesh {
    let origin = chunk_origin(coord, chunk_size);
    let dims = lod.sample_dims();
    let voxel_size = chunk_size / CHUNK_DIMS[0] as f32 * lod.step() as f32;
    let arr = sample_to_array(field, origin, dims, voxel_size);
    ChunkMesh {
        coord,
        result: surface_nets::extract(&arr, dims, origin, voxel_size),
    }
}

/// 提取一块（`Near` 全分辨率；= `extract_chunk_lod(.., Lod::Near, ..)`）。
pub fn extract_chunk(field: &dyn DensityField, coord: ChunkCoord, chunk_size: f32) -> ChunkMesh {
    extract_chunk_lod(field, coord, Lod::Near, chunk_size)
}

// ═════════════════════ 无限块流（`t7` · Sprint 2；★ 纯坐标逻辑 ∕ 零 bevy 依赖） ═════════════════════

/// 玩家世界坐标 → 所在块坐标：`floor(pos / chunk_size)`（★ 负坐标语义 = `floor` ⇒
/// `[-8, 0)` ∈ 块 `-1`，与块原点口径 `coord × chunk_size`（`chunk_origin`）一致；
/// `trunc` 会把 `-0.1` 归块 `0` ⇒ 错块 ⇒ 对照测试 ⑤ 的判别点）。
pub fn 所在块坐标(pos: [f32; 3], chunk_size: f32) -> ChunkCoord {
    ChunkCoord([
        (pos[0] / chunk_size).floor() as i32,
        (pos[1] / chunk_size).floor() as i32,
        (pos[2] / chunk_size).floor() as i32,
    ])
}

/// 两块坐标的**契曼距离**（各轴差绝对值的最大值；与立方环加载 `−R..=R` 同口径）。
pub fn 块距离(a: ChunkCoord, b: ChunkCoord) -> i32 {
    let d = [a.0[0] - b.0[0], a.0[1] - b.0[1], a.0[2] - b.0[2]];
    d[0].abs().max(d[1].abs()).max(d[2].abs())
}

/// 应卸载判定：`块距离 > 半径 + 1` ⇒ 卸载（**迟滞 1 块** ⇒ 玩家在块边界抖动时
/// 不反复加载 ∕ 卸载；`R+1` 距离保留 ∕ `R+2` 距离卸载 ⇒ 对照测试 ⑥ 的判别点）。
pub fn 应卸载(coord: ChunkCoord, player: ChunkCoord, 半径: i32) -> bool {
    块距离(coord, player) > 半径 + 1
}

// ═════════════════════ 测试（派单 A3：≥ 3 个） ═════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// 球形 `SDF` 场（测试辅助）：`sample = 半径 − |pos − 中心|`（正 = 球内）。
    struct 球场 {
        中心: [f32; 3],
        半径: f32,
    }
    impl DensityField for 球场 {
        fn sample(&self, pos: [f32; 3]) -> f32 {
            let d = [
                pos[0] - self.中心[0],
                pos[1] - self.中心[1],
                pos[2] - self.中心[2],
            ];
            self.半径 - (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        }
    }

    /// ① 单块提取（`Near`）⇒ 非空结果 ∕ 索引数是 3 的倍数。
    #[test]
    fn 单块提取_near_非空() {
        let field = 球场 { 中心: [4.0; 3], 半径: 3.0 };
        let mesh = extract_chunk(&field, ChunkCoord([0, 0, 0]), 8.0);
        assert!(
            !mesh.result.vertices.is_empty(),
            "单块 Near 提取应有顶点：{}",
            mesh.result.vertices.len()
        );
        assert_eq!(mesh.result.indices.len() % 3, 0, "索引数必须是 3 的倍数");
        assert_eq!(mesh.coord, ChunkCoord([0, 0, 0]));
    }

    /// ② `LOD` 对比 ⇒ `Mid` 顶点数 < `Near` 顶点数（粗化 ⇒ 面变少）。
    #[test]
    fn lod对比_mid少于near() {
        let field = 球场 { 中心: [4.0; 3], 半径: 3.0 };
        let near = extract_chunk_lod(&field, ChunkCoord([0, 0, 0]), Lod::Near, 8.0);
        let mid = extract_chunk_lod(&field, ChunkCoord([0, 0, 0]), Lod::Mid, 8.0);
        assert!(
            mid.result.vertices.len() < near.result.vertices.len(),
            "Mid 顶点数（{}）应 < Near（{}）",
            mid.result.vertices.len(),
            near.result.vertices.len()
        );
    }

    /// ③ 相邻块共享面 ⇒ 无缝：`chunk (0,0,0)` ∕ `chunk (1,0,0)`（球场**中心在共享面 `x = chunk_size` 上**
    ///    ⇒ 表面跨越缝）—— ⑴ 共享面**密度逐位相同**；⑵ 两块按顶点位置精确合并后的**联合网格是流形**
    ///    （每条无向边恰 `2` 面 ∕ 每条有向边恰 `1` 次）＋ 两块都有近缝顶点（判定面非 0，`§11.17`）。
    #[test]
    fn 相邻块共享面_无缝() {
        let field = 球场 { 中心: [8.0, 4.0, 4.0], 半径: 3.0 };
        let chunk_size = 8.0f32;
        let c0 = extract_chunk(&field, ChunkCoord([0, 0, 0]), chunk_size);
        let c1 = extract_chunk(&field, ChunkCoord([1, 0, 0]), chunk_size);
        assert!(!c0.result.vertices.is_empty() && !c1.result.vertices.is_empty());

        // ⑴ 共享面密度逐位相同：`chunk 0` 采样局部 x 索引 `32 ∕ 33`（世界 x = 8.0 ∕ 8.25）
        //    vs `chunk 1` 局部 x 索引 `0 ∕ 1`（同一世界位置）⇒ 行主序平面逐位比对。
        let vs = chunk_size / CHUNK_DIMS[0] as f32; // 0.25
        let a = sample_to_array(&field, chunk_origin(ChunkCoord([0, 0, 0]), chunk_size), SAMPLE_DIMS, vs);
        let b = sample_to_array(&field, chunk_origin(ChunkCoord([1, 0, 0]), chunk_size), SAMPLE_DIMS, vs);
        let [sy, sz] = [SAMPLE_DIMS[1], SAMPLE_DIMS[2]];
        for y in 0..sy {
            for z in 0..sz {
                let ia = (32 * sy + y) * sz + z; // chunk 0 局部 x = 32
                let ib = (0 * sy + y) * sz + z; // chunk 1 局部 x = 0（同一世界位置）
                assert_eq!(
                    a[ia].to_bits(), b[ib].to_bits(),
                    "共享面密度必须逐位相同 @ (y={y}, z={z})"
                );
                let ia2 = (33 * sy + y) * sz + z;
                let ib2 = (1 * sy + y) * sz + z;
                assert_eq!(a[ia2].to_bits(), b[ib2].to_bits(), "重叠行 x=8.25 同上");
            }
        }

        // ⑵ 联合网格（按顶点坐标**精确合并**；同一世界 `cell` 被两块各算一次 ⇒ 顶点逐位相同 ⇒ 可合并）
        let mut 顶点表: HashMap<[u32; 3], u32> = HashMap::new();
        let mut 联合: Vec<u32> = Vec::new();
        let mut 顶点数 = 0usize;
        for mesh in [&c0.result, &c1.result] {
            let mut 重映射 = vec![0u32; mesh.vertices.len()];
            for (i, v) in mesh.vertices.iter().enumerate() {
                let key = [v[0].to_bits(), v[1].to_bits(), v[2].to_bits()];
                let next = 顶点数 as u32;
                let id = *顶点表.entry(key).or_insert(next);
                if id == next {
                    顶点数 += 1;
                }
                重映射[i] = id;
            }
            for &ix in &mesh.indices {
                联合.push(重映射[ix as usize]);
            }
        }
        let mut 无向: HashMap<(u32, u32), u32> = HashMap::new();
        let mut 有向: HashMap<(u32, u32), u32> = HashMap::new();
        for tri in 联合.chunks_exact(3) {
            let e = [[tri[0], tri[1]], [tri[1], tri[2]], [tri[2], tri[0]]];
            for [a, b] in e {
                let key = if a < b { (a, b) } else { (b, a) };
                *无向.entry(key).or_insert(0) += 1;
                *有向.entry((a, b)).or_insert(0) += 1;
            }
        }
        assert!(!无向.is_empty(), "联合网格应有边");
        for (边, 面) in &无向 {
            assert_eq!(*面, 2, "联合网格边 {:?} 面 = {}（≠ 2 ⇒ 缝上有裂）", 边, 面);
        }
        for (边, 次) in &有向 {
            assert_eq!(*次, 1, "联合网格有向边 {:?} 出现 {} 次（定向不一致）", 边, 次);
        }
        // 判定面非 0（`§11.17`）：两块都有近缝顶点（|x − 8.0| ≤ 1.0）
        let 近缝 = |m: &SurfaceNetsResult| {
            m.vertices.iter().filter(|v| (v[0] - chunk_size).abs() <= 1.0).count()
        };
        assert!(近缝(&c0.result) > 0 && 近缝(&c1.result) > 0, "两块都应有近缝顶点");
    }

    /// ④ `chunk_origin` 口径：`coord × chunk_size`（含负坐标）。
    #[test]
    fn chunk_origin_口径() {
        assert_eq!(chunk_origin(ChunkCoord([1, 0, 0]), 8.0), [8.0, 0.0, 0.0]);
        assert_eq!(chunk_origin(ChunkCoord([-1, 2, -3]), 8.0), [-8.0, 16.0, -24.0]);
        assert_eq!(chunk_origin(ChunkCoord([0, 0, 0]), 8.0), [0.0; 3]);
    }

    /// ⑤ `所在块坐标` floor 语义（`t7` · 含负坐标；判别力：`trunc` 会把 `-0.1` 归块 `0` ⇒ 本测试必红）。
    #[test]
    fn 所在块坐标_floor含负坐标() {
        assert_eq!(所在块坐标([0.0, 0.0, 0.0], 8.0), ChunkCoord([0, 0, 0]));
        assert_eq!(所在块坐标([7.9, -0.1, 15.9], 8.0), ChunkCoord([0, -1, 1]));
        assert_eq!(所在块坐标([-8.0, -8.0, -8.0], 8.0), ChunkCoord([-1, -1, -1]));
        assert_eq!(所在块坐标([-0.1, 8.0, -15.9], 8.0), ChunkCoord([-1, 1, -2]));
        assert_eq!(所在块坐标([100.0, -100.0, 0.4], 8.0), ChunkCoord([12, -13, 0]));
    }

    /// ⑥ `块距离` 契曼口径 ＋ `应卸载` 迟滞边界（`t7`；判别力：距离 `R+1` 留 ∕ `R+2` 卸）。
    #[test]
    fn 块距离与应卸载_迟滞边界() {
        let p = ChunkCoord([0, 0, 0]);
        assert_eq!(块距离(ChunkCoord([3, -2, 1]), p), 3, "契曼 = max(|Δ|)");
        assert_eq!(块距离(ChunkCoord([-4, 0, 0]), p), 4);
        assert_eq!(块距离(p, p), 0);
        assert!(!应卸载(ChunkCoord([4, 4, 4]), p, 3), "距离 4 = R+1 ⇒ 留（迟滞）");
        assert!(应卸载(ChunkCoord([5, 0, 0]), p, 3), "距离 5 = R+2 ⇒ 卸");
        assert!(!应卸载(p, p, 3), "玩家所在块永不卸载");
        // 与块原点口径互证：`所在块坐标(块原点) == 该块`（正 ∕ 负坐标双向）
        for c in [ChunkCoord([0, 0, 0]), ChunkCoord([-1, -1, -1]), ChunkCoord([3, -2, 7])] {
            let o = chunk_origin(c, 8.0);
            assert_eq!(所在块坐标([o[0] + 0.1, o[1] + 0.1, o[2] + 0.1], 8.0), c, "原点+ε 归回原块");
        }
    }
}
