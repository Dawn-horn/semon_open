//! 密度场接口（② Bevy 移植主体 ②；波次 13 续做新队 `t21`；★ **纯 Rust ∕ 零外部 crate**）。
//!
//! ★ **边界（机器可检）**：本件**零外部 crate**（手写 3D Perlin 噪声 ⇒ 与 `surface_nets.rs` 同体例
//!   零依赖）∪ **不含** Bevy `ECS` ∕ `Mesh` ∕ `App` ⇒ 可独立编译 ∕ 测试。
//! ★ **符号约定（SDF）**：`sample` **正值 = 固体** ∕ **负值 = 空气** —— 与
//!   `surface_nets::extract` 的「正 ∕ 非正」零交叉判定直接衔接。
//! ★ **桥接口径（`P-19`）**：`sample_to_array` 的元素顺序 = **`i` 外层 ∕ `j` 中层 ∕ `k` 最内层**
//!   （= `surface_nets::索引` 的 `i * ny * nz + j * nz + k` 行主序）⇒ 输出可**直接**传
//!   `surface_nets::extract`（两件共同构成「噪声 → 网格」通路；顺序错位 = 静默换轴，禁）。

use rayon::prelude::*;

use crate::render::surface_nets::{self, SurfaceNetsResult};

/// 密度场接口（`SDF` 约定：**正值 = 固体 ∕ 负值 = 空气**）。
/// ★ **`t28`**：增加 `Send + Sync` 超特质 —— `sample_to_array` 的 `rayon` 并行需跨线程共享
/// `&dyn DensityField`（`A1` 前置；`sample` 签名 ∕ 语义**不变**，`P-15`）。
pub trait DensityField: Send + Sync {
    /// 在世界坐标 `pos` 处采样密度。
    fn sample(&self, pos: [f32; 3]) -> f32;
}

/// 手写 **3D Perlin 噪声**（经典梯度噪声；`256` 排列表 ＋ `12` 梯度 ∕ `fade` 插值；
/// 零外部 crate；输出范围约 `[-1, 1]`；同 `seed` ⇒ **确定性**逐位可复现）。
pub struct Perlin {
    perm: [u8; 512],
    /// ★ **`t28` 梯度表（`A2`：构造时预计算）**：`grads[hash]` = 该 `hash` 的梯度向量
    ///   （`256` 条目；由旧 `grad()` 的「选轴 ∕ 符号」规则逐条展开 ⇒ `sample` 时**查表直取**，
    ///   替代每次实时分支 ∕ 符号运算；数学等价：`dot(grads[h], d) ≡ grad(h, d)`）。
    grads: [[f32; 3]; 256],
}

