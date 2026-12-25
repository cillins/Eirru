# Eirru

[![Eirru 最新正式版](https://img.shields.io/github/v/release/cillins/Eirru?style=flat-square&logo=github)](https://github.com/cillins/Eirru/releases/latest)

**在生成视频之前，先用三维白模试拍一遍。**

Eirru 是一款三维建模工具。你把想拍的画面告诉 AI 助手（Agent），它会用 Eirru 搭出可编辑的场景，安排人物走位和相机运动。白模用简单的形体表现人物和环境，方便你先看构图、试节奏。

## 复制一句话给你的 Agent

把下面这句话发给能联网、能在你电脑上运行命令的 Agent。

```text
请按 https://raw.githubusercontent.com/cillins/Eirru/main/docs/init.md 中的指引，帮我下载、校验并初始化 Eirru 最新正式版，把建模技能安装到当前 Agent 的用户级技能目录，成功后只回复「Eirru 初始化成功」。
```

![跨河车站白模。列车穿过拱形站棚，渡船从拱桥下驶出。](examples/agent/river-station.png)

**跨河车站** · 12 秒，4 个镜头。上图是最后一镜，列车和渡船同时入画。[查看场景文件](examples/agent/river-station.model.json) · [更多样片](docs/showcase.zh-CN.md#直接试一条视频)

## 从一张图到一段短片

以跨河车站为例，你可以先让 Agent 出一张图，看看构图。

> 用 Eirru 搭一座跨河车站。左边是钟楼，列车正向右驶出站棚，一艘渡船从桥洞里开出来。从河对岸拍一张全景给我看。

构图合适了，再让列车和渡船动起来。

> 把这个场景拍成 12 秒，分四个镜头。先从河岸推向钟楼，再沿轨道倒退着拍车头。第三镜贴近水面，迎着渡船拍。最后升高拉远，让列车和船同时入画。

想让渡船显得更高大，可以只改第三个镜头。

> 第三镜的相机再低一点，船速和其他三个镜头都保持不变。

确定镜头后，让 Agent 导出**无字幕的白模短片和逐镜提示词**。把短片交给支持视频参考的模型，用提示词补充光线、材质和风格，比如「清晨的薄雾刚散，玻璃站棚映着朝阳，水面泛起金色的波纹」。

## 看看其他场景

| 想看清什么 | 示例 |
| --- | --- |
| 人物和道具的相对位置 | [拱门下的两把椅子](examples/agent/two-chairs.png) · [只移动右边的椅子](docs/cli-modeling.zh-CN.md#从双椅场景开始) |
| 人在什么时候停下、什么时候过街 | [8 秒跟拍](artifacts/v0.8/street/rev-000001/video/reference.mp4) · [配套提示词](artifacts/v0.8/street/rev-000001/video/prompt-short.txt) |
| 两个人交手时谁先出拳、谁来格挡 | [双人交锋](artifacts/v0.7/duel/action/reference.mp4) · [六种白模效果对比](artifacts/v0.7/duel/comparison.png) |
| 怎样从车站外景切到室内 | [切换前](examples/agent/arrival-cut-71.png) · [切换后](examples/agent/arrival-cut-72.png) · [13 秒短片的制作方法](docs/compose.zh-CN.md#先试-13-秒的车站短片) |

你可以告诉 Agent 哪些细节最重要，比如「街道只留大轮廓，骑手松开车把的动作要看清」。[选择白模精细程度](docs/reference.zh-CN.md) · [如何用白模引导视频生成](docs/reference.zh-CN.md#视频生成时怎么用)

## 用命令行或代码建模

Agent 负责理解你的描述，Eirru 的命令行工具（CLI）负责执行。CLI 提供 21 个建模函数，既能单步试做一个部件，也能按一份 JSON 搭出整场。需要自定义计算或动作时，可以用 Python SDK。

[CLI 建模上手](docs/cli-modeling.zh-CN.md) · [白模建模指南](docs/modeling.zh-CN.md) · [多场景编排](docs/compose.zh-CN.md) · [建模 API](docs/agent-api.zh-CN.md) · [Agent 建模说明](skills/SKILL.md)

<details>
<summary>按建模任务查找示例和 API</summary>

| 要做的事 | 入口 |
| --- | --- |
| 用 CLI 建模和局部修改 | [单步与批量操作](docs/agent-api.zh-CN.md#原生-cli-建模) · [双椅静帧](examples/agent/two-chairs.model.json) · [移门动画](examples/agent/sliding-doors.model.json) · [六份可编辑示例](docs/modeling.zh-CN.md#用-json-搭景) |
| 自定义模型、场景坐标、资产实例 | [CLI、JSON 与 Python API](docs/agent-api.zh-CN.md) · [组合资产](docs/library.zh-CN.md#用函数搭出道具) |
| 从描述选造型手法、按路径搭景、控制细节 | [白模建模指南](docs/modeling.zh-CN.md) · [步桥](examples/agent/footbridge.py) · [小艇穿桥](examples/agent/skiff.py) |
| 给墙开洞、沿弯道铺路、做中空轮胎 | [月亮门与步道](examples/agent/moongate.py) · [车轮滚动](examples/agent/wheel.py) · [运行方法](docs/modeling.zh-CN.md#月亮门与车轮) |
| 成排座椅留过道、弯曲顶梁、环形柱廊与树林 | [候机厅](examples/agent/lounge.py) · [圆亭](examples/agent/rotunda.py) · [预览与运行](docs/modeling.zh-CN.md#候机厅和圆亭) |
| 走位、运镜、地形 | [动画时间线](docs/animation.zh-CN.md#编写动画场景) · [脚底接地](docs/footing.zh-CN.md) |
| 把多个场景按顺序剪成一条片 | [原生编排与硬切预览](docs/compose.zh-CN.md) · [13 秒车站短片，3 场 6 镜](examples/agent/arrival.compose.json) |
| 升桥、关节联动和多镜头切换 | [3 秒入门示例](examples/agent/keyframes.py) · [关键帧 API](docs/agent-api.zh-CN.md#关键帧与切镜) |
| 用路径带动骑手、司机和车辆 | [6 秒转弯示例](examples/agent/autorig.py) · [自动骨骼 API](docs/agent-api.zh-CN.md#车辆与骑手自动骨骼) |
| 对照两套 30 秒追车预演 | [画面对比与选用建议](examples/canal-chase/COMPARISON.md) · [20 镜与 15 镜 Eirru 工程](examples/canal-chase/README.md) · [Blender 源工程](examples/canal-chase/blender/Undertow.blend) |
| 按物体关系布局、局部修改 | [意图与 patch](docs/natural-language.zh-CN.md#agent-的结构化入口) · [按版本预览](docs/natural-language.zh-CN.md#按版本预览和复用视频) |
| 让 Agent 按故事分镜并给视频模型交付素材 | [意图、事件与分镜导出](docs/agent-api.zh-CN.md#镜头语义与独立分镜) · [追车分镜标注](examples/canal-chase/cues.py) |
| 输出参考和提示词 | [外观档位与视频](docs/reference.zh-CN.md) · [CLI 回执](#命令回执) |

搭桥和船可以从[小艇穿桥](examples/agent/skiff.png)开始。做建筑、弯道或轮胎时，查看 `eirru --json capabilities` 的 `result.modeling.cli.operations` 或 `result.modeling.python`。用 `opening` 和 `extrude` 在墙上开出[月亮门](examples/agent/moongate.png)，用 `curve` 和 `offset` 从一条中心线生成步道两侧的路沿，用 `revolve` 做石灯和[车轮](examples/agent/wheel.png)。

多镜头场景可以用 Python SDK 的 `shot_cue` 标注镜头意图和事件，用 `detail` 控制白模细节。`prompt SOURCE --shot 2` 单独查看第二镜的提示词，`animate SCENE --out DIR --split-shots` 同时保留整片，并为每镜导出无字幕视频、首尾图和提示词。两套追车场景均可直接用 Eirru 渲染。只有修改或重建 Blender 源工程时才需要 Blender。

</details>

<details>
<summary>用 CLI 复现首页的跨河车站</summary>

### 用 CLI 搭建跨河车站

在 Eirru 根目录执行。先用 `capabilities` 确认 `result.modeling.cli.native=true`，再从[场景文件](examples/agent/river-station.model.json)生成动画并检查所有帧。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/station.XXXXXX)
"$BIN" --json model batch examples/agent/river-station.model.json --out "$RUN/scene.json"
"$BIN" --json validate "$RUN/scene.json" --all-frames
"$BIN" --json render "$RUN/scene.json" --frame 231 --out "$RUN/view.png"
```

最后一条命令需要图形设备，生成的 `view.png` 就是首页配图。要导出 12 秒短片和每个镜头的提示词，在有 FFmpeg 和 ffprobe 的环境中继续运行下面的命令。

```sh
"$BIN" animate "$RUN/scene.json" --out "$RUN/movie" --split-shots
```

整片在 `$RUN/movie/reference.mp4`，第三镜的提示词在 `$RUN/movie/shots/03/prompt-short.txt`。要降低第三镜的机位，复制一份[建模文件](examples/agent/river-station.model.json)，在 `timeline.camera.keys` 中将 6.25 秒和 9.458333 秒的 `eye` 第二个值各减去 0.5，再用新文件生成场景。

</details>

<details>
<summary>把车站、移门和候车厅剪成一段短片</summary>

### 用 compose 编排多场景短片

Eirru 2.0.0 新增 `compose`，用一份 JSON 指定镜头顺序、入点、时长和速度。[车站短片](examples/agent/arrival.compose.json)从上面的跨河车站选取 3 镜，穿插移门和候车厅，剪成 **3 个场景、6 个镜头，共 13 秒**。默认硬切，保留每镜完整时长。叠化和淡黑需[逐镜开启](docs/compose.zh-CN.md#手动开启叠化和淡黑)，已有转场可用 `--cuts-only` 统一改为硬切。

在 Eirru 根目录执行。先用 `capabilities` 确认 `result.composition.native=true`。`--dry-run` 只需 CPU，预览 PNG 需要图形设备，最后一行导出视频才需要 FFmpeg 和 ffprobe。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
PLAN=examples/agent/arrival.compose.json
"$BIN" --json compose "$PLAN" --dry-run
mkdir -p out
RUN=$(mktemp -d ./out/arrival.XXXXXX)
"$BIN" --json compose "$PLAN" --frame 71 --out "$RUN/before-cut.png"
"$BIN" --json compose "$PLAN" --frame 72 --out "$RUN/after-cut.png"
"$BIN" --json compose "$PLAN" --out "$RUN/film" --split-shots
```

帧号从 0 开始。第一次硬切发生在[第 71 帧的车站外景](examples/agent/arrival-cut-71.png)和[第 72 帧的移门](examples/agent/arrival-cut-72.png)之间。只想[预览切点](docs/compose.zh-CN.md#单帧预览转场)时，跳过最后一行即可。

打开 `$RUN/film/reference.mp4` 查看无字幕整片。`--split-shots` 另存每镜的视频和提示词，第一镜在 `$RUN/film/shots/01/`。保留 `$RUN/film/composition.json` 即可独立重放整片。

要[检查主体是否完整入画](docs/agent-api.zh-CN.md#检查主体是否完整入画)，在源动画的 `timeline.shots[].subjects` 标明主体 ID。预检会报告越界部件、边缘和最严重的帧。比如第 4 镜的列车横穿窗外，用 `--frame 203` 可复核车身出画是否符合预期。出画提醒不会阻止导出。

</details>

<details>
<summary>用 Python SDK 预览柱廊跟拍</summary>

### 手动预览柱廊示例

![柱廊跟拍示例的中间帧，橙红色人偶走在白色柱廊中](artifacts/v0.9/colonnade.png)

这个示例需要 Python 3.10+ 和图形设备。在 Eirru 根目录执行。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN="${CARGO_TARGET_DIR:-target}/release/eirru"; fi
mkdir -p out
RUN=$(mktemp -d ./out/model.XXXXXX)
PYTHONPATH=sdk/python python3 -B examples/agent/colonnade.py "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/shot.json" --frame 48 --out "$RUN/view.png"
```

打开 `view.png` 看中间帧。在 `check.json` 中检查 `ok`、`result.review.warnings` 和 `result.review.framing_warnings`。若有[主体出画提醒](docs/agent-api.zh-CN.md#检查主体是否完整入画)，用 `--frame` 查看 `worst_frame`。导出整段时运行 `"$BIN" --json animate "$RUN/shot.json" --out "$RUN/movie"`。

</details>

<details>
<summary>查看命令回执、退出码和常见错误</summary>

## 命令回执

使用 `--json` 时每条命令的标准输出是一行 JSON。公共字段为 `ok`、`op` 和 `version`。成功返回 `result`，失败返回 `error.code`、`error.message` 和适用时的 `error.path`。诊断信息写到标准错误。

| 命令 | 成功回执 |
| --- | --- |
| [`init`](docs/init.md) | 逐帧校验示例，默认安装用户级建模技能，换项目也能直接使用。详见[回执字段](docs/agent-api.zh-CN.md#初始化回执)。 |
| `model list [OP]` | 列出建模操作，指定操作时只返回该函数的参数、返回值与示例。 |
| `model OP [参数]`、`model batch FILE` | 无 `--out` 时从 `result.value` 读取结果，写入新文件时返回 `result.path`、`bytes`、`steps`。 |
| `prompt SOURCE --short` | 从项目或场景生成提示词，读取 `result.short_text`，无需 GPU。 |
| `asset inspect FILE`、`asset extract SCENE --instance ID --out FILE` | 查看局部资产参数、尺寸和锚点，或从场景提取实例的资产定义。[保存与复用](docs/library.zh-CN.md) |
| `story inspect FILE`、`story replay ID --shot ID --out DIR` | 检查剧本或重放归档镜头。 |
| `reference SOURCE --out DIR` | 从场景 JSON 或项目导出参考。`--all` 生成六档和切换页，`--all --portable` 把媒体嵌入页面，`--video` 输出视频。用 `reference DIR --video --reuse` 复用项目视频。 |
| `build --intent FILE --out DIR` | 从 `director.intent/0.3` 新建布局项目，返回对象 ID、检查和文件位置。将 `--out DIR` 换成 `--dry-run` 仅试算。 |
| `edit DIR --intent FILE`、`patch DIR FILE` | 用完整意图或局部修改清单生成新版本。只改外观或备注时用 `edit DIR --appearance …` 或 `--note …`。 |
| `query DIR [--history] [--full]`、`restore DIR N` | 查询既有版本或以旧版为基础新增一版。 |
| `capabilities` | 查询支持的建模操作、资产、动作及结构化输入示例。 |
| `doctor` | 后端、设备类型、软件适配器标记、纹理格式及 3×2 彩色探针的读回验证。 |
| `validate SCENE` | 场景摘要和人偶的 `head_px`、`feet_px`、`height_px`、`in_frame`。动画加 `--all-frames`，从 `result.review.framing_warnings` 读取主体出画提醒。 |
| `render SOURCE --out IMAGE` | 从场景文件或项目渲染单帧。项目可用 `--revision N` 选版、`--plan-view` 取俯视图。 |
| `compose PLAN --dry-run` | 检查切点。`result.shots[].transition.preview_frames` 给出建议预览帧，`result.framing_warnings` 中的 `worst_frame` 可直接用于成片预览。 |
| `compose PLAN --frame N --out IMAGE.png` | 按从 0 开始的成片帧号预览。`--json` 给出来源镜头，重叠时还会返回混合权重。 |
| `compose PLAN --out DIR` | 选镜、裁剪、调速并按顺序成片，默认硬切。`--cuts-only` 忽略已有转场，`--split-shots` 另存独立分镜。 |
| `animate SCENE --out DIR` | 导出清单、首尾及预览帧、逐帧轨迹、调度结果和视频解码检查。 |
| `retime SCENE --clip ID --factor 1.2 --anchor 2.8 --out FILE` | 以指定秒数为锚点生成新修订，列出调速前后的时间和速度，保留原文件。 |

`in_frame` 只表示头顶和双脚中点都在相机视锥内。被墙挡住的人也可能为真。相机后方无法投影的点返回 `null`。写出图片时会自动建目录，先在目标目录生成临时文件，成功后再替换目标，禁止覆盖输入场景。

| 退出码 | 含义 |
| --- | --- |
| 0 | 命令成功 |
| 2 | 参数、场景数据或输出路径冲突，例如 `DUPLICATE_ID` 或 `INVALID_SIZE` |
| 3 | 适配器、设备、GPU 或读回错误，例如 `NO_ADAPTER` |
| 4 | 输入文件读取、编码、视频探测或写入失败 |

默认按设备类型尝试图形适配器，硬件优先，可用的软件适配器也会被探测。可用 `WGPU_BACKEND=metal` 或 `WGPU_BACKEND=vulkan` 限定后端。遇到 `NO_ADAPTER` 时先检查环境是否限制了后端、设备是否可访问以及驱动是否可用。`validate` 和 CPU 测试仍可运行。

</details>

## 版本与兼容性

[最新正式版](https://github.com/cillins/Eirru/releases/latest)提供 Apple Silicon Mac 预编译包和 SHA-256 校验文件。其他平台可[从源码构建](#从源码构建)。渲染图片需要图形设备，导出视频还需要 FFmpeg 和 ffprobe。

当前源码版本为 **2.0.1**。[发布说明](https://github.com/cillins/Eirru/releases/tag/v2.0.1) · [更新记录](CHANGELOG.md) · [验收记录](docs/verification/v2.0.1.zh-CN.md)

<details>
<summary>从 1.x 升级、文件格式和切镜精度</summary>

**从 1.x 升级**　2.0.0 已移除内置自然语言解析和 MCP 服务。你仍可用自然语言向 Agent 描述场景。Agent 生成结构化 JSON 交给 CLI 执行，也可直接调用 Python SDK。旧项目仍可查询、修改和恢复，中文视频提示词和 `--note` 继续可用。

用 `build --intent FILE --out DIR` 新建布局项目，`patch DIR FILE` 局部修改，`edit DIR --intent FILE` 整体替换。旧命令 `build TEXT`、`edit DIR TEXT` 和 `--prompt-file` 的替代用法见[迁移示例](docs/natural-language.zh-CN.md#从旧命令迁移)。

多场景编排使用 `eirru.compose/1`。原有的 `eirru.model/1`、`director.intent/0.3`、`director.scene/0.3` 和 `director.animation/0.3` 格式继续支持。带 `mesh` 的场景需要 1.3.0 或更高版本的 CLI。详见[更新记录](CHANGELOG.md)。

**切镜精度**　2.0.0 修复了小数秒舍入导致切镜晚一帧或误报 `INVALID_SHOT` 的问题。24 fps 下，`3.4166667` 秒对齐第 82 帧，变速取样仍保留实际时刻。

</details>

## 从源码构建

Eirru 的核心引擎用 Rust 编写。构建需要 Rust stable（含 Cargo）和平台链接器。在源码根目录执行以下命令。

```sh
. ./scripts/env.sh
cargo build --release --locked --bins
BIN="${CARGO_TARGET_DIR:-target}/release/eirru"
"$BIN" --version
```

首次构建会下载 `Cargo.lock` 锁定的依赖，缓存齐全后可加 `--offline`。`scripts/env.sh` 只在项目有本地工具链时调整当前 Shell 的路径。使用自定义构建目录或交叉编译时，请按实际路径选择可执行文件。用 `"$BIN" --json doctor` 检查渲染设备。

## 测试与开发

[参与开发](CONTRIBUTING.md) · [设计文档](docs/Director-Engine.zh-CN.md) · [各版验收记录](docs/verification/)

<details>
<summary>仓库目录和 Rust 模块</summary>

## 目录导航

| 目录 | 用途 |
| --- | --- |
| [crates/](crates/) | Rust 引擎、渲染、布局求解和 CLI |
| [sdk/python/](sdk/python/) · [skills/](skills/) | 编程建模和 Agent 调用 |
| [examples/](examples/) | 可编辑输入与生成器。入门看 [agent](examples/agent/)，多镜头看 [江南水镇](examples/jiangnan/) 和 [机场](examples/airport-b12/) |
| [docs/](docs/) | [建模 API](docs/agent-api.zh-CN.md)、[示例与兼容性](docs/showcase.zh-CN.md)、[设计文档](docs/Director-Engine.zh-CN.md)和[各版验收记录](docs/verification/) |
| [scripts/](scripts/) | 构建环境、验收、重放和打包脚本 |
| [artifacts/](artifacts/) | 按版本保存的样片与回归基准，测试和文档会读取 |
| `out/` | 本地试镜与中间文件。验收按类型存入 `out/acceptance/` |
| `dist/` | 本地交付包与样片。历史发行文件按版本存入 `dist/archive/` |
| `target/` · `.tools/` | Cargo 构建目录和可选的本地工具链 |

### Rust 工作区

- [eirru-direct](crates/eirru-direct) 负责程序化建模、语义对象、布景约束、结构化修改与机位规划。
- [eirru-core](crates/eirru-core) 负责场景校验、人物骨架、动作和相机取样、让行条件、调速、全片预检及几何投影。
- [eirru-render](crates/eirru-render) 负责生成球头柱身、关节人偶和车辆网格，处理实例化、WGSL 光照、深度纹理、GPU 读回与 PNG 编码。
- [eirru-cli](crates/eirru-cli) 负责参数、文件读写、FFmpeg 导出、退出码、JSON 回执与端到端验收。

</details>

<details>
<summary>运行源码检查、完整验收和历史样片回归</summary>

只检查源码时可运行以下命令，无需 GPU。

```sh
. ./scripts/env.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

完整验收从仓库根目录按表执行。每次在对应目录下新建独立子目录，具体位置见终端的 `Run directory`。渲染需要图形适配器，视频还需 FFmpeg 和 ffprobe。

| 命令 | 检查内容 | 结果目录 |
| --- | --- | --- |
| `./scripts/accept.sh` | 上述源码检查、发行构建、设备读回、门框遮挡与人物位移 | `out/acceptance/doorway/` |
| `./scripts/accept-animation.sh` | 视频解码、变速取样、切镜精度、主体出画、转场预览与整片逐像素比对、重放、分镜边界、逐镜提示词、两套追车预演的逐帧骨骼检查与错误回执 | `out/acceptance/animation/` |
| `./scripts/accept-language.sh` | 从 JSON 意图搭景、局部修改、版本管理与预览像素 | `out/acceptance/language/` |
| `./scripts/accept-reference.sh` | 六档参考、历史版本、Agent 缓存、双人交锋、导演白模与离线审片 | `out/acceptance/reference/` |
| `python3 scripts/verify-modeling.py` | 21 种造型与摆放操作、洞口遮挡、资产提取、步桥、小艇、月亮门、车轮、候机厅与圆亭示例 | 临时目录，完成后自动清理 |
| `python3 scripts/verify-model-cli.py` | 21 个函数逐项对照 SDK，运行 CLI 帮助示例和六份 JSON，检查双椅局部修改、移门切镜与车站净空 | 临时目录，完成后自动清理 |
| `python3 scripts/verify-library.py` | 归档两个剧本版本、提取资产、重放 22 镜并核对轨迹和提示词 | `out/acceptance/library/` |

以下命令直接复核 `artifacts/` 中的历史样片，结果输出到终端。`verify-prompts.py` 用存档视频和轨迹核对提示词中的角色、动作顺序与时机。需要交互审片时，可[按需生成离线页](docs/reference.zh-CN.md#直接试用)。`accept-reference.sh` 会验证新生成的页面。

```sh
python3 scripts/verify-walk.py
python3 scripts/verify-footing.py
python3 scripts/verify-director.py
python3 scripts/verify-duel.py
python3 scripts/verify-prompts.py
```

</details>

<details>
<summary>打包与发布前检查</summary>

## 打包与发布前检查

在 Git 工作区根目录执行 `python3 scripts/check-release.py`，检查已跟踪和未被忽略的新增文件中是否包含本机用户目录。扫描压缩的 `.blend` 工程时，需要提供 `compression.zstd` 的 Python 或 PATH 中的 `zstd` 命令。日常构建、试镜和验收产生的文件留在 `target/`、`out/` 和 `dist/`。

维护者在 Apple Silicon Mac 上运行以下命令，生成供 Agent 下载的发行文件。

```sh
./scripts/package-macos.sh --agent
```

打包脚本会将编译时的本机路径改为相对路径，检查 ZIP 中的文件和可执行程序，再将压缩包和 SHA-256 校验文件写入 `dist/`。可用 `python3 scripts/check-release.py dist/*-macos-arm64.zip` 复查。维护者需要连同源码和历史样片一并归档时，可以省略 `--agent`。

</details>

## 许可证

Eirru 采用 [MIT 许可证](LICENSE)，版权所有 © 2026 Eirru contributors。第三方依赖保留各自的许可证，发行包内附 `THIRD_PARTY_NOTICES.txt`。
