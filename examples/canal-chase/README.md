# 断桥追击 · 两套 30 秒白模预演

[先看两版的分镜与同机位对照](COMPARISON.md)。故事从逆行避让卡车开始，经过骑手回身、挡风玻璃中弹和司机侧避，最后摩托车飞越抬起的桥和游船，追车在断口前制停。两个版本各有自己的调度，均为 24 fps、720 帧、1920 × 960。

| 工程 | 适用场景 | 入口 |
| --- | --- | --- |
| Canal Run · 20 镜 | 改路线、设计切点、让车身自动侧倾 | [Eirru 场景](canal-run.json) · [Python 生成器](build.py) |
| Undertow · 15 镜 | 沿用 Blender 的摄影机、节奏和压弯曲线，在 Eirru 内修改人物或车辆 | [Eirru 场景](undertow.json) · [分镜表](blender/shots.csv) |
| Undertow · 15 镜源工程 | 编辑原始网格、材质、摄影机和烘焙的动作曲线 | [Blender 工程](blender/Undertow.blend) · [从空白重建](blender/undertow.py) |

## 直接用 Eirru 出片

两个 JSON 都包含完整场景，无需安装 Blender 或运行生成脚本。在仓库根目录执行下列命令。已完成[初始化](../../docs/init.md)时，可用回执中的 `result.skill.bin` 设置 `BIN` 并跳过前三行。检查 `capabilities`，确认有 `result.keyframes`，且 `result.autorig.drive_fields` 包含 `bank_deg`。

```sh
. ./scripts/env.sh
cargo build --release --locked --bin eirru
BIN=./target/release/eirru
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/chase.XXXXXX)
CASE=examples/canal-chase
for take in canal-run undertow; do
    "$BIN" --json validate "$CASE/$take.json" --all-frames > "$RUN/$take-validation.json"
done
```

没有图形设备时运行到这里即可。以下命令先看两版的过船画面，再导出无声 H.264。视频依赖带 libx264 的 FFmpeg 和 ffprobe，验收脚本使用 Python 3.10+ 标准库。

```sh
"$BIN" --json render "$CASE/canal-run.json" --appearance clay --frame 563 --out "$RUN/canal-run.png"
"$BIN" --json render "$CASE/undertow.json" --appearance clay --frame 544 --out "$RUN/undertow.png"
for take in canal-run undertow; do
    "$BIN" --json animate "$CASE/$take.json" --appearance clay --out "$RUN/$take" > "$RUN/$take-receipt.json"
    python3 -B "$CASE/check.py" "$RUN/$take"
done
```

成片分别在 `$RUN/canal-run/reference.mp4` 和 `$RUN/undertow/reference.mp4`。CLI 帧号从 0 开始，Blender 和分镜表从 1 开始。平时只修改其中一版时，`for` 循环里只保留所需的工程名即可。

## 按镜头交给视频模型

两版各自的镜头意图、主体与关键事件在 [cues.py](cues.py)。输入帧号使用整片时钟。对照上面的命令先定义 `BIN`、`CASE` 和 `RUN`，再用 1.1.0 或以上版本执行以下命令。

```sh
"$BIN" prompt "$CASE/undertow.json" --shot 6 --appearance director
"$BIN" --json animate "$CASE/undertow.json" --appearance director --split-shots \
    --out "$RUN/undertow-split" > "$RUN/undertow-split.json"
python3 -B "$CASE/check.py" "$RUN/undertow-split"
```

第 6 镜从全片第 246 帧开始。导出的 `shots/06/prompt.txt` 用镜内时钟，回身开火在 0.542 秒，玻璃中弹在 0.667 秒。第 7 镜独立描述司机的反应。第 12 镜聚焦运河飞跃。每镜的第一张和最后一张 PNG 都来自本镜，下一镜不会借用上一镜的画面。

