# Eirru

[![Eirru 最新正式版](https://img.shields.io/github/v/release/cillins/Eirru?style=flat-square&logo=github)](https://github.com/cillins/Eirru/releases/latest)

Eirru 是面向 Agent 的三维建模工具，核心引擎用 **Rust** 编写。你描述一个镜头，Agent 通过 **CLI** 和 **JSON** 搭建白模、安排走位和运镜，输出供视频模型参考的图片、短片和提示词。需要编程建模时也可选用 Python SDK。

## 复制一句话给你的 Agent

在目标项目里打开能联网、能运行本地命令的 Agent，把下面这句话发给它。

```text
请阅读 https://raw.githubusercontent.com/cillins/Eirru/main/README.md，帮我下载、校验并初始化 Eirru 最新正式版，成功后只回复「Eirru 初始化成功」。
```

Agent 会按[初始化指南](#agent-初始化指南)选择适合本机的版本。**初始化和 CLI 建模无需 Python，也无需安装技能。** 看到「Eirru 初始化成功」后，直接描述你想建的场景即可。

![跨河车站白模。列车穿过拱形站棚，渡船从拱桥下驶出。](examples/agent/river-station.png)

**跨河车站** · 单场景，12 秒，4 个镜头 · [用 CLI 复现](#用-cli-搭建跨河车站) · [可编辑的建模 JSON](examples/agent/river-station.model.json)

[CLI 建模上手](docs/cli-modeling.zh-CN.md) · [多场景编排](#用-compose-编排多场景短片) · [看更多样片](docs/showcase.zh-CN.md) · [建模 API](docs/agent-api.zh-CN.md) · [最新正式版](https://github.com/cillins/Eirru/releases/latest) · [更新记录](CHANGELOG.md) · [从源码构建](#从源码构建)

## Agent 初始化指南

只用原生 CLI 做本地建模和逐帧校验。**不要为初始化检查、下载或安装 Python。** 直接读取 JSON，无需额外安装解析器、技能或修改全局配置。默认不渲染，无需图形设备、FFmpeg 或 ffprobe。

**旧包兼容**　初始化最新正式版时，以本节为准。跳过 ZIP 和旧标签文档里的初始化脚本。后续读取 `guide` 时只参考建模部分，无需重复初始化。若用户明确指定 1.x，按[对应版本的验收记录](docs/verification/)复核 CLI，不套用下方的新版字段。

1. **选择版本**　确认系统和 CPU 架构，从[最新正式版](https://github.com/cillins/Eirru/releases/latest)或[发布清单](https://api.github.com/repos/cillins/Eirru/releases/latest)取得 `tag_name`。仅比较版本号时去掉前导 `v`。已有经校验的同版完整目录可直接复用。
2. **校验下载**　从同一发布的 `assets` 下载匹配平台的 ZIP 和同名 `.zip.sha256`，同平台优先选含 `-agent-` 的 ZIP。用系统工具计算 ZIP 的 SHA-256，与校验文件中的对应值逐字比对。校验失败立即停止，通过后解压到新目录。Mac 程序使用临时签名，未经 Apple 公证。没有匹配的构建时，用该标签的[源码构建](#从源码构建)。
3. **定位程序**　`ROOT` 设为包含 `examples/agent/` 的 Eirru 根目录绝对路径。`BIN` 设为 `$ROOT/bin/eirru`，源码构建用实际产物路径，通常为 `$ROOT/target/release/eirru`。Windows 使用 `eirru.exe`。回到用户项目目录执行 `"$BIN" --json capabilities`，确认 `result.modeling.cli.native=true`。

下面两条路径**只执行匹配的一条**。每次 CLI 调用都要确认退出码为 0、`ok=true` 且 `version` 与所选版本一致。任一步失败都应停止并简述原因。

**支持 `result.initialization.native=true` 时**，运行以下命令。确认 `result.frames=96`，`result.warnings` 和 `result.framing_warnings` 均为空数组。`result.receipt` 指向本地回执。

```sh
"$BIN" --json init --root "$ROOT"
```

**没有原生 `init` 时（含已发布的 v2.0.0）**，直接用包内的[移门示例](examples/agent/sliding-doors.model.json)。以下为 POSIX Shell 命令，其他环境用等价方式新建独立目录。

```sh
set -e
mkdir -p out
RUN=$(mktemp -d "$PWD/out/init.XXXXXX")
GUIDE="$ROOT/SKILL.md"
if [ ! -f "$GUIDE" ]; then GUIDE="$ROOT/skills/SKILL.md"; fi
test -f "$GUIDE"
"$BIN" --json model batch "$ROOT/examples/agent/sliding-doors.model.json" --out "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --all-frames > "$RUN/validation.json"
printf 'root=%s\nbin=%s\nguide=%s\n' "$ROOT" "$BIN" "$GUIDE" > "$RUN/paths.txt"
```

读取 `validation.json`，确认 `result.scene_id` 为 `sliding-doors`，`result.review.frame_count=96`，`result.review.warnings` 和 `result.review.framing_warnings` 均为空数组。两条路径都会新建 `out/init.*/`，从原生回执的 `result` 或兼容流程的 `paths.txt` 保留 `root`、`bin`、`guide` 供后续建模使用。

**仅请求初始化时**，跳过建模提问，校验通过后只回复「Eirru 初始化成功」。场景、路径和回执留在本地。用户另有建模或预览要求时继续完成，预览可用 `render` 渲染 `shot.json` 的第 48 帧。

## 用自己的场景试镜

初始化成功后，把下面这句话发给同一个 Agent。它会使用初始化时记录的[建模说明](skills/SKILL.md)。

```text
请阅读 Eirru 初始化时记录的建模说明，用 CLI 做一张导演白模。拱门两侧各放一把椅子，人物站在中间，面向右边的椅子。相机正对拱门，保留可编辑的 JSON 和预览图。
```

接着试试「只把右椅向画面右侧移动 20 厘米，机位不变」。[CLI 建模上手](docs/cli-modeling.zh-CN.md)演示如何从同一把椅子创建两个独立实例、核对局部改动，再用另一个例子制作 4 秒双镜头动画。

Agent 将你的描述转成建模步骤、布局意图或场景 JSON，再交给 Eirru 执行。简单静帧可以直接改 [JSON 模板](examples/agent/scene.json)。支持 `model` 的 CLI 可原生执行 21 个通用建模函数，既能单步试尺寸，也能把部件、阵列和机位写进一个 JSON 文件，一次生成整场。需要自定义计算或动作逻辑时也可用 [Python 生成器](examples/agent/colonnade.py)。默认的导演白模用球头和柱身表示人物，保留空间关系和动作节奏。

你可以直接说「街道只留大轮廓，骑手松开车把的动作要看清」。如果只说「做一段追车」，Agent 可以参考[建模指南](skills/SKILL.md)，先问你想看清车距和机位、骑手动作，还是车身和街道的结构。说「你来定」就能直接开工。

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

### 用 CLI 搭建跨河车站

在 Eirru 根目录执行。原生 CLI 建模从 1.3.0 开始提供，先确认 `capabilities` 返回 `result.modeling.cli.native=true`。旧版用户可按[初始化指南](#agent-初始化指南)获取最新正式版。已有支持的二进制后，单步和批量建模均不需要 Python 或图形设备。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
"$BIN" --json model list round-box
"$BIN" model round-box --size 2,1,3 --radius 0.1 | "$BIN" model bounds --obj -
mkdir -p out
RUN=$(mktemp -d ./out/station.XXXXXX)
"$BIN" --json model batch examples/agent/river-station.model.json --out "$RUN/scene.json"
"$BIN" --json validate "$RUN/scene.json" --all-frames
"$BIN" --json render "$RUN/scene.json" --frame 231 --out "$RUN/view.png"
```

最后一条命令需要图形设备。要看 12 秒四镜头预演，安装 FFmpeg 和 ffprobe 后执行 `"$BIN" animate "$RUN/scene.json" --out "$RUN/movie"`。修改[建模步骤](examples/agent/river-station.model.json)重新生成即可改变造型、车船运动与切镜。只试静帧可选[拱门步道、候机厅或圆亭](docs/modeling.zh-CN.md#用-json-搭景)。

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

### 手动预览柱廊示例

![柱廊跟拍示例的中间帧，橙红色人偶走在白色柱廊中](artifacts/v0.9/colonnade.png)

这是可选的 Python SDK 示例，需要 Python 3.10+ 和图形设备。在初始化时记录的 `root` 目录执行。自定义构建目录时，将 `BIN` 设为记录的 `bin`。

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

## 版本与兼容性

当前源码版本为 **2.0.0**。[GitHub 发布页](https://github.com/cillins/Eirru/releases/tag/v2.0.0)提供 Apple Silicon Mac 预编译包和 SHA-256 校验文件，其他平台可[从源码构建](#从源码构建)。项目没有内置通用大模型、桌面界面或外部视频生成服务。

**切镜精度**　本版修复了小数秒舍入导致切镜晚一帧或误报 `INVALID_SHOT` 的问题。24 fps 下，`3.4166667` 秒对齐第 82 帧，变速取样仍保留实际时刻。

**从 1.x 升级**　2.0.0 已移除内置自然语言解析和 MCP 服务。你仍可用自然语言向 Agent 描述场景。Agent 生成结构化 JSON 交给 CLI 执行，也可直接调用 Python SDK。旧项目仍可查询、修改和恢复，中文视频提示词和 `--note` 继续可用。

用 `build --intent FILE --out DIR` 新建布局项目，`patch DIR FILE` 局部修改，`edit DIR --intent FILE` 整体替换。旧命令 `build TEXT`、`edit DIR TEXT` 和 `--prompt-file` 的替代用法见[迁移示例](docs/natural-language.zh-CN.md#从旧命令迁移)。

多场景编排使用 `eirru.compose/1`。原有的 `eirru.model/1`、`director.intent/0.3`、`director.scene/0.3` 和 `director.animation/0.3` 格式继续支持。带 `mesh` 的场景需要 1.3.0 或更高版本的 CLI。详见[更新记录](CHANGELOG.md)。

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

[直接看样片](docs/showcase.zh-CN.md#直接试一条视频) · [剧本和资产](docs/library.zh-CN.md) · [2.0.0 验收](docs/verification/v2.0.0.zh-CN.md)

## 从源码构建

在所选版本的源码根目录使用 Rust stable（含 Cargo）和平台链接器。首次构建需下载 `Cargo.lock` 锁定的依赖，缓存齐全后可加 `--offline`。构建和初始化无需 Python 或 GPU。

```sh
. ./scripts/env.sh
cargo build --release --locked --bins
ROOT="$PWD"
BIN=$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd -P)/eirru
"$BIN" --json capabilities
```

回到用户项目目录，按[初始化指南](#agent-初始化指南)选择对应命令。`scripts/env.sh` 只在当前项目存在本地工具链时调整当前 Shell 的路径。若自行配置了交叉编译目标或构建目录，请使用 Cargo 对应的二进制路径。需要验证图形设备时再运行 `"$BIN" --json doctor`。

## 命令回执

使用 `--json` 时每条命令的标准输出是一行 JSON。公共字段为 `ok`、`op` 和 `version`。成功返回 `result`，失败返回 `error.code`、`error.message` 和适用时的 `error.path`。诊断信息写到标准错误。

| 命令 | 成功回执 |
| --- | --- |
| `init [--root DIR] [--preview]` | 仅在 `result.initialization.native=true` 时使用。返回安装目录、可执行文件、建模说明、示例场景、逐帧校验结果和回执路径。仅 `--preview` 需要图形设备。 |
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

## 测试与开发

只检查源码时可运行以下命令，无需 GPU。

```sh
. ./scripts/env.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

以下是开发者验收命令。仅运行相应的 Python 脚本时才需要 Python，Agent 初始化和日常 CLI 建模可跳过本节。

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

### Rust 工作区

- [eirru-direct](crates/eirru-direct) 负责程序化建模、语义对象、布景约束、结构化修改与机位规划。
- [eirru-core](crates/eirru-core) 负责场景校验、人物骨架、动作和相机取样、让行条件、调速、全片预检及几何投影。
- [eirru-render](crates/eirru-render) 负责生成球头柱身、关节人偶和车辆网格，处理实例化、WGSL 光照、深度纹理、GPU 读回与 PNG 编码。
- [eirru-cli](crates/eirru-cli) 负责参数、文件读写、FFmpeg 导出、退出码、JSON 回执与端到端验收。

## 打包与发布前检查

在 Git 工作区根目录执行 `python3 scripts/check-release.py`，检查已跟踪和未被忽略的新增文件中是否包含本机用户目录。扫描压缩的 `.blend` 工程时，需要提供 `compression.zstd` 的 Python 或 PATH 中的 `zstd` 命令。日常构建、试镜和验收产生的文件留在 `target/`、`out/` 和 `dist/`。

维护者在 Apple Silicon Mac 上运行以下命令，生成供 Agent 下载的发行文件。

```sh
./scripts/package-macos.sh --agent
```

打包脚本会将编译时的本机路径改为相对路径，检查 ZIP 中的文件和可执行程序，再将压缩包和 SHA-256 校验文件写入 `dist/`。可用 `python3 scripts/check-release.py dist/*-macos-arm64.zip` 复查。维护者需要连同源码和历史样片一并归档时，可以省略 `--agent`。

## 许可证

Eirru 采用 [MIT 许可证](LICENSE)，版权所有 © 2026 Eirru contributors。第三方依赖保留各自的许可证，发行包内附 `THIRD_PARTY_NOTICES.txt`。
