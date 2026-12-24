# Eirru

[![Eirru 1.0.0 正式版](https://img.shields.io/badge/release-v1.0.0-16835D?style=flat-square&logo=github)](https://github.com/cillins/Eirru/releases/tag/v1.0.0)

**下载 1.0.0** · Apple Silicon Mac [Agent 便携包](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-agent-macos-arm64.zip) / [完整包](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-macos-arm64.zip) · [源码 ZIP](https://github.com/cillins/Eirru/archive/refs/tags/v1.0.0.zip) · [安装与校验](#下载与本地运行) · [更新记录](CHANGELOG.md)

Eirru 是给 Agent 用的三维建模工具。你描述一个镜头，Agent 用白模搭景、排走位、试机位，输出供视频模型参考的图片、短片和提示词。

## 复制一句话给你的 Agent

把下面这句话发给能下载文件、运行本地命令的 Agent。已有 Eirru 目录时，直接在该目录里发给它。

```text
请按 https://github.com/cillins/Eirru/releases/tag/v1.0.0 的说明初始化 Eirru，把白模预览图和可编辑场景发给我。
```

Agent 会搭建一个 4 秒的柱廊跟拍场景，校验全部 96 帧，返回中间帧预览图 `preview.png` 和可编辑场景 `shot.json`。

![初始化示例的中间帧，橙红色人偶走在白色柱廊中](artifacts/v0.9/colonnade.png)

接着可以说「把柱廊加宽一米，保留人物走位和跟拍机位，给我看同一帧。」

[看更多样片](docs/showcase.zh-CN.md) · [建模 API](docs/agent-api.zh-CN.md) · [配套 Skill](skills/SKILL.md) · [从源码构建](#从源码构建)

## 用自己的场景试镜

简单静帧可以直接改 [JSON 模板](examples/agent/scene.json)。重复结构、人物走位和运镜可以用 [Python 生成器](examples/agent/colonnade.py) 写成场景，再交给本地 CLI 校验和渲染。默认的导演白模用球头和柱身表示人物，保留空间关系和动作节奏。

| 要做的事 | 入口 |
| --- | --- |
| 自定义模型、场景坐标、资产实例 | [JSON 与 Python API](docs/agent-api.zh-CN.md) · [组合资产](docs/library.zh-CN.md#用函数搭出道具) |
| 走位、运镜、地形 | [动画时间线](docs/animation.zh-CN.md#编写动画场景) · [脚底接地](docs/footing.zh-CN.md) |
| 升桥、关节联动和多镜头切换（源码新增） | [3 秒入门示例](examples/agent/keyframes.py) · [关键帧 API](docs/agent-api.zh-CN.md#关键帧与切镜) |
| 用路径带动骑手、司机和车辆（源码新增） | [6 秒转弯示例](examples/agent/autorig.py) · [自动骨骼 API](docs/agent-api.zh-CN.md#车辆与骑手自动骨骼) |
| 对照两套 30 秒追车预演（源码新增） | [画面对比与选用建议](examples/canal-chase/COMPARISON.md) · [20 镜与 15 镜 Eirru 工程](examples/canal-chase/README.md) · [Blender 源工程](examples/canal-chase/blender/Undertow.blend) |
| 按物体关系布局、局部修改 | [意图与 patch](docs/natural-language.zh-CN.md#agent-的结构化入口) · [可选 MCP](docs/natural-language.zh-CN.md#本地-mcp) |
| 输出参考和提示词 | [外观档位与视频](docs/reference.zh-CN.md) · [CLI 回执](#命令回执) |

关键帧和自动骨骼功能尚未发布。要运行升桥、转弯和追车示例，请用[当前源码构建](#从源码构建)的 CLI 和配套 Python 模块。两个追车工程都能在 Eirru 内直接预览和出片。只有修改或重建 Blender 源工程时才需要 Blender。上方的 1.0.0 安装包可继续使用原有示例。

## 下载与本地运行

两个预编译包都适用于 **Apple Silicon Mac（arm64）**，内含 CLI。只想让 Agent 搭景，选便携包。要运行全部示例和验收脚本，选完整包。

| 1.0.0 下载 | 校验文件 | 解压后进入 | 初始化命令 |
| --- | --- | --- | --- |
| [Agent 便携包](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-agent-macos-arm64.zip) | [SHA-256](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-agent-macos-arm64.zip.sha256) | `eirru-model/` | `python3 init.py` |
| [完整包](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-macos-arm64.zip) | [SHA-256](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-macos-arm64.zip.sha256) | `Eirru/` | `python3 skills/init.py` |
| [源码 ZIP](https://github.com/cillins/Eirru/archive/refs/tags/v1.0.0.zip) | [对应标签](https://github.com/cillins/Eirru/tree/v1.0.0) | `Eirru-1.0.0/` | `python3 skills/init.py` |

Mac 预编译程序使用临时签名（ad hoc），未经 Apple 公证。将 ZIP 和对应的校验文件放在同一目录，运行 `shasum -a 256 -c Eirru-1.0.0-agent-macos-arm64.zip.sha256` 校验便携包，输出应以 `OK` 结尾。

初始化需要 Python 3.10 或更高版本，只用标准库。源码版首次运行需要 [Rust 工具链](#从源码构建)。导出视频还需 FFmpeg 和 ffprobe。

仓库的 [AGENTS.md](AGENTS.md) 指向 [skills/SKILL.md](skills/SKILL.md)。便携包里的 `SKILL.md` 与 `init.py` 在同一目录。初始化不会改动 Agent 的全局设置。

每次运行都会新建 `out/init.*/`。成功时 JSON 回执中 `ok` 为 `true`，`preview` 和 `scene` 分别指向预览图和场景。没有可用图形设备时，加 `--no-preview` 可完成场景校验，此时 `preview` 为 `null`。

### 手动生成同一张预览图

初始化后可从项目根目录执行以下命令。自定义构建目录时，将 `BIN` 设为初始化回执中的 `bin`。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN="${CARGO_TARGET_DIR:-target}/release/eirru"; fi
mkdir -p out
RUN=$(mktemp -d ./out/model.XXXXXX)
PYTHONPATH=sdk/python python3 -B examples/agent/colonnade.py "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/shot.json" --frame 48 --out "$RUN/view.png"
```

打开 `view.png` 看中间帧。在 `check.json` 中检查 `ok` 和 `result.review.warnings`。导出整段时运行 `"$BIN" --json animate "$RUN/shot.json" --out "$RUN/movie"`。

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

[直接看样片](docs/showcase.zh-CN.md#直接试一条视频) · [剧本和资产](docs/library.zh-CN.md) · [1.0.0 验收](docs/verification/v1.0.0.zh-CN.md)

## 从源码构建

安装 Rust stable（含 Cargo）和平台链接器。首次构建需下载 `Cargo.lock` 锁定的依赖，缓存齐全后可加 `--offline`。解析场景和计算投影无需 GPU，以下 `doctor` 和 `render` 命令需要可用的图形适配器。

```sh
. ./scripts/env.sh
cargo build --release --locked --bins
BIN="${CARGO_TARGET_DIR:-target}/release/eirru"
"$BIN" doctor --json
"$BIN" validate examples/doorway.json --json
"$BIN" render examples/doorway.json --out out/preview.png --json
```

`scripts/env.sh` 只在当前项目存在本地工具链时调整当前 Shell 的路径。项目没有修改系统配置。若自行配置了交叉编译目标或构建目录，请使用 Cargo 对应的二进制路径。

## 命令回执

除持续运行的 `mcp` 外，使用 `--json` 时每条命令的标准输出是一行 JSON。公共字段为 `ok`、`op` 和 `version`。成功返回 `result`，失败返回 `error.code`、`error.message` 和适用时的 `error.path`。诊断信息写到标准错误。

| 命令 | 成功回执 |
| --- | --- |
| `prompt SOURCE --short` | 从项目或场景生成提示词，读取 `result.short_text`，无需 GPU。 |
| `asset inspect FILE`、`asset extract SCENE --instance ID --out FILE` | 查看局部资产参数、尺寸和锚点，或从场景提取实例的资产定义。[保存与复用](docs/library.zh-CN.md) |
| `story inspect FILE`、`story replay ID --shot ID --out DIR` | 检查剧本或重放归档镜头。 |
| `reference SOURCE --out DIR` | 从场景 JSON 或项目导出参考。`--all` 生成六档和切换页，`--video` 输出视频，`--portable` 把媒体嵌入页面。 |
| `build TEXT --out DIR` | 从文字新建项目，返回假设、对象 ID、检查和文件位置。 |
| `edit DIR TEXT`、`patch DIR FILE` | 从中文或一组结构化修改生成新版本，列出发生变化的字段和锁定项。 |
| `query DIR [--history] [--full]`、`restore DIR N` | 查询既有版本或以旧版为基础新增一版。 |
| `capabilities`、`mcp --root DIR` | 查询支持的资产与动作，或通过标准输入输出向本地 Agent 提供工具。 |
| `doctor` | 后端、设备类型、软件适配器标记、纹理格式及 3×2 彩色探针的读回验证。 |
| `validate SCENE` | 场景摘要和每个人偶的 `head_px`、`feet_px`、`height_px`、`in_frame`。 |
| `render SCENE --out IMAGE` | 场景摘要、设备、路径、文件字节数、对齐后的每行字节数、采样数和分阶段耗时。 |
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

完整验收从仓库根目录按表执行。每次在对应目录下新建独立子目录，具体位置见终端的 `Run directory`。渲染需要图形适配器，视频还需 FFmpeg 和 ffprobe。

| 命令 | 检查内容 | 结果目录 |
| --- | --- | --- |
| `./scripts/accept.sh` | 上述源码检查、发行构建、设备读回、门框遮挡与人物位移 | `out/acceptance/doorway/` |
| `./scripts/accept-animation.sh` | 视频解码、调速、帧采样、两套追车预演的逐帧骨骼检查与错误回执 | `out/acceptance/animation/` |
| `./scripts/accept-language.sh` | 从描述搭建场景、修改范围与预览像素 | `out/acceptance/language/` |
| `./scripts/accept-reference.sh` | 六档参考、历史版本、Agent 缓存、双人交锋、导演白模与离线审片 | `out/acceptance/reference/` |
| `python3 scripts/verify-library.py` | 归档两个剧本版本、提取资产、重放 22 镜并核对轨迹和提示词 | `out/acceptance/library/` |

以下命令直接复核 `artifacts/` 中的历史样片，结果输出到终端。

```sh
python3 scripts/verify-walk.py
python3 scripts/verify-footing.py
python3 scripts/verify-director.py
python3 scripts/verify-duel.py
python3 scripts/verify-prompts.py
```

### Rust 工作区

- [eirru-direct](crates/eirru-direct) 负责中文解析、语义对象、布景约束、修改指令与机位规划。
- [eirru-core](crates/eirru-core) 负责场景校验、人物骨架、动作和相机取样、让行条件、调速、全片预检及几何投影。
- [eirru-render](crates/eirru-render) 负责生成球头柱身、关节人偶和车辆网格，处理实例化、WGSL 光照、深度纹理、GPU 读回与 PNG 编码。
- [eirru-cli](crates/eirru-cli) 负责参数、文件读写、FFmpeg 导出、退出码、JSON 回执与端到端验收。

1.0.0 沿用 `director.intent/0.3`、`director.scene/0.3` 和 `director.animation/0.3`。版本变化见 [CHANGELOG](CHANGELOG.md)。本地解析面向已支持的场景词汇。复杂自由文本可由 Agent 拆成关系再提交。项目没有内置通用大模型、桌面界面或外部视频生成服务。

## 打包与发布前检查

在 Git 工作区根目录执行 `python3 scripts/check-release.py`，检查已跟踪和未被忽略的新增文件中是否包含本机用户目录。扫描压缩的 `.blend` 工程时，需要提供 `compression.zstd` 的 Python 或 PATH 中的 `zstd` 命令。日常构建、试镜和验收产生的文件留在 `target/`、`out/` 和 `dist/`。

在 Apple Silicon Mac 上可构建两种发行包。

```sh
./scripts/package-macos.sh --agent  # 独立便携包，含 CLI、Python 模块、示例和 API 文档
./scripts/package-macos.sh          # 完整包，另含源码、全部文档和历史样片
```

打包脚本会将编译时的本机路径改为相对路径，检查 ZIP 中的文件和可执行程序，再将压缩包和 SHA-256 校验文件写入 `dist/`。可用 `python3 scripts/check-release.py dist/*-macos-arm64.zip` 复查这两种包。

## 许可证

Eirru 采用 [MIT 许可证](LICENSE)，版权所有 © 2026 Eirru contributors。第三方依赖保留各自的许可证，发行包内附 `THIRD_PARTY_NOTICES.txt`。
