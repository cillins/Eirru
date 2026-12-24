---
name: eirru-model
description: 初始化 Eirru 建模环境，用 Python 和 CLI 搭建或修改三维白模场景，安排人物走位和机位，导出 PNG 或供视频生成参考的预演片。适用于 Eirru 建模、白模分镜、空间调度和运镜检查。
---

# Eirru 建模

用 Python 表达尺寸、重复结构和空间关系，一次写出完整场景 JSON，交给本地 `eirru` CLI 校验和渲染。只有几个物体时直接改 JSON 即可。按用户要求选择静帧或动画。

## 一句话初始化

收到「帮我初始化 Eirru」时，定位本文件所在目录，运行同目录的 `init.py`，用返回的 JSON 确认结果。无需把 Skill 复制到隐藏目录。

- 仓库和完整发行包从根目录执行 `python3 skills/init.py`。
- 独立便携包从 `eirru-model/` 执行 `python3 init.py`。
- 在其他工作区中可用脚本的绝对路径。每次输出在当前工作区的 `out/init.*/`。

需要 Python 3.10+。脚本优先使用随包 CLI，源码版用 Rust stable 和 Cargo 构建。成功时检查 `ok`、`frames` 和 `warnings`，打开 `preview` 路径，给用户看预览图并附上可编辑的 `scene`。示例为 96 帧。无图形设备可加 `--no-preview` 完成 CPU 校验，说明未出图。失败时读取 `error` 和标准错误，修正具体问题。

## 定位工具

已有可用环境时直接建模。把回执中的 `root`、`bin` 分别作为 `ROOT` 和 `BIN`。也可将 `SKILL_DIR` 设为本文件所在目录，按下面的方式定位程序。

```sh
ROOT=$(cd "${SKILL_DIR:?请指定 SKILL.md 所在目录}" && pwd -P)
if [ ! -f "$ROOT/docs/agent-api.zh-CN.md" ]; then ROOT=$(dirname "$ROOT"); fi
BIN="$ROOT/bin/eirru"
if [ ! -x "$BIN" ]; then BIN="$ROOT/target/release/eirru"; fi
"$BIN" --version
```

自定义构建目录优先使用初始化回执的 `bin`。字段、回执与故障处理见 `$ROOT/docs/agent-api.zh-CN.md`。

## 搭景与检查

1. 在工作区复制可改写的模板。以下两条路径任选其一。`colonnade.py` 会读取旁边的 `scene.json`。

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

3. 对新文件执行下列命令。读取回执的 `ok` 和 `result`，失败时按 `error.path` 修正生成器。查看实际 PNG 确认构图、接地和遮挡，`in_frame` 只检查头脚投影。

```sh
"$BIN" --json validate "$SCENE"
"$BIN" --json render "$SCENE" --appearance director --out "$RUN/preview.png"
```

动画用 `validate "$SCENE" --all-frames`，读 `result.review.warnings`。用 `render --frame N` 看关键帧，需成片再运行 `animate "$SCENE" --out "$RUN/movie"`。视频需要 FFmpeg 与 ffprobe。无图形设备时交付可编辑场景与 CPU 校验结果，注明未出图。

默认导演白模用球头和柱身表示走位，检查四肢可选 `--appearance action`。需要看自定义灰度用 `clay`。外观参数在命令行，场景 `output.pass` 始终填 `clay`。

遇到摩托车骑手或汽车司机时，先检查 `"$BIN" --json capabilities` 的 `result.autorig`。有此能力时从 `$ROOT/examples/agent/autorig.py` 和建模 API 的「车辆与骑手自动骨骼」开始。用 `eirru.autorig` 加车和乘员，给 `drive_key` 路线，用少量 `rider_key` 控制回头、侧避和松开握把。道具用 `parent=ids["palm_r"]` 等绑定，空车用 `height_m=None`。检查 `result.poses.rigs`、`result.review.warnings`，手脚超出可达范围时先调座位、握把或目标点。保留配套的 `eirru.py` 与 `eirru_rig.py`。

遇到抬桥、飞跃、多个机位或定时显隐时，参考 `$ROOT/examples/agent/keyframes.py` 和建模 API 的「关键帧与切镜」。用 `eirru.track` 绑定盒子、车或实例，活动部件分成子实例，用 `parent` 和 `pivot` 安排联动。复杂轨迹可用 Python 计算，腾空时标记 `airborne`，升格时用 `motion_s`。用 `camera_key(..., cut=True)` 标记新镜头的第一帧。优先交付一份可编辑场景，核对 `cuts_s`、`trajectory.jsonl` 和切点前后的渲染帧。先运行 `"$BIN" --json capabilities` 确认有 `result.keyframes`，使用配套的 SDK 和 CLI。已发布的 1.0.0 包尚未包含此功能。

需要多镜头追车时，先在 `$ROOT/examples/canal-chase/` 找现成场景。`canal-run.json` 是 20 镜版，`undertow.json` 是 15 镜版。后者需要 `result.autorig.drive_fields` 包含 `bank_deg` 才能保留编排的侧倾。两者均可直接用 Eirru 渲染，分别用 `--frame 563`、`--frame 544` 查看飞跃。完整源码内有分镜对照和 Blender 源工程。

按任务交付可编辑输入和实际产物。给视频模型的参考片用 `reference.mp4`，需要文字时附 `prompt-short.txt`。资产和剧本可以直接随场景使用，用户需要复用时再单独入库。
