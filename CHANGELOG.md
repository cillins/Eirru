# Eirru 更新记录

首次使用请[复制一句话给 Agent](https://github.com/cillins/Eirru#复制一句话给你的-agent)，自动获取[最新正式版](https://github.com/cillins/Eirru/releases/latest)。初始化无需 Python，请按[当前指南](https://github.com/cillins/Eirru/blob/main/docs/init.md)操作。以下各版记录保留当时的功能和验收结果。

## 未发布

- README 的一句话直接指向 [Agent 初始化指南](docs/init.md)。下载、校验、构建和旧版兼容步骤集中在这份文件中。
- 新增原生 `eirru init`，移除源码和后续发行包中的旧 Python 初始化入口。先查 `eirru --json capabilities`。当 `result.initialization.native=true` 时，运行 `eirru --json init --root "$ROOT"` 校验移门动画的 96 帧，从 `result` 读取路径和检查结果。默认无需 Python 或图形设备，按需加 `--preview`。[初始化指南](https://github.com/cillins/Eirru/blob/main/docs/init.md)兼容已发布的 v2.0.0，使用 `model batch` 和 `validate --all-frames` 即可。
- 移除 `artifacts/` 下的 13 个历史 HTML 审片页，保留样片、提示词和回归数据。需要交互审片时，可[按需生成离线页面](https://github.com/cillins/Eirru/blob/main/docs/reference.zh-CN.md#直接试用)。参考模式验收改为检查本次生成的页面。
- 更新 README 和示例指南，区分发布包自带的示例与需要源码的工程，补充组合实例关键帧、切镜预览和出画检查的用法。新增[贡献指南](https://github.com/cillins/Eirru/blob/main/CONTRIBUTING.md)。

## [2.0.0](https://github.com/cillins/Eirru/releases/tag/v2.0.0) · 2026-12-24

Agent 负责理解自然语言并写出建模步骤。Eirru 执行结构化输入，可以用一份 JSON 编排多场景短片，在导出前检查切镜和主体出画。

[Apple Silicon Mac 下载](https://github.com/cillins/Eirru/releases/download/v2.0.0/Eirru-2.0.0-agent-macos-arm64.zip) · [SHA-256 校验文件](https://github.com/cillins/Eirru/releases/download/v2.0.0/Eirru-2.0.0-agent-macos-arm64.zip.sha256) · [源码](https://github.com/cillins/Eirru/archive/refs/tags/v2.0.0.zip) · [验收记录](https://github.com/cillins/Eirru/blob/v2.0.0/docs/verification/v2.0.0.zh-CN.md)

### 从 1.x 迁移

- **不兼容变更**　移除 `build TEXT`、`edit DIR TEXT`、`--prompt-file` 等内置自然语言建模入口。新建项目用 `build --intent FILE --out DIR`，将 `id` 和可选的 `seed` 写入意图文件。局部调整用 `patch DIR FILE`，整体替换用 `edit DIR --intent FILE`。参见[迁移示例](docs/natural-language.zh-CN.md#从旧命令迁移)。
- **不兼容变更**　移除 MCP 服务和会话示例。Agent 可直接调用 CLI。用 `build --intent FILE --dry-run` 试算布局，`render DIR --revision N --plan-view --out IMAGE` 查看指定版本的俯视图，`reference DIR --video --reuse` 校验并复用项目视频。
- 历史项目仍可查询、修改和恢复。保留 `model` 的 21 个通用建模函数、JSON 批处理、Python SDK、外观选择、中文视频提示词和 `--note`。沿用已有的建模、意图、场景和动画格式。

### 多场景编排

- 新增 [`eirru compose`](docs/compose.zh-CN.md)。在 `eirru.compose/1` 中指定场景、镜头顺序、入点、时长和速度。一次导出整片，加 `--split-shots` 同时生成独立分镜。导出的 `composition.json` 可单独重放。
- 默认硬切，保留每镜完整时长。需要[叠化或淡黑](examples/agent/arrival-transitions.compose.json)时在进入镜头中指定。已有编排可用 `--cuts-only` 统一改为硬切。
- `compose PLAN --dry-run` 给出切点和建议预览帧。用 [`compose PLAN --frame N --out IMAGE.png`](docs/compose.zh-CN.md#单帧预览转场) 直接查看成片中的一帧，`--json` 回执包含源镜头取样时间和转场权重。[车站短片](examples/agent/arrival.compose.json)将 3 个场景剪成 6 个镜头，共 13 秒。

### 切镜与取景检查

- 修复小数秒舍入导致切镜晚一帧或误报 `INVALID_SHOT` 的问题。输入时间与正整数帧时刻相差不超过 0.5 微秒时自动对齐。24 fps 下，`3.4166667` 秒对应第 82 帧。变速取样保留实际时刻，错误的镜头起始帧仍会被拒绝。
- 新增[主体出画检查](docs/agent-api.zh-CN.md#检查主体是否完整入画)。`validate SCENE --all-frames` 的 `result.review.framing_warnings` 和 `compose PLAN --dry-run` 的 `result.framing_warnings` 可定位局部或整体出画，标明镜头、部件、边缘、受影响帧数和最严重帧。单帧预览和导出也会提示，保留用户安排的特写与进出画。

## [1.3.0](https://github.com/cillins/Eirru/releases/tag/v1.3.0) · 2026-12-24

Agent 可以用 CLI 试做一个部件，也可以把造型、摆放和镜头写进一个 JSON 文件，生成可编辑的白模场景。比如让右椅向右移动 20 厘米时，只需改那把椅子的实例坐标，人物和相机保持原位。

[Apple Silicon Mac 下载](https://github.com/cillins/Eirru/releases/download/v1.3.0/Eirru-1.3.0-agent-macos-arm64.zip) · [SHA-256 校验文件](https://github.com/cillins/Eirru/releases/download/v1.3.0/Eirru-1.3.0-agent-macos-arm64.zip.sha256) · [源码](https://github.com/cillins/Eirru/archive/refs/tags/v1.3.0.zip) · [验收记录](https://github.com/cillins/Eirru/blob/v1.3.0/docs/verification/v1.3.0.zh-CN.md)

### 原生 CLI 和 Agent Skill

- 新增原生 `eirru model`，全部 21 个通用建模函数支持单步参数、JSON、文件和管道输入。`model list [OP]` 可查询参数与返回值。已编译的 CLI 建模时无需 Python 或 GPU。
- `model batch` 按顺序执行 `eirru.model/1` 步骤，支持 `$ref` 复用、读取字段和提取坐标。`box`、`rod`、`asset`、`instance`、`scene` 帮助组装部件、资产及含时间线的场景。整批通过后才写入新文件。
- 更新 `eirru-model`，Agent 可按 CLI 支持的能力选择单步、批量或 SDK。`result.modeling.cli.guide` 提供[上手指南](docs/cli-modeling.zh-CN.md)，示范保持机位移动右椅和制作 4 秒双镜头移门动画。
- 新增[六份纯 JSON 建模示例](docs/modeling.zh-CN.md#用-json-搭景)，包括双椅、格栅移门、拱门步道、候机厅、圆亭和 12 秒四镜头的[跨河车站](examples/agent/river-station.model.json)。使用 `python3 scripts/verify-model-cli.py` 对照 SDK 检查单步与批量结果。

### 造型与摆放

- 新增 `transform`、`bounds` 和 `align`。整组摆放时可以按实际外沿留出过道，改完数量或尺寸后无需重算坐标。`array_grid`、`array_radial` 和 `scatter` 支持网格、环形和有最小间距的随机排列。
- 新增 `bevel`、`Builder.round_box`、`taper`、`bend` 和 `Builder.sweep_closed`。可以给盒体或轮廓倒角，制作圆角座椅、渐缩柱身、弯梁和没有接缝端盖的环梁。
- 新增[候机厅](examples/agent/lounge.py)和[圆亭](examples/agent/rotunda.py)两个参数化示例，附[预览与运行步骤](docs/modeling.zh-CN.md#候机厅和圆亭)。
- `Builder.extrude` 可挤出凹轮廓，用 `opening` 给同一部件切出矩形、拱形、圆形或自定义通孔。`Builder.revolve` 支持封口实心体与中空旋转体。
- `curve` 生成穿过控制点的平滑路径，`offset` 从同一条路径推导两侧边线，能直接搭配扫掠与沿线排列。
- 挤出体与旋转体支持镜像、贴地、实例动画和资产提取。镜头穿墙和主体遮挡检查会区分实体与通孔。读取带 `mesh` 的新场景需要 1.3.0 或更高版本的 CLI。
- 新增[月亮门与步道](examples/agent/moongate.py)和[车轮滚动](examples/agent/wheel.py)两个可编辑示例。用法见[白模建模指南](docs/modeling.zh-CN.md#月亮门与车轮)。

## [1.2.0](https://github.com/cillins/Eirru/releases/tag/v1.2.0) · 2026-12-24

Agent 可以用一条路径搭出弯曲的桥面和栏杆，用几个截面塑造屋顶或船身，再让人物按桥面实际高度落脚。

[Apple Silicon Mac 下载](https://github.com/cillins/Eirru/releases/download/v1.2.0/Eirru-1.2.0-agent-macos-arm64.zip) · [SHA-256 校验文件](https://github.com/cillins/Eirru/releases/download/v1.2.0/Eirru-1.2.0-agent-macos-arm64.zip.sha256) · [源码](https://github.com/cillins/Eirru/archive/refs/tags/v1.2.0.zip) · [验收记录](https://github.com/cillins/Eirru/blob/v1.2.0/docs/verification/v1.2.0.zh-CN.md)

### 造型与摆放

- `Builder.sweep` 沿三维折线扫掠圆形或矩形截面，`Builder.loft` 连接尺寸和偏移可变的矩形或椭圆截面。每个结果作为一个封口部件保存，支持实例动画和白模细节档位。
- `array_along` 按路径长度或数量排列物体。`mirror` 生成对称部件。`place_on` 可按指定曲面、台面或地形摆放物体，支持旋转和缩放后的组合实例。

### Agent 建模指引

- 新增[白模建模指南](docs/modeling.zh-CN.md)、[步桥](examples/agent/footbridge.py)和[小艇穿桥](examples/agent/skiff.py)示例。示例共用桥面轮廓，可直接修改桥跨、拱高和艇身截面。
- [一句话初始化](https://github.com/cillins/Eirru#复制一句话给你的-agent)继续自动选择最新正式版。回执的 `guide` 和 `modeling` 指向本地说明，用户只要求初始化时仍只回复「Eirru 初始化成功」。
- 旧场景可以继续使用。含新曲面的场景需要支持 `result.modeling` 的 CLI。若用 Python 生成场景，SDK 版本应与 CLI 匹配。曲面贴合用于摆放，人物沿坡行走仍需设置动画地形。

## [1.1.0](https://github.com/cillins/Eirru/releases/tag/v1.1.0) · 2026-12-24

用同一份场景生成整片和逐镜参考素材。每个镜头都有独立的无字幕视频、首尾帧和提示词，事件时间从该镜头的第一帧算起。

### 初始化与升级

- [Apple Silicon Mac 下载](https://github.com/cillins/Eirru/releases/download/v1.1.0/Eirru-1.1.0-agent-macos-arm64.zip) · [SHA-256 校验文件](https://github.com/cillins/Eirru/releases/download/v1.1.0/Eirru-1.1.0-agent-macos-arm64.zip.sha256) · [源码](https://github.com/cillins/Eirru/archive/refs/tags/v1.1.0.zip) · [验收记录](https://github.com/cillins/Eirru/blob/v1.1.0/docs/verification/v1.1.0.zh-CN.md)
- [一句话初始化](https://github.com/cillins/Eirru#复制一句话给你的-agent)会引导 Agent 选取并校验最新正式版。仅请求初始化时，成功后只回复「Eirru 初始化成功」。示例场景、预览图和回执保留在本地。
- 1.0.0 的场景和剧本可以继续使用。关键帧、自动骨骼和镜头语义可直接写入 JSON。使用 Python 生成器时，选用与 CLI 匹配的模块。

### 分镜与白模

- 提示词从相机剪辑与自动骨骼动作取材。增加 `timeline.shots` 和 Python `shot_cue`，支持镜头意图、主体、关键事件及短版重点。两套运河追车工程补入 35 镜的独立标注。
- `prompt --shot N` 输出指定镜头的提示词。单帧提示优先使用当前帧事件。新增 `animate --split-shots` 和 `reference --video --split-shots`，共用整片渲染，独立编码并解码核验每镜，同时导出首尾图和镜内提示词。
- 组合资产实例、盒子和连杆可标注 `core`、`action`、`decor` 三档细节。导演白模简化自动骨骼乘员，同时保留持物和手势需要的肢体。动作白模保留完整关节运动。

### 动画与自动骨骼

- 新增摩托车与汽车自动骨骼，支持转向、车轮滚动、倾斜、制动和腾空落地。乘员可以回头、俯身、侧避、腾出单手和重新握把，手脚位置由逆运动学求解。
- Python 增加 `autorig`、`drive_key`、`rider_key` 与 `hand_goal`。6 秒转弯示例使用默认骨架，30 秒追车示例使用自定义部件。逐帧数据包含关节坐标、轮胎接触点和手脚误差。
- 动画支持物体关键帧、三轴旋转、偏心转轴、父子联动、缩放和显隐。摄影机可变焦、移动和硬切，导出清单记录切点，提示词反映镜头数量。
- Python 建模模块增加 `key`、`track`、`camera_key` 和 `rod`，支持球体、椭球、局部旋转与乘色。旧场景和原有动画片段继续可用。
- 新增 3 秒升桥入门示例和[两套 30 秒运河追车工程](https://github.com/cillins/Eirru/blob/v1.1.0/examples/canal-chase/README.md)。20 镜与 15 镜版本可独立在 Eirru 中出片，完整源码保留 Blender 原工程、重建脚本、分镜和[对照图](https://github.com/cillins/Eirru/blob/v1.1.0/examples/canal-chase/COMPARISON.md)。
- `drive_key` 支持显式指定 `bank_deg`，让自动骨骼沿用导演编排的侧倾角。动画验收增加两部成片的机位、握把、脚踏、离地和回弹检查。
- 发布检查会解压扫描 Blender 工程，发现本机用户路径或无法读取工程时终止打包。

## [1.0.0](https://github.com/cillins/Eirru/releases/tag/v1.0.0) · 2026-12-24

Eirru 首个正式版。沿用 0.9.0 的建模、动画和渲染能力，新增可直接下载的发行包、校验文件和版本说明。

### 安装与交付

复现 1.0.0 时，Apple Silicon Mac 可按下表下载对应的 ZIP 和校验文件。其他平台可用 [1.0.0 源码](https://github.com/cillins/Eirru/archive/refs/tags/v1.0.0.zip)构建。

| 1.0.0 下载 | 内容 | 校验 |
| --- | --- | --- |
| [Agent 版](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-agent-macos-arm64.zip) | CLI、Python 模块、建模 Skill、入门示例和 API 文档 | [SHA-256](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-agent-macos-arm64.zip.sha256) |
| [含源码与样片的版本](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-macos-arm64.zip) | 另含源码、全部示例、历史样片和验收脚本 | [SHA-256](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-macos-arm64.zip.sha256) |

- 包内的 `SHA256SUMS` 可逐项核对解压后的文件。
- `eirru`、`director`、CLI 的 JSON 回执和初始化脚本统一报告 `1.0.0`。

### 从 0.9.0 升级

- 现有场景和剧本无需转换。布局、静帧和动画仍使用 `director.intent/0.3`、`director.scene/0.3` 和 `director.animation/0.3`，资产与剧本沿用 `eirru.asset/1` 和 `eirru.story/1`。
- 复核 1.0.0 时，在解压后的 `eirru-model/` 或 `Eirru/` 目录运行 `./bin/eirru --json validate examples/agent/scene.json`，检查版本号和庭院场景。该检查不生成预览，也不改动已有试镜。
- 历史样片和验收记录保留生成时的版本号，便于复现。

## [0.9.0](https://github.com/cillins/Eirru/commit/c9ce5e40df1b64c9cfc83928477ba61c082d679e) · 2026-12-24

首次公开源码，包含以下能力。

- 用 Python 或 JSON 搭建场景，通过 CLI 校验机位、渲染静帧和导出动画。Agent 可读取仓库内的 Skill。
- 当时的 CLI 支持自然语言和结构化意图布局，可局部修改场景并保留历史版本。2.0.0 起改由 Agent 理解自然语言。
- 编排人物和相机运动，支持脚底逆运动学、转弯与坡面接地。默认导演白模使用球头和柱身，可切换六种外观。
- 生成视频参考片、配套提示词和离线审片页，支持程序化资产、剧本归档和多镜头重放。