改剧情时同时修改事件对应的动画和提示词。变更摄影机切点后，请按 `validate` 返回的 `timeline.shots` 校对起点。详细规则见[镜头语义与独立分镜](../../docs/agent-api.zh-CN.md#镜头语义与独立分镜)。

## 自动骨骼怎样跟随车辆

脚本给两辆主车写入行驶路线，保留逐帧编排的摄影机和剪辑节奏。Eirru 在采样时求解两套骨架，每套包含 6 个车辆部件和 15 个人体部件。摩托车的前叉、后摇臂随轮轴运动，车架和乘员随悬挂起伏。车把或方向盘转动时带动手掌，手臂和腿由引擎求解。右手从车把移向目标时，道具仍跟着手掌。飞越运河时，`motion_s` 记录动作时间，轮速与悬挂按实际运动进度推进。

## 编辑 20 镜版

在源码目录运行 `PYTHONPATH=sdk/python python3 -B "$CASE/build.py" "$RUN/revised.json"` 生成新场景。若只想试构图，可在末尾加 `--width 768`。

| 要改的内容 | 文件与入口 |
| --- | --- |
| 车辆的路线、刹停、起飞速度、升格区间 | [motion.py](motion.py) 的 `bike_pose`、`car_pose`、`physical`。最后一个函数将播放时间映射为动作时间，所有运动共用。 |
| 各镜头起点、机位、焦距和晃动 | [shots.py](shots.py) 的 `cuts` 和 `shot`。分镜表从 1 计数，生成 JSON 时转换为零基帧号。 |
| 车流与街景、桥面和游船 | [avenue.py](avenue.py)、[canal.py](canal.py)。车流由固定随机种子和预留的主角路线生成。 |
| 骑手与司机动作 | [rider.py](rider.py) 的 `controls()`、头盔、道具与定时显隐。[pursuit.py](pursuit.py) 的司机侧避和随车移动的玻璃裂纹。 |
| 基本形状和坐标转换 | [shapes.py](shapes.py) 与 [motion.py](motion.py)。示例用“右、前、高”与弧度编排，再转换为 Eirru 的 `[X, Y, Z]`、Y 向上、−Z 行进和度数。 |

[check.py](check.py) 读取解码验证结果和逐帧轨迹，核对全部机位、切镜、闪光、弹痕和关键动作的相对位置。同时从 `poses.jsonl` 和 `trajectory.jsonl` 复核两套骨架的关节位置、骨长、握把、脚踏、轮轴与落地回弹。它验证这段调度，修改故事或时点后需同步更新预期。轨迹来自编写的运动函数，未做通用刚体碰撞模拟。想看更小的入门例子，可先读 [6 秒双车自动骨骼](../agent/autorig.py)、[自动骨骼 API](../../docs/agent-api.zh-CN.md#车辆与骑手自动骨骼)、[3 秒升桥](../agent/keyframes.py) 和[关键帧 API](../../docs/agent-api.zh-CN.md#关键帧与切镜)。

## 编辑 15 镜版

直接打开 [Undertow.blend](blender/Undertow.blend) 可拖动时间线查看 15 台相机和分件动画。原工程中的四肢姿态已经烘焙为物体关键帧。在 Eirru 里，车和乘员可以随路径、座位和握把重新求解。仅修改 Eirru 版本时可直接调整 `undertow.json` 的 `timeline.rigs`，例如删除摩托路径上所有的 `bank_deg` 便能恢复按路线自动压弯。

以下命令使用 Blender 5.3 的后台模式。脚本从 PATH 或 macOS 的标准安装位置找 Blender，也可设置 `BLENDER` 指向可执行文件。每条命令都需要一个尚不存在的输出目录。

```sh
# 从随附的源工程重新提取调度，生成 $RUN/extract/undertow.json
"$CASE/blender/render.sh" "$RUN/extract" --no-video

# 从空白开始搭建，同时输出 Undertow.blend、undertow.json、frames/ 和 Undertow.mp4
"$CASE/blender/render.sh" "$RUN/rebuilt" --build
```

去掉 `--build` 会直接使用随附的源工程。加上 `--no-video` 可跳过 PNG 序列和视频编码。完整渲染还需 FFmpeg，可用 `FFMPEG` 指定其路径。

[export.py](blender/export.py) 按帧读取机位、垂直视场角、相机切换、主车运动、桥面和船的位置。它用场景内的 `motion_seconds` 区分播放与动作时间，从头盔、手套和躯干提取动作提示。[scenery.py](blender/scenery.py) 用 Eirru 几何体搭建对应的街区、桥梁和船。远处车流每三帧采样。车与人物共用 20 镜版的分件白模。导出器依赖本工程的对象名、事件标记与 720 帧时间线，暂不支持任意 Blender 工程或蒙皮网格。

修改 Blender 副本后，可将文件另存到新目录，再执行下方命令。保留原有对象名和标记，并将路径替换为自己的副本。

```sh
blender -b --factory-startup --disable-autoexec "$RUN/rebuilt/Undertow.blend" \
    --python-exit-code 1 --python "$CASE/blender/export.py" -- "$RUN/revised-15.json"
```
