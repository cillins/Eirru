# Eirru 1.0.0 · Agent 建模 API

**用 Python 生成几何，用 CLI 校验、预览和导出。** 简单静帧直接编辑 JSON。一次提交整个场景，几千个部件也只需一次 `render`。已有明确坐标时跳过 `build`、MCP 和资产入库。

| 任务 | 从哪里开始 | 得到什么 |
| --- | --- | --- |
| 放物体、改尺寸、试机位 | [静帧模板](../examples/agent/scene.json) → `validate` → `render` | 可编辑场景、投影、PNG |
| 造重复结构、控制人物和镜头 | [柱廊生成器](../examples/agent/colonnade.py) → `validate --all-frames` → `animate` | 动画 JSON、逐帧轨迹、参考片 |
| 根据文字或物体关系自动排布 | [布局意图](../examples/language/studio.intent.json) → `build --intent` 或 MCP `layout_solve` | 布局、约束检查、项目版本 |

## 初始化环境

源码和完整发行包从根目录执行 `python3 skills/init.py`，独立便携包在 `eirru-model/` 下执行 `python3 init.py`。需要 Python 3.10+。脚本向标准输出写一行 JSON，成功时读取 `bin`、`sdk`、`scene` 和 `preview` 的绝对路径。无图形设备加 `--no-preview`，此时 `preview` 为 `null`。每次输出在当前工作目录的 `out/init.*/` 下。

## 先出第一张图

