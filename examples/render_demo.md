# 地形探索演示

在项目根目录双击 `体验地形.cmd`，或在终端运行：

```powershell
cd D:\Game\semon
cargo run --example render_demo
```

窗口会持续运行；这是自由飞行地形演示，尚无角色碰撞、采集或战斗。

| 操作 | 按键 |
|---|---|
| 水平移动 | WASD |
| 转向 | 按住鼠标左键拖动 |
| 上升 / 下降 | 空格或 E / Q 或左 Ctrl |
| 加速 | 左 Shift |
| 回到起点 | R |
| 隐藏 / 显示操作提示 | F1 |
| 保存截图 | F12 |
| 退出 | Esc 或关闭窗口 |

左上角显示附近地形的加载进度、帧率与坐标。窗口失焦时暂停接收移动输入；对角移动与单方向移动速度相同。

## 自动验收

```powershell
cargo run --example render_demo -- --benchmark --show-hud
```

流程：加载起点 → 保存起点截图 → 预热 → 飞行 8 秒、96 世界单位 → 等待终点补齐 → 保存终点截图 → 输出报告并退出。

产物位于项目目录 `.dsh/work/terrain-polish/`：`start.png`、`finish.png`、`performance.txt`；手动截图采用时间戳命名。自动验收的三个固定文件在下次运行时覆盖。

报告使用相邻 Update 起点的 `Instant` 墙钟差值，超过 250 ms 的卡顿也保留。加载、截图、预热、飞行分别统计；历史 Bevy 虚拟时间报告不能与其直接比较。近处缺块指相机水平三块半径内尚未上传/记账的块数，不是 GPU 可见性测试。

使用 `--no-shadows` 可进行无阴影性能对照。基准模式禁止手动移动，避免改变测量路线；超时、截图/报告写入失败或飞行中近处缺块会返回非零退出码。

## 启动与渲染性能诊断

远端开发分支的专用诊断保留为独立入口：

```powershell
cargo run --example render_probe
```

该入口自动加载、飞行、截图并退出，保留墙钟与虚拟帧时间对照、启动里程碑、Update/Last/render+present 分段诊断和预热对照。历史输出路径与诊断标签保持原样；地形流送和采样参数与自由探索入口不同，性能数字不能直接比较。

两个入口共享 `src/render/app.rs` 的阴影配置：`SEMON_SHADOW=on|off`、`SEMON_CASCADE` 和 `SEMON_SHADOWMAP`。诊断入口另支持 `SEMON_WARMUP=on|off`；自由探索入口的 `--no-shadows` 优先于阴影环境变量。

演示采用半单位体素、密度零交点插值和密度梯度法线；旧中点提取入口保留供现有调用方使用。后台专用线程池限制在途任务，并按距离加载固定高度带；雾的远端位于正常加载范围内。