impl Perlin {
    /// 由 `seed` 构建（`SplitMix64` 驱动的 Fisher–Yates 洗牌 ⇒ 同 `seed` 同排列）。
    pub fn new(seed: u64) -> Self {
        let mut p = [0u8; 256];
        for (i, v) in p.iter_mut().enumerate() {
            *v = i as u8;
        }
        let mut state = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut next = || {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        for i in (1..256).rev() {
            let j = (next() % (i as u64 + 1)) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for (i, v) in perm.iter_mut().enumerate() {
            *v = p[i & 255];
        }
        // ★ **`t28` 梯度表预计算（`A2`）**：旧 `grad(hash, x, y, z)` = `(±u) + (±v)`，其中
        //   `u` 的轴 ∕ 符号由 `h = hash & 15` 的位 `0` 决定 ∕ `v` 的轴由位 `1` 与 `h` 值决定 ——
        //   本表把该映射**逐 `hash` 展开**为梯度向量 ⇒ 采样时查表 ∕ 点积（数学等价 ∕ 确定性不变）。
        let mut grads = [[0.0f32; 3]; 256];
        for (i, g) in grads.iter_mut().enumerate() {
            let h = (i & 15) as u32;
            let (u轴, su) = if h < 8 {
                (0usize, if h & 1 == 0 { 1.0 } else { -1.0 })
            } else {
                (1usize, if h & 1 == 0 { 1.0 } else { -1.0 })
            };
            let (v轴, sv) = if h < 4 {
                (1usize, if h & 2 == 0 { 1.0 } else { -1.0 })
            } else if h == 12 || h == 14 {
                (0usize, if h & 2 == 0 { 1.0 } else { -1.0 })
            } else {
                (2usize, if h & 2 == 0 { 1.0 } else { -1.0 })
            };
            g[u轴] += su;
            g[v轴] += sv;
        }
        Perlin { perm, grads }
    }

    /// 3D Perlin 噪声（约 `[-1, 1]`）。
    pub fn noise3(&self, x: f32, y: f32, z: f32) -> f32 {
        let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let lerp = |t: f32, a: f32, b: f32| a + t * (b - a);
        let xi = x.floor() as i32 & 255;
        let yi = y.floor() as i32 & 255;
        let zi = z.floor() as i32 & 255;
        let xf = x - x.floor();
        let yf = y - y.floor();
        let zf = z - z.floor();
        let u = fade(xf);
        let v = fade(yf);
        let w = fade(zf);
        let g = |ox: usize, oy: usize, oz: usize, dx: f32, dy: f32, dz: f32| -> f32 {
            let h = self.perm[self.perm[self.perm[(xi + ox as i32) as usize] as usize + (yi + oy as i32) as usize] as usize + (zi + oz as i32) as usize];
            let gv = self.grads[h as usize];
            gv[0] * dx + gv[1] * dy + gv[2] * dz
        };
        let n000 = g(0, 0, 0, xf, yf, zf);
        let n100 = g(1, 0, 0, xf - 1.0, yf, zf);
        let n010 = g(0, 1, 0, xf, yf - 1.0, zf);
        let n110 = g(1, 1, 0, xf - 1.0, yf - 1.0, zf);
        let n001 = g(0, 0, 1, xf, yf, zf - 1.0);
        let n101 = g(1, 0, 1, xf - 1.0, yf, zf - 1.0);
        let n011 = g(0, 1, 1, xf, yf - 1.0, zf - 1.0);
        let n111 = g(1, 1, 1, xf - 1.0, yf - 1.0, zf - 1.0);
        lerp(
            w,
            lerp(v, lerp(u, n000, n100), lerp(u, n010, n110)),
            lerp(v, lerp(u, n001, n101), lerp(u, n011, n111)),
        )
    }
}

/// 噪声密度场（`Perlin` `fBm`：多倍频叠加；可配 **频率 ∕ 振幅 ∕ octaves** ∕ 持续度 ∕ 倍频间隔 ∕ 偏置 ∕ 种子）。
///
/// ★ `sample = bias + amplitude * fbm(pos * frequency)`；`fbm` 已按总振幅归一（约 `[-1, 1]`）。
pub struct NoiseDensity {
    /// 基频（世界坐标 × frequency 进噪声）。
    pub frequency: f32,
    /// 总振幅。
    pub amplitude: f32,
    /// 倍频数（≥ 1）。
    pub octaves: u32,
    /// 持续度（每倍频振幅 × persistence）。
    pub persistence: f32,
    /// 倍频间隔（每倍频频率 × lacunarity）。
    pub lacunarity: f32,
    /// 密度偏置（平移零面；例如负值 ⇒ 地表下移）。
    pub bias: f32,
    /// 噪声种子（同种子 ⇒ 确定性）。
    pub seed: u64,
}

impl NoiseDensity {
    /// 便捷构造（缺省：`persistence = 0.5` ∕ `lacunarity = 2.0`）。
    pub fn new(frequency: f32, amplitude: f32, octaves: u32, bias: f32, seed: u64) -> Self {
        NoiseDensity { frequency, amplitude, octaves, persistence: 0.5, lacunarity: 2.0, bias, seed }
    }
}

impl DensityField for NoiseDensity {
    fn sample(&self, pos: [f32; 3]) -> f32 {
        let perlin = Perlin::new(self.seed);
        let mut amp = 1.0f32;
        let mut freq = self.frequency;
        let mut 总 = 0.0f32;
        let mut 总幅 = 0.0f32;
        for _ in 0..self.octaves.max(1) {
            总 += amp * perlin.noise3(pos[0] * freq, pos[1] * freq, pos[2] * freq);
            总幅 += amp;
            amp *= self.persistence;
            freq *= self.lacunarity;
        }
        self.bias + self.amplitude * (总 / 总幅)
    }
}

/// ★ **地形密度场**（`t4` · A1~A4 源头修复）：**高度场型**密度 ——
/// `sample = (高度基准 − y) + 位移噪声` ⇒ `−y` 方向的基准梯度**占优**于噪声梯度 ⇒ 等值面 =
/// **单连通地形表面**：采样箱底恒为固体（无底面透空 ∕ A1）∕ 箱顶恒为空气 ∕
/// **结构性排除**孤立碎块（A2）与内部空腔；噪声梯度受幅值 × 频率上界约束（A3 ∕ A4：
/// 保守上界 `|d噪声/dy| ≤ 1.875·2·freq加权·amp ≈ 0.321·amp`，`amp < 3.1` ⇒ 严格单调）。
/// ★ **不改** `NoiseDensity` 语义（其逐位基准值测试原样保留）；本类型 = 叠加层 ∕ 组合而非改写。
pub struct 地形密度场 {
    /// 位移噪声（建议幅值 × 加权频率足够小 ⇒ y 向严格单调，见测试 ⑦ ∕ ⑧）。
    pub 位移: NoiseDensity,
    /// 高度基准（表面平均海拔；`y = 高度基准` 处密度 ≈ 纯噪声项）。
    pub 高度基准: f32,
}

impl 地形密度场 {
    /// 便捷构造。
    pub fn new(高度基准: f32, 位移: NoiseDensity) -> Self {
        地形密度场 { 位移, 高度基准 }
    }
}

impl DensityField for 地形密度场 {
    fn sample(&self, pos: [f32; 3]) -> f32 {
        self.高度基准 - pos[1] + self.位移.sample(pos)
    }
}

/// 桥接：把密度场采样成 `surface_nets::extract` 可直接消费的数组。
///
/// ★ **顺序口径（`P-19`）**：输出[k] 的 `k = (i * dims[1] + j) * dims[2] + k_idx`
/// （`i` 外层 ∕ `j` 中层 ∕ `k_idx` 最内层）＝ `surface_nets::索引` 的行主序 ⇒ **零错位直传**。
/// ★ 采样点 = 体素中心：`pos = origin + [i, j, k_idx] * voxel_size`。
pub fn sample_to_array(
    field: &dyn DensityField,
    origin: [f32; 3],
    dims: [usize; 3],
    voxel_size: f32,
) -> Vec<f32> {
    let [nx, ny, nz] = dims;
    // ★ **`t28` 优化①（`rayon` 并行）**：按 **x 行**切分（每行 `ny*nz` 个连续元素）⇒
    //   `par_chunks_mut` 并行求值 —— 各行元素互不相交 ⇒ **确定性不变**（同 `seed` 同结果）；
    //   `DensityField: Send + Sync` 超特质 ⇒ `&dyn` 可跨线程共享。
    let 行宽 = ny * nz;
    let mut out = vec![0.0f32; nx * 行宽];
    out.par_chunks_mut(行宽)
        .enumerate()
        .for_each(|(i, 行)| {
            for j in 0..ny {
                for k in 0..nz {
                    行[j * nz + k] = field.sample([
                        origin[0] + i as f32 * voxel_size,
                        origin[1] + j as f32 * voxel_size,
                        origin[2] + k as f32 * voxel_size,
                    ]);
                }
            }
        });
    out
}

/// 桥接 ＋ 提取一步到位（便捷封装；等价于 `surface_nets::extract(&sample_to_array(..), ..)`）。
pub fn sample_and_extract(
    field: &dyn DensityField,
    origin: [f32; 3],
    dims: [usize; 3],
    voxel_size: f32,
) -> SurfaceNetsResult {
    surface_nets::extract(&sample_to_array(field, origin, dims, voxel_size), dims, origin, voxel_size)
}

// ═════════════════════ 测试（派单 A3：≥ 3 个） ═════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    /// 恒零场（测试辅助）。
    struct 恒零;
    impl DensityField for 恒零 {
        fn sample(&self, _pos: [f32; 3]) -> f32 {
            0.0
        }
    }

    /// 平面场（测试辅助）：`sample = pos.y - 5.0` ⇒ `y = 5` 处切换（`≤ 5` 固体 ∕ `> 5` 空气）。
    struct 平面场;
    impl DensityField for 平面场 {
        fn sample(&self, pos: [f32; 3]) -> f32 {
            pos[1] - 5.0
        }
    }

    /// ① 恒零密度场 ⇒ `extract` 返回空（无正角 ⇒ 无零交叉）。
    #[test]
    fn 恒零场_提取空() {
        let r = sample_and_extract(&恒零, [0.0; 3], [8, 8, 8], 1.0);
        assert!(r.vertices.is_empty(), "恒零场应无顶点：{}", r.vertices.len());
        assert!(r.indices.is_empty(), "恒零场应无索引：{}", r.indices.len());
    }

    /// ② 平面密度场（`sample = pos.y - 5.0`）⇒ 提取出**近似水平面**：
    ///    全部顶点的 `y` 坐标一致（＝ 零交边中点 `5.5`，容差 `1e-5`）。
    #[test]
    fn 平面场_水平面() {
        let r = sample_and_extract(&平面场, [0.0, 0.0, 0.0], [8, 8, 8], 1.0);
        assert!(!r.vertices.is_empty(), "平面场应有顶点：{}", r.vertices.len());
        assert!(!r.indices.is_empty(), "平面场应有面");
        for (n, v) in r.vertices.iter().enumerate() {
            assert!(
                (v[1] - 5.5).abs() < 1e-5,
                "顶点 {n} 的 y = {} ≠ 5.5（水平面被破坏）",
                v[1]
            );
        }
    }

    /// ③ `NoiseDensity` ⇒ 提取非空 ∕ 顶点数 > 0 ∕ 索引数是 3 的倍数。
    #[test]
    fn 噪声场_提取非空() {
        let field = NoiseDensity::new(0.15, 3.0, 3, 0.0, 42);
        let r = sample_and_extract(&field, [-8.0; 3], [16, 16, 16], 1.0);
        assert!(r.vertices.len() > 0, "噪声场应有顶点：{}", r.vertices.len());
        assert_eq!(r.indices.len() % 3, 0, "索引数必须是 3 的倍数");
    }

    /// ④ `NoiseDensity` 确定性 ∕ 种子判别力（`P-24` 对照臂）：同 `seed` 两次采样**逐位相同**；
    ///    不同 `seed` ⇒ 至少在多数采样点不同。
    #[test]
    fn 噪声_确定性_与种子判别力() {
        let a = NoiseDensity::new(0.2, 1.0, 2, 0.0, 7);
        let b = NoiseDensity::new(0.2, 1.0, 2, 0.0, 7);
        let c = NoiseDensity::new(0.2, 1.0, 2, 0.0, 8);
        let mut 不同点 = 0;
        for i in 0..16 {
            for j in 0..4 {
                let pos = [i as f32, j as f32, (i * j) as f32];
                let (va, vb, vc) = (a.sample(pos), b.sample(pos), c.sample(pos));
                assert_eq!(va.to_bits(), vb.to_bits(), "同 seed 必须逐位确定（pos = {pos:?}）");
                if va.to_bits() != vc.to_bits() {
                    不同点 += 1;
                }
            }
        }
        assert!(不同点 > 0, "不同 seed 应产生不同噪声（判别力）");
    }

    /// ⑤ 桥接顺序口径（`P-19`）：`sample_to_array[k]` 必须等于
    ///    `field.sample(origin + [k / (ny*nz), (k / nz) % ny, k % nz] * voxel_size)`（行主序核对）。
    #[test]
    fn 桥接_顺序口径_行主序() {        let field = NoiseDensity::new(0.3, 1.0, 1, 0.5, 3);
        let dims = [3usize, 4, 5];
        let arr = sample_to_array(&field, [1.0, 2.0, 3.0], dims, 0.5);
        assert_eq!(arr.len(), 3 * 4 * 5, "长度 = dims 乘积");
        for i in 0..dims[0] {
            for j in 0..dims[1] {
                for k in 0..dims[2] {
                    let klin = (i * dims[1] + j) * dims[2] + k;
                    let pos = [1.0 + i as f32 * 0.5, 2.0 + j as f32 * 0.5, 3.0 + k as f32 * 0.5];
                    assert_eq!(
                        arr[klin].to_bits(),
                        field.sample(pos).to_bits(),
                        "顺序错位 @ ({i},{j},{k}) ⇒ 线性索引 {klin}"
                    );
                }
            }
        }
    }

    /// ⑥ 回归测试（`t28` ∕ `A3`）：优化后 `sample` 与**优化前**基准值**逐位相同**
    ///    （基准值捕获自优化前实现 ∶ `.w13-opt-preimage/preopt-ref/基准值.txt` ∕ `preopt-ref/ref.exe`；
    ///    同 `seed` ⇒ 同结果 ⇒ 确定性不变）。
    #[test]
    fn 优化后逐位匹配基准值() {
        let field = NoiseDensity::new(0.15, 3.0, 3, 0.0, 42);
        let 点: [[f32; 3]; 8] = [
            [0.0, 0.0, 0.0],
            [1.5, 2.5, 3.5],
            [-3.25, 4.125, 7.75],
            [8.0, -8.0, 8.0],
            [0.375, 0.625, 0.875],
            [-8.0, -8.0, -8.0],
            [5.5, 5.5, 5.5],
            [2.0, 2.0, 2.0],
        ];
        let 期望: [u32; 8] = [
            0,
            1037492210,
            1061732468,
            1014885752,
            1046912260,
            1057932908,
            1050753261,
            3176508559,
        ];
        for (n, pos) in 点.iter().enumerate() {
            assert_eq!(
                field.sample(*pos).to_bits(),
                期望[n],
                "基准值漂移 @ 点 {n} {pos:?}（★ 优化改变了输出 = 违反确定性不变）"
            );
        }
        let q = NoiseDensity::new(0.2, 1.0, 2, 0.0, 7);
        assert_eq!(q.sample([2.0, 3.0, 1.0]).to_bits(), 1039582043, "seed7 基准值漂移");
    }

    /// y 向违例数（测试辅助）：固定 `(x, z)`，`y` 从 `-8` 到 `8` 步进 `0.25` ⇒
    /// 统计「密度未严格递减」的违例点数（判据面 = 65 个采样点 ∕ 列）。
    fn y向违例数(field: &dyn DensityField, x: f32, z: f32) -> usize {
        let mut 违例 = 0usize;
        let mut prev = f32::INFINITY;
        let mut y = -8.0f32;
        while y <= 8.0 {
            let d = field.sample([x, y, z]);
            if d >= prev {
                违例 += 1;
            }
            prev = d;
            y += 0.25;
        }
        违例
    }

    /// ⑦ `地形密度场`（幅值 `2.0` ∕ 频率 `0.05`）**y 向严格单调** ——
    ///    结构性排除悬浮碎块 ∕ 内部空腔 ∕ 底面透空的依据（`t4` A1 ∕ A2）。
    ///    判定面 = 25 列 × 65 采样点（非 0，`§11.17`）；违例必须 = 0。
    #[test]
    fn 地形场_y向严格单调() {
        let field = 地形密度场::new(0.0, NoiseDensity::new(0.05, 2.0, 3, 0.0, 42));
        let mut 列数 = 0usize;
        for x in [-16.0f32, -5.0, 0.0, 7.5, 15.5] {
            for z in [-16.0f32, -3.0, 2.0, 9.0, 15.5] {
                assert_eq!(y向违例数(&field, x, z), 0, "y 向必须严格递减 @ ({x},{z})");
                列数 += 1;
            }
        }
        assert_eq!(列数, 25, "判定面规模 = 25 列（非 0）");
    }

    /// ⑧ **可失败对照臂**（判别力，`P-24` 同族）：同一单调判据作用于**构造反例场**
    ///    （三角波振幅足以产生局部递增段）⇒ 违例必须 > 0 ⇒ 判据 ⑦ 不是恒真。
    struct 单调反例场;
    impl DensityField for 单调反例场 {
        fn sample(&self, pos: [f32; 3]) -> f32 {
            // 三角波 ∈ [0,1]，y 向斜率 = ±0.5 ⇒ sample 斜率 ∈ {−1+1.5, −1−1.5} ⇒ 有递增段。
            let t = (pos[1] * 0.5).rem_euclid(2.0);
            let 波 = if t < 1.0 { t } else { 2.0 - t };
            5.0 - pos[1] + 3.0 * 波
        }
    }
    #[test]
    fn 地形场_单调判据_对照臂可失败() {
        let mut 违例 = 0usize;
        for x in [-5.0f32, 0.0, 7.5] {
            for z in [-3.0f32, 2.0, 9.0] {
                违例 += y向违例数(&单调反例场, x, z);
            }
        }
        assert!(违例 > 0, "反例场必须有违例（对照臂 ⇒ 判据 ⑦ 有判别力）");
    }

    /// ⑨ 箱底恒固体 ∕ 箱顶恒空气（`t4` A1 依据：采样箱内表面闭合，无底面透空 ∕ 无顶部悬空截断）。
    #[test]
    fn 地形场_箱底固体_箱顶空气() {
        let field = 地形密度场::new(0.0, NoiseDensity::new(0.05, 2.0, 3, 0.0, 42));
        for x in [-16.0f32, -5.0, 0.0, 7.5, 15.5] {
            for z in [-16.0f32, -3.0, 2.0, 9.0, 15.5] {
                assert!(field.sample([x, -8.0, z]) > 0.0, "箱底必须固体 @ ({x},{z})");
                assert!(field.sample([x, 8.0, z]) < 0.0, "箱顶必须空气 @ ({x},{z})");
            }
        }
    }
}
