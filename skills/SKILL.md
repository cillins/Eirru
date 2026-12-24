---
name: eirru-model
description: 获取并校验 Eirru 最新正式版或初始化已有环境。建模时按用户想看清的效果选择白模精度，用 Python 和 CLI 搭建或修改三维场景，安排走位和机位，导出 PNG、视频参考片和提示词。
---

# Eirru 建模

## 一句话初始化

用户只想初始化时，直接执行本节，无需安装技能、修改 Agent 配置或询问建模精度。

1. 用户指定当前仓库或本地版本时，使用指定目录。用户要求最新正式版或本地没有 Eirru 时，按 [README 的初始化指南](https://github.com/cillins/Eirru#agent-初始化指南)查询[最新正式版](https://github.com/cillins/Eirru/releases/latest)。本地已有同版环境就复用。否则自动匹配系统和架构，从同一次发布下载 ZIP 和对应的 `.sha256` 文件，校验通过后再解压。没有匹配的构建时使用该标签的源码。
2. 在用户项目目录，用 Python 3.10+ 运行所选 Eirru 根目录下的 `init.py` 或 `skills/init.py`，按实际位置使用绝对路径。无图形设备时加 `--no-preview`。脚本优先使用随附的 CLI，源码构建需要 Rust stable 和 Cargo。
3. 确认退出码为 0、回执中的 `ok` 为 `true`、`version` 符合要求，检查 `frames` 和 `warnings`。失败时根据 `error` 和标准错误排查，未解决时简述原因。

用户只要求初始化时，**成功后只回复「Eirru 初始化成功」**。预览图、场景、路径和回执留在本地，不附文件或追加提问。用户还要求查看示例或建模时，继续完成指定任务。后续搭景复用已验证的环境。

## 开工前先判断用户想看清什么

只做校验或原样导出时直接执行。局部修改沿用已有精度。用户已说明重点（如「只看两辆车的距离」「手必须握住车把」）、指定档位或给过同一场景的选择，就照做，不重复问。

新场景有几种合理做法，且选择会改变要建的几何或动作时，**动手前只问一个具体问题**。用用户提到的主体给出两三个能看出区别的选项，推荐最合适的一项并简述理由。支持点选时给出选项，也接受用户用自己的话描述。等用户选择后再搭景。

假设用户只说「做段汽车追摩托的城市戏，给视频模型参考」。

> 这段追车，你希望白模做到哪一步？我建议先看车距和机位，给视频模型留出设计车款的空间。
>
> 1. 看清谁追谁、怎样避让、镜头怎么跟。
> 2. 还要看清骑手压弯、回头和松开车把的动作。
> 3. 重点看清车身轮廓、街边护栏和路口的具体结构。

换成建筑静帧，可以问「只要看出街巷的宽窄和屋顶高低，还是要看清斗拱、门窗和檐口的形状？」不要让用户选技术参数。分辨率、模型尺寸精度和白模细节分别处理。「电影感」「4K」本身不能决定建多少细节。

用户说「你定」、要求直接做，或当前无法交互时，按每镜所需的最少细节开工，默认用导演白模，一句话说明保留什么。确定后直接执行，无需逐镜再问。

## 定位工具

优先使用回执中的 `root`、`bin` 和 `sdk`。回执中的 `modeling` 指向白模造型与构图指引。没有回执且本文件与目标程序属于同一版本时，可将 `SKILL_DIR` 设为本文件所在目录，按下面的方式定位程序。

```sh
ROOT=$(cd "${SKILL_DIR:?请指定 SKILL.md 所在目录}" && pwd -P)
if [ ! -f "$ROOT/docs/agent-api.zh-CN.md" ]; then ROOT=$(dirname "$ROOT"); fi
BIN="$ROOT/bin/eirru"
if [ ! -x "$BIN" ]; then BIN="$ROOT/target/release/eirru"; fi
"$BIN" --version
```

自定义构建目录优先使用初始化回执的 `bin`。字段、回执与故障处理见 `$ROOT/docs/agent-api.zh-CN.md`。

## 按用户意图选建模方式

把影响轮廓、遮挡、接触、速度或因果顺序的部分建出来。服装、表情、光线等可由视频模型发挥的部分写进提示词。

| 必须看懂的内容 | 建模方式 | 先看哪里 |
| --- | --- | --- |
| 构图、间距、走位和遮挡 | 导演白模 `director`，用球头柱身和大体块交代位置与朝向 | 首帧、交错时点、尾帧 |
| 对打、抓握、重心转移 | 动作白模 `action`，建分件和关节，车和乘员用 `autorig` | 手脚接触、松脱和着地前后 |
| 门窗、缝隙、道具的具体形状 | 完整白模 `clay`，按尺寸补建可见部件，剧情必需结构标为 `core` | 从实际机位检查轮廓和穿插 |
| 多镜头、升格或复杂联动 | 用 Python 编排行动和切镜，保留同一时钟和主体 ID | 切点前后各一帧及事件帧 |

动作和造型可以分开选。比如「街道简单，只有骑手的手要准」，只给骑手补关节和握把接触，街道保留体块。切换外观不会凭空生成动作、结构或写实材质。不要仅凭举手或车身侧倾推断剧情。

## 从画面选建模手法

自定义场景先想清这台相机要看见什么。用一个已知尺寸定比例，先搭主体轮廓、通道和遮挡物，再给近处补辨识特征。比如「小艇穿桥」先留出能看见船篷的桥洞，让航线经过开口，桥上站一个人交代尺度。远处的水榭保留屋檐和柱间空隙就够了。只影响表面风格的内容留给提示词。

需要造型时打开 `$ROOT/docs/modeling.zh-CN.md`，按任务取用相应段落。查看 `"$BIN" --json capabilities` 的 `result.modeling`，有该字段时使用配套 Python 模块。

- 截面沿线保持不变，用 `b.sweep` 做扶手、弯梁、管道。截面会变宽、变窄或偏移，用 `b.loft` 做屋顶、车身、船壳。
- 连排的路灯或立柱用 `eirru.array_along`。左右对称的部分只建一侧，用 `eirru.mirror` 补齐。落在台面或坡上的物体用 `eirru.place_on` 定高度。
- 从 `$ROOT/examples/agent/footbridge.py` 借用共用路径和比例，从相邻的 `skiff.py` 借用船体截面和走位。改桥高、车长或路宽时，让相关部件从同一尺寸推导。用户只改一处时保留其他机位和主体 ID。

用户拿不准时，用同一机位和同一帧预览最相关的两种效果，指出具体差别。优先用用户的场景。如果本地有 `$ROOT/examples/canal-chase/undertow.json`，也可用 `--frame 377` 示范。用下方渲染命令分别输出不同文件，比较骑手腿部姿态、轮辐和街景细节。注明是示例，避免把它当作用户的成片。

## 搭景与检查

用 Python 表达尺寸、重复结构和空间关系，一次写出完整场景 JSON，交给本地 `eirru` CLI 校验和渲染。只有几个物体时直接改 JSON 即可。按用户要求选择静帧或动画。

1. 在工作区复制最接近需求的示例。自定义曲面可直接沿用白模建模指南中的步桥脚本。简单静帧或柱廊跟拍可用下面的模板，`colonnade.py` 会读取旁边的 `scene.json`。

```sh
mkdir -p out
RUN=$(mktemp -d ./out/model.XXXXXX)
cp "$ROOT/examples/agent/scene.json" "$RUN/scene.json"
SCENE="$RUN/scene.json"
# 直接编辑 SCENE 即可。需要程序化建模时，再复制并修改生成器，最后执行下面的命令。
cp "$ROOT/examples/agent/colonnade.py" "$RUN/colonnade.py"
PYTHONPATH="$ROOT/sdk/python" python3 -B "$RUN/colonnade.py" "$RUN/shot.json"
SCENE="$RUN/shot.json"
```

2. 统一用米、Y 向上、XZ 地面。盒子取中心和完整边长，人偶取双脚中点。重复部件用 `@eirru.asset` 生成，再用 `eirru.instance` 摆放。保留稳定 ID，局部修改时沿用未改动的机位和调度。

3. 把选定的外观赋给 `LOOK`，预览、提示词和导出都沿用它。读取回执的 `ok` 和 `result`，失败时按 `error.path` 修正生成器。查看实际 PNG 确认用户关心的细节能看清，`in_frame` 只检查头脚投影。

```sh
LOOK=${LOOK:-director}  # 按上面的选择设为 action、clay 或其他指定档位
"$BIN" --json validate "$SCENE"
"$BIN" --json render "$SCENE" --appearance "$LOOK" --out "$RUN/preview.png"
```

动画用 `validate "$SCENE" --all-frames`，读 `result.review.warnings`。用 `render "$SCENE" --frame N --appearance "$LOOK" --out "$RUN/key.png"` 看关键帧，需成片再运行 `animate "$SCENE" --appearance "$LOOK" --out "$RUN/movie"`。视频需要 FFmpeg 与 ffprobe。无图形设备时交付可编辑场景与 CPU 校验结果，注明未出图。

检查步态轮廓、体积或关节时也可选 `minimal`、`structure` 或 `pose`。外观参数在命令行，场景 `output.pass` 始终填 `clay`。一次导出使用同一外观，`--split-shots` 只拆镜头。若用户要求个别镜头换档，保持时间线和机位一致，分档导出并选取对应镜头及其提示词。

遇到摩托车骑手或汽车司机时，先检查 `"$BIN" --json capabilities` 的 `result.autorig`。有此能力时从 `$ROOT/examples/agent/autorig.py` 和建模 API 的「车辆与骑手自动骨骼」开始。用 `eirru.autorig` 加车和乘员，给 `drive_key` 路线，用少量 `rider_key` 控制回头、侧避和松开握把。道具用 `parent=ids["palm_r"]` 等绑定，空车用 `height_m=None`。检查 `result.poses.rigs`、`result.review.warnings`，手脚超出可达范围时先调座位、握把或目标点。保留配套的 `eirru.py` 与 `eirru_rig.py`。

遇到抬桥、飞跃、多个机位或定时显隐时，参考 `$ROOT/examples/agent/keyframes.py` 和建模 API 的「关键帧与切镜」。用 `eirru.track` 绑定盒子、车或实例，活动部件分成子实例，用 `parent` 和 `pivot` 安排联动。复杂轨迹可用 Python 计算，腾空时标记 `airborne`，升格时用 `motion_s`。用 `camera_key(..., cut=True)` 标记新镜头的第一帧。优先交付一份可编辑场景，核对 `cuts_s`、`trajectory.jsonl` 和切点前后的渲染帧。先运行 `"$BIN" --json capabilities` 确认有 `result.keyframes`，使用配套的 SDK 和 CLI。如果当前版本缺少此能力，按初始化指南获取最新版。

需要多镜头追车时，先在 `$ROOT/examples/canal-chase/` 找现成场景。`canal-run.json` 是 20 镜版，`undertow.json` 是 15 镜版。后者需要 `result.autorig.drive_fields` 包含 `bank_deg` 才能保留编排的侧倾。两者均可直接用 Eirru 渲染，分别用 `--frame 563`、`--frame 544` 查看飞跃。完整源码内有分镜对照和 Blender 源工程。

## 交给视频模型

先看 `capabilities` 的 `result.shots` 和 `result.detail`。支持时按以下顺序处理，完整例子见建模 API 的「镜头语义与独立分镜」。

1. 把用户明确要求的情节写成 `timeline.shots`。每镜用 `eirru.shot_cue(start_frame, intent, subjects=[...], events=[(frame, text)], highlight=True)`。镜头从 1 编号，所有输入帧从 0 开始按整片计数。首镜起点为 0，后续起点与实际切镜对齐。只在关键镜上设 `highlight=True`。
2. 先运行 `"$BIN" --json validate "$SCENE" --all-frames`。对照 `result.timeline.shots`、`prompt "$SCENE" --appearance "$LOOK" --shot 1` 和事件帧预览，逐项核对谁做了什么、结果是什么。事件文字不会自动生成几何和动作。按模型需求将风格要求交给 `--note`。
3. 需要独立成片时用 `"$BIN" --json animate "$SCENE" --appearance "$LOOK" --split-shots --out "$RUN/movie"`。读取 `manifest.json` 的 `shots`，按顺序配对每镜的 `reference.mp4`、首尾图和提示词。单镜事件已换算到镜内时间。无视频编码器时用 `--frames-only`。只需要一个镜头的文字时使用 `prompt --shot N`，无需渲染。

按任务交付可编辑输入和实际产物。优先给出无字幕的 `reference.mp4`，提示词单独附 `prompt-short.txt`。带解说文字的审片版仅按需另存，勿覆盖原片。资产和剧本可以直接随场景使用，用户需要复用时再单独入库。