在 Eirru 仓库、完整发行包或便携包根目录运行。命令按顺序共用一个 Shell。便携包自带 `bin/eirru`。源码首次运行先执行 `. ./scripts/env.sh` 和 `cargo build --release --locked --bin eirru`。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
RUN=$(mktemp -d ./out/model.XXXXXX)
cp examples/agent/scene.json "$RUN/scene.json"
"$BIN" --json validate "$RUN/scene.json"
"$BIN" --json render "$RUN/scene.json" --appearance director --out "$RUN/view.png"
```

预期 `result.object_count=5`，`result.projections[0].in_frame=true`。打开 `result.path` 指向的 960 × 540 PNG，人物应在左，长椅在右。试着把 `actor.feet[0]` 从 `-0.45` 改到 `0.35`，保留相机并换一个 PNG 文件名再渲染。人物的 `feet_px[0]` 应增大。

## 场景字段速查

坐标为右手系 `[x,y,z]`，单位米，Y 向上，XZ 为地面，局部正前方为 +Z。绕 Y 轴的 `yaw_deg=90` 将 +Z 转向 +X。地面要显式建模。盒底贴地时 `center.y = 地面高度 + size.y / 2`。模板地板中心高 −0.1 米、厚 0.2 米，顶面恰好在 Y=0。

| 字段 | 规则 |
| --- | --- |
| `schema` | 静帧 `director.scene/0.3`，动画 `director.animation/0.3`。程序版本 1.0.0 沿用原有文件协议。 |
| `id`、`revision`、`seed` | 非空场景名、无符号整数版本和种子，三项都要写。 |
| `objects` | 必填数组，可为空。物体均需 `id` 与 `kind`。ID 保持唯一，便于改动和跟拍。 |
| `kind="box"` | 必填 `center` 和 `size`，后者为局部 X、Y、Z 的完整正边长。可加 `yaw_deg`、`tone`、`profile`。 |
| `kind="mannequin"` | 必填 `feet`、`height`、`forward`。分别为双脚中点、正身高、朝向向量。 |
| `kind="car"` | 必填 `ground`、`size`、`forward`。分别为车底中心的地面投影、[宽,高,长]、车头朝向。人物和车辆的朝向都须有非零水平分量。 |
| `instances` | 可选数组，放置程序化组合体。每项含 `id`、`asset`、`at`，可选 `yaw_deg`、正数 `scale` 和 `label`。 |
| `camera` | 必填 `eye`、`target`、`up`、`fov_y_deg`、`near`、`far`。目标与视点不同，视线与上向量不平行。垂直视场角在 0° 和 180° 之间，`0 < near < far`。正俯拍可用 `up=[0,0,-1]`。 |
| `output` | 必填 `width`、`height` 和 `pass:"clay"`。通过 CLI 的 `--appearance` 选外观。 |
| `timeline`、`terrain` | 仅用于动画。必须有时间线，坡面按需提供。 |

`box` 默认长方体。可选轮廓为 `cylinder`（沿 Y 的圆柱或椭圆柱）、`narrow_top`、`narrow_base`、`leaf`。圆柱的 X、Z 尺寸为直径。`tone` 为 0 到 1 的线性灰度，使用 `--appearance clay` 查看。默认 `director` 用球头和柱身表达走位，按场景分配色调。其他可选值为 `action`、`pose`、`minimal`、`structure`。

## 用 Python 批量建模

[Python 模块](../sdk/python/eirru.py) 只用 Python 3.10+ 标准库。下面沿用前面的 `RUN`，把柱廊生成器复制到修改过的场景旁边。也可以直接在原始模板上试运行。每次写入请选择新文件。

```sh
cp examples/agent/colonnade.py "$RUN/colonnade.py"
PYTHONPATH=sdk/python python3 -B "$RUN/colonnade.py" "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --time 2 --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/shot.json" --frame 48 --out "$RUN/middle.png"
```

原始模板加上 5 组各 7 个部件的门柱，`object_count` 应为 40。`check.json` 中的 `result.instances` 有 5 项。修改 `portal(span=5.2)` 的实参即可一次改变所有门柱间距。动画里 `walk.to` 固定了终点，平移整条路线时同步修改起点和终点。

| Python 接口 | 用法 |
| --- | --- |
| `@eirru.asset(id, label=..., version=1, tags=())` | 装饰 `def portal(b, *, span=4.6): ...`。调用 `portal()` 获取含参数和几何的 `eirru.asset/1` 字典。参数支持数值、字符串和布尔值。 |
| `b.box(center, size, id=..., yaw_deg=0, profile=..., tone=...)` | 加入局部部件。`id` 可自动生成，省略不用的参数。`b.extend(boxes)` 可复用局部盒体。 |
| `b.anchor(name, position, yaw_deg=0)` | 定义局部锚点及朝向。 |
| `eirru.instance(asset, id, at=(0,0,0), yaw_deg=0, scale=1, label=None, anchor=None)` | 返回放入 `instances` 的独立快照。指定 `anchor` 会让该点落在 `at`。生成后的 JSON 中 `at` 是反算出的实例原点。 |
| `eirru.write(path, document)`、`eirru.read_asset(path)` | 写入新 JSON 文件，或读取局部资产。读取后仍用 CLI 做完整校验。 |

场景内嵌资产快照。改变形状应重新调用生成器。手写 `asset.parts` 时每项使用 `id`、`center`、`size` 与可选轮廓、灰度、摆角，省略 `kind`。不要占用展开后的 `实例ID.部件ID`。需要取回组合体时用 `asset extract "$RUN/shot.json" --instance bay_0 --out "$RUN/portal.json"`。

## 动画与导出

`timeline` 用 `fps`、`duration_s`、`clips`，可加 `camera`、`preview_s`。`clips` 中每项要有唯一 `id`、`target`、`action`、`start_s`、`end_s`。同一目标的片段可首尾相接，不能重叠。时间单位为秒。

- 人偶用 `walk`、`shuffle` 加绝对终点 `to`，`turn` 加新 `forward`，`stop` 或 `idle` 原地停留。
- 盒子、车、组合实例用 `move` 加绝对终点 `to`。车沿车头方向水平行驶。组合实例取根 ID，整组平移到新原点，旋转和缩放在放置时确定。
- 顶层 `camera` 决定初始构图。`timeline.camera` 可省略或选 `{"mode":"fixed"}`、`{"mode":"follow","subject":"actor","lag_s":0.1}`、`{"mode":"dolly","distance_m":1}`、`{"mode":"orbit","degrees":45}`。纯推拉或环绕可用空 `clips`。
- `--frame` 从 0 开始，与 `--time` 互斥。示例为 4 秒 × 24 fps，编码帧为 0 至 95。用 `--time 4` 单独检查精确终点。

```sh
"$BIN" --json animate "$RUN/shot.json" --out "$RUN/movie"
"$BIN" --json prompt "$RUN/shot.json" --short
```

`result.directory` 下的 `reference.mp4` 是原速片，`prompt-short.txt` 是配套提示词，`trajectory.jsonl` 记录逐帧轨迹。MP4 需要偶数宽高、支持 libx264 的 FFmpeg 和 ffprobe。只需帧序列可加 `--frames-only`。只检查构图时用 `render` 即可。

## 让 Agent 判断结果

CLI 加 `--json` 后从 stdout 读一行 JSON，先检查退出码与 `ok`。成功读 `result`，失败读 `error.code`、`error.path` 和 `error.message`。保留 stderr 诊断。`validate` 只需 CPU，`doctor` 可探测图形设备。

| 信号 | 下一步 |
| --- | --- |
| `projections[].in_frame` | 头脚投影是否入画。像素原点在左上角，X 向右、Y 向下。入画仍可能被挡，检查实际 PNG。 |
| `review.warnings` | 仅动画加 `--all-frames`。检查 `OUT_OF_FRAME`、`CAMERA_INTERSECTION`、`POSSIBLE_OCCLUSION`，抽看对应帧，保留有意遮挡。 |
| `INVALID_FIELD`、`UNKNOWN_KIND`、`DUPLICATE_ID` | 按路径改字段、物体类型或 ID。不把布局词表里的 `chair`、`table` 写进 `objects[].kind`。 |
| `INVALID_UP`、`INVALID_FORWARD` | 检查俯视上向量或人物、车辆的水平朝向。 |
| `ANIMATION_REQUIRED`、`FRAME_OUT_OF_RANGE` | 静帧省略时间选择和全帧检查。动画的最大帧号为帧数减一。 |
| `NO_ADAPTER` | 保留输入和 CPU 校验结果，出图需要可用的图形适配器。 |

单文件上限 8 MiB，每镜最多 4096 个展开物体。单边不超过 8192 像素，每帧最多 16,777,216 像素。动画 1–120 fps，时长乘帧率必须为 1–7200 的整数，总像素数最多 40 亿。

## 按关系布局与 MCP

`capabilities` 返回模板、语义对象、关系和动作。`director.intent/0.3` 通过 `entities` 交给求解器。`patch`、`query` 操作项目目录。自定义几何直接修改生成器并重写场景即可。

```sh
"$BIN" --json capabilities > "$RUN/capabilities.json"
"$BIN" --json build --intent examples/language/studio.intent.json --no-preview --out "$RUN/studio"
"$BIN" --json query "$RUN/studio" --id table
```

已有 MCP 客户端可启动同一可执行文件，参数为 `["mcp","--root","/绝对路径/项目集合"]`，使用 stdio。先调用 `tools/list`。`layout_solve` 可试算 `text` 或 `intent`，`scene_create`、`scene_patch`、`preview_render` 处理项目。工具错误检查 `isError` 与 `structuredContent.error`。MCP 的 `scene_validate` 接收项目名，校验自定义场景文件请用 CLI。

[可运行的 JSON-RPC 会话](../examples/language/agent.jsonl) 包含握手、建场、改柜子与取图。可在新目录试跑，回执含图像，建议重定向。

```sh
mkdir -p "$RUN/mcp"
"$BIN" mcp --root "$RUN/mcp" < examples/language/agent.jsonl > "$RUN/replies.jsonl"
```
