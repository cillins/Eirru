# 用一份 JSON 编排多场景成片

从 Eirru 2.0.0 起，`eirru compose` 按 `shots` 的顺序取景，把不同场景放到同一条时间线上。它能直接读建模步骤、布局意图、静态场景和动画。运行时无需 Python、Blender 或在线服务。只做一份动画内的机位切换，仍可用 `animate` 和 `timeline.camera.keys`。

**视频生成参考默认用硬切。** 省略 `shots[].transition`，每一帧只取一个镜头，保留各镜的完整时长。要逐镜生成，加 `--split-shots` 导出独立视频和提示词。只有指定镜头需要叠化或淡黑时，才[手动开启转场](#手动开启叠化和淡黑)。

## 先试 13 秒的车站短片

在 Eirru 根目录运行。先查 `capabilities`，确认 `result.composition.native=true` 和 `result.composition.default_transition="cut"`。本地源码构建用 `cargo build --release --locked --bins`。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
PLAN=examples/agent/arrival.compose.json
"$BIN" --json compose "$PLAN" --dry-run
mkdir -p out
RUN=$(mktemp -d ./out/arrival.XXXXXX)
```

[默认编排](../examples/agent/arrival.compose.json)引用[跨河车站](../examples/agent/river-station.model.json)、[移门](../examples/agent/sliding-doors.model.json)和[候车厅](../examples/agent/station-hall.model.json)。第 5 镜复用第 1 镜的车站场景，选取源动画的第 3 镜并跳过开头 1.25 秒。六个镜头按顺序播放，24 fps 下共 312 帧，`overlap_frames` 为 0。

| 成片镜头 | 画面 | 成片帧范围，含起点不含终点 | 切点前后预览帧 |
| --- | --- | --- | --- |
| 1 | 河岸上方推进 | 0–72 | 开场 |
| 2 | 移门打开 | 72–120 | 71、72 |
| 3 | 门内反打 | 120–168 | 119、120 |
| 4 | 站厅窗外列车驶过 | 168–204 | 167、168 |
| 5 | 渡船穿桥 | 204–252 | 203、204 |
| 6 | 拉远看列车和渡船 | 252–312 | 251、252 |

## 检查成片里的主体出画

在源动画 `timeline.shots[].subjects` 标出要看全的物体或实例。`compose --dry-run` 按实际取段、速度、外观和输出画幅检查，读取 `result.framing_warnings`。`shot` 是从 1 开始的编排镜号，`worst_frame` 是从 0 开始的成片帧号。静态源没有动画主体标注。转场重叠时两路源画面分别检查，混合权重不参与几何判定。

如果出现 `PARTIAL_OUT_OF_FRAME`，查看 `part`、`edges` 和 `overflow_px`。把 `worst_frame` 传给 `compose --frame` 复核，单帧回执仅列出当帧告警。例如车站第 4 镜让列车横穿站厅窗外，车身超出左右边缘符合镜头意图。若要求看全主体，调整源机位或画幅后再试算。告警不会阻止导出，成片 `manifest.json` 也包含 `framing_warnings`。

## 单帧预览转场

成片帧号从 0 开始。用 `compose PLAN --dry-run` 查看建议帧号，或从 JSON 回执的 `result.shots[].transition.preview_frames` 取值。确认 `capabilities` 返回 `result.composition.preview.flag="--frame"` 后，每条命令可以直接取一张无叠字 PNG。

```sh
"$BIN" --json compose "$PLAN" --frame 71 --out "$RUN/before-cut.png"
"$BIN" --json compose "$PLAN" --frame 72 --out "$RUN/after-cut.png"
```

| 第 71 帧 · 车站外景末帧 | 第 72 帧 · 移门镜头首帧 |
| --- | --- |
| ![车站](../examples/agent/arrival-cut-71.png) | ![移门前的旅客](../examples/agent/arrival-cut-72.png) |

硬切后第 1 帧只包含新镜头。上例中第 72 帧的 `result.transition.type` 为 `cut`，`result.shots` 只有第 2 镜，`local_frame` 为 0。普通帧的 `transition` 为 `null`。预览包含实际运镜和调速，与 `--keep-frames` 保存的同帧 PNG 一致。需要图形适配器，无需先导出成片，也无需 FFmpeg 或 ffprobe。

## 导出整片

```sh
"$BIN" --json compose "$PLAN" --out "$RUN/film" --split-shots
```

打开 `$RUN/film/reference.mp4` 看整片。逐镜做视频生成时，取 `shots/01/reference.mp4` 和同目录的 `prompt.txt`，依次处理其余镜头。独立分镜始终保留完整头尾。`$RUN/film/composition.json` 已包含所有场景数据，可单独移动、修改和重放。

## 从零开始的单文件示例

将下面的完整 JSON 保存为 `pair.compose.json`。第一镜看拱门，第二镜切到一组台阶。两镜各 2 秒，硬切成片共 4 秒。也可以把 `gate` 和 `stairs` 的值分别改成文件名。

```json
{
  "schema": "eirru.compose/1",
  "fps": 24,
  "output": {"width": 960, "height": 540},
  "scenes": {
    "gate": {
      "schema": "eirru.model/1",
      "steps": [
        {"id":"hole","op":"opening","shape":"arch","width":1.8,"height":2.4},
        {"id":"wall","op":"extrude","outline":[5,3],"depth":0.3,"openings":{"$ref":"hole"}},
        {"id":"gate","op":"scene","items":[{"$ref":"wall"}]}
      ]
    },
    "stairs": {
      "schema": "eirru.model/1",
      "steps": [
        {"id":"step","op":"box","size":[2,0.18,0.4],"center":[0,0.09,0]},
        {"id":"flight","op":"array_along","template":{"$ref":"step"},"path":[[0,0,1],[0,0.9,-1]],"count":6},
        {"id":"stairs","op":"scene","items":[{"$ref":"flight"}]}
      ]
    }
  },
  "shots": [
    {"scene":"gate","duration_s":2,"intent":"正面看向拱门。"},
    {"scene":"stairs","duration_s":2,"intent":"看向门后的台阶。"}
  ]
}
```

```sh
"$BIN" compose pair.compose.json --frame 48 --out "$RUN/pair-cut.png"
"$BIN" compose pair.compose.json --out "$RUN/pair"
```

## 手动开启叠化和淡黑

在**进入的镜头**上指定 `transition`，无需额外开关。未写的切点继续硬切。下面节选了[手动转场示例](../examples/agent/arrival-transitions.compose.json)中第 2 和第 5 镜的字段。

```json
{"id":"opening","scene":"entrance","shot":1,"transition":{"type":"dissolve","duration_s":0.5}}
```

```json
{"id":"ferry","scene":"station","shot":3,"in_s":1.25,"duration_s":2,"transition":{"type":"fade_black","duration_s":0.5}}
```

这份示例保留同样的机位和镜头长度。两处转场各重叠 12 帧，成片时长为 `(312 − 12 − 12) ÷ 24 = 12` 秒。改动转场后需重新试算，后面镜头的起点会随之变化。

```sh
FX=examples/agent/arrival-transitions.compose.json
"$BIN" --json compose "$FX" --dry-run
"$BIN" --json compose "$FX" --frame 65 --out "$RUN/dissolve.png"
"$BIN" compose "$FX" --frame 189 --out "$RUN/fade-in.png"
"$BIN" compose "$FX" --out "$RUN/director"
```

| 效果 | 手动版预览帧号 | 预期画面 |
| --- | --- | --- |
| 叠化 | 62、65、69 | [第 65 帧](../examples/agent/arrival-dissolve.png)混合车站第 65 帧与移门第 5 帧，权重分别为 7/13 和 6/13 |
| 硬切 | 107、108 | 门外视角切换到门内反打 |
| 淡黑 | 182、185、189 | 站厅半暗、全黑、渡船半亮。185 和 186 都是纯黑帧 |

加 `--json` 后读取 `result.path`、`frame`、`time_s` 和 `shots`。重叠期间 `shots` 按先出后入排列，包含编排镜号 `index`、镜内帧号 `local_frame` 和实际采样的源动画时间 `source_time_s`。静态场景的源时间为 `null`。`transition.weights` 给出前镜、后镜和黑色的权重 `outgoing`、`incoming`、`black`。

### 已有转场的编排如何导出硬切版

加 `--cuts-only` 即可忽略已写的叠化和淡黑，原文件保持不变。试算、预览、成片都要使用相同的参数。此时第一个切点回到第 72 帧，整片恢复为 13 秒。导出的 `composition.json` 保存实际采用的硬切，重放它时无需再加参数。

```sh
"$BIN" compose "$FX" --cuts-only --dry-run
"$BIN" compose "$FX" --cuts-only --frame 72 --out "$RUN/clean-cut.png"
"$BIN" compose "$FX" --cuts-only --out "$RUN/clean"
```

## 编排字段

- `schema` 固定为 `eirru.compose/1`。`scenes` 是场景名到 JSON 对象或文件名的映射，支持 `eirru.model/1`、`director.intent/0.3`、`director.scene/*` 和 `director.animation/*` 的已支持版本。项目可引用具体版本的 `rev-000001/scene.json`。文件路径相对于编排文件。用 `compose -` 从标准输入读取时，相对于当前工作目录。
- `fps` 默认 24，取 1–120 的整数。`output` 省略时沿用第一镜的宽高。指定新尺寸时会用统一的画幅重新渲染三维画面，比例变化会影响视野。MP4 的宽高须为偶数。
- `appearance` 默认 `director`。可用 `--appearance` 覆盖全片，实际档位会写回导出的编排文件。
- `shots` 数组顺序就是剪辑顺序。场景只加载一次，同一场景可以多次入镜。每条记录独立选择源时间，相邻镜头不会自动接续走位。

| 镜头字段 | 含义 |
| --- | --- |
| `scene` | 必填，引用 `scenes` 的键。 |
| `id` | 可选的唯一镜头名，省略时依次生成 `shot_01`、`shot_02`。 |
| `shot` | 动画中的源镜头号，从 1 开始。省略时以整段动画为取材范围，保留其中的切镜。 |
| `in_s` | 在所选范围内跳过的秒数，默认 0。 |
| `duration_s` | 本镜在成片中的播放秒数，包含前后转场所占的帧。显式时长乘以 `fps` 必须得到整数。静态场景默认保持 2 秒，动画默认播放剩余部分。 |
| `speed` | 每秒成片经过的源动画秒数，默认 1，必须为正。`0.5` 是半速，`2` 是两倍速。取材超过源范围会报错。 |
| `transition` | 可选，省略即硬切，等同 `{"type":"cut"}`。只在需要的进入镜头上指定。叠化用 `{"type":"dissolve","duration_s":0.5}`，淡出至黑再淡入用 `{"type":"fade_black","duration_s":0.5}`。 |
| `intent` | 写入镜头提示词的拍摄意图。省略时优先采用所选源镜头的意图，其次用场景名。运动和机位由场景动画驱动，画面不叠字。 |

第一镜从第 0 帧开始。后续每镜的起点等于上一镜终点减去本镜进入转场的帧数。转场时长须落在整帧上，每镜至少保留 1 帧独立画面。淡黑包含 1 个纯黑帧，偶数长度时中间有 2 个纯黑帧。

`in_s` 按源帧率对齐，镜头和转场的 `duration_s` 按成片帧率对齐。与正整数帧时刻相差不超过 0.5 微秒时，允许秒数的小数舍入。例如在 24 fps 下，`0.208333` 秒等于 5 帧。超过容差的非整帧时长仍报错，分帧入点可保留。

不同帧率的源动画按成片时间重新采样。第 `k` 帧对应源时间为 `源镜起点 + in_s + k × speed / fps`，其中 `k` 从本镜的 0 开始。未指定播放时长且余量不足一整帧时，保留末次有效采样。静态场景只支持定格，若需推拉或跟拍，可在建模步骤的 `scene.timeline` 里写入摄影机关键帧。

## 输出与检查

| 选项 | 行为 |
| --- | --- |
| `--dry-run` 或 `--check` | 只读检查，返回每镜来源、起止帧、转场帧数、整片时长和主体出画告警。无需 GPU 或编码器，不写文件。 |
| `--frame N --out IMAGE.png` | 仅输出一张无叠字 PNG。支持 `--appearance`，图片路径必须是新文件。与 `--dry-run`、`--split-shots`、`--keep-frames`、`--frames-only` 互斥。 |
| `--cuts-only` | 所有编排镜头都用硬切。可与试算、单帧预览或成片导出搭配。 |
| `--out DIR` | 使用新目录或空目录。导出 MP4 需图形适配器、支持 libx264 的 FFmpeg 和 ffprobe。完成解码校验后发布整套文件。 |
| `--split-shots` | 在整片之外，将每个编排镜头另存到 `shots/01/` 等目录，保留各自的原始头尾，不混入相邻镜头。 |
| `--keep-frames` | 视频之外保存 `frames/frame_000000.png` 等无损帧。 |
| `--frames-only` | 只渲染 PNG 序列和配套数据，无需 FFmpeg 和 ffprobe。与 `--keep-frames` 互斥。 |

从 `manifest.json` 读取成片的 `frame_count`、`duration_s`、`shots` 和 `paths`。视频的实际解码信息在 `encoding.probe`。首尾图保存在 `first.png`、`last.png`。`prompt.txt` 按成片时间列出每镜意图与转场。`composition.json` 可单独重放。

遇到 `FRAME_OUT_OF_RANGE` 时，成片帧号应在 0 到 `frame_count − 1` 之间。遇到 `TIME_OUT_OF_RANGE` 时检查源镜头号、入点、时长和速度。`INVALID_TRANSITION` 表示第一镜设置了重叠转场，或相邻转场占用了整镜。`--json` 的错误回执通过 `error.path` 指向具体字段。编排最多 64 个场景、256 镜、7200 帧，整片最多 40 亿像素。编排文件及展开为自包含 JSON 后的紧凑数据各限 8 MiB。
