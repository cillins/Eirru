---
name: eirru-model
description: 用 Eirru CLI 创建和修改三维白模，单步试造型、用 .model.json 批量搭景、保持机位局部改动，校验并导出静帧或多镜头视频参考，用 compose 编排多场景，默认硬切成片。也用于按要求初始化 Eirru。
---

# Eirru CLI 建模

由 Agent 理解用户的自然语言，提取主体、尺寸、空间关系和动作，再生成结构化输入。`build`、`edit` 使用 `--intent FILE` 读取布局，`build --intent FILE --dry-run` 可先试算。默认用 `model` 试部件，用 `model batch` 保存整场建模步骤。用户提供了工程就先读工程，局部改动保留其他物体、机位和时间。

## 选择入口

- **只初始化**时直接执行下方「初始化」，跳过精度选择。已有能用的 CLI，建模时直接复用。
- **新建或修改模型**时，在用户工作目录运行命令。优先把 `EIRRU_ROOT`、`EIRRU_BIN` 设为初始化时记录的 `root`、`bin`。没有记录时，把 `SKILL_DIR` 设为本文件所在目录的绝对路径。在 Eirru 根目录可以直接运行。
- **只校验或导出**已有的 `director.scene/*` 或 `director.animation/*` 时直接用 `validate`、`render`、`animate`。已有 `.model.json` 先生成场景。需要按语义对象管理历史时用 `build --intent FILE --out DIR` 创建 `director.intent/0.3` 项目。已有项目先 `query DIR --full`，按稳定 ID 用 `patch DIR FILE` 局部修改，或保留 `id` 和 `shot.camera` 后用 `edit DIR --intent FILE` 替换完整意图。`--note` 只补充视频提示词。

```sh
ROOT=$(cd "${EIRRU_ROOT:-${SKILL_DIR:-.}}" && pwd -P)
if [ -f "$ROOT/SKILL.md" ] && [ -f "$ROOT/../Cargo.toml" ] && [ ! -f "$ROOT/bin/eirru" ]; then
  ROOT=$(dirname "$ROOT")
fi
BIN=${EIRRU_BIN:-"$ROOT/bin/eirru"}
if [ -z "${EIRRU_BIN:-}" ] && [ ! -x "$BIN" ]; then
  if [ -f "$ROOT/Cargo.toml" ]; then BIN="$ROOT/target/release/eirru"
  else BIN=eirru; fi
fi
"$BIN" --json capabilities
```

读 `result.modeling.cli`。`native=true` 时，按 `operations`、`helpers` 和 `examples` 选择本机支持的操作与示例。`guide` 是相对 `ROOT` 的用法文档。**建模和校验不需要 Python 或 GPU**。缺少此字段时检查是否用错程序。源码尚未构建时按下方方法初始化当前仓库。用户固定了版本就遵守版本限制，只用它声明的能力。仅有独立 CLI 时可直接用下方的内联示例。

## 决定要看清什么

只在用户尚未说明、不同选择会改变几何或动作时问一次，结合具体主体给出选项。例如「追车镜头建议先看车距和机位。你还需要看清骑手松开握把的动作，还是车身和街道的结构？」用户已指定重点、要求直接做或说「你定」时直接开工。局部修改沿用已有精度。

- 看位置、走位、遮挡或节奏，选 `director`。以球头柱身表示人物，用一个已知尺寸定比例，先留通道和运动空间。服装、材质和光线可写入提示词。
- 看抓握、对打或重心变化，选 `action`，给需要表达动作的主体补关节或绑定。看建筑构件与道具细节，选 `clay`。几何的 `detail` 可用 `core`、`action`、`decor`。需要检查剪影、体块或骨架时可用 `minimal`、`structure`、`pose`。
- `output.pass` 填 `clay`，用 `--appearance` 选择实际外观。预览、提示词和成片沿用同一档。切换外观不会生成缺少的部件和动作。

## 从一个部件搭到整个场景

按需查 `"$BIN" --json model list 操作名`，读 `required`、`optional`、`parameters`、`returns` 和 `example`。单步标志用 `--yaw-deg`，批量字段用 `yaw_deg`。米、角度、Y 向上、XZ 地面，局部 +Z 朝前。先量尺寸再扩展。

```sh
"$BIN" --json model list round-box
"$BIN" model round-box --size 0.6,0.1,0.55 --radius 0.04 | "$BIN" model bounds --obj -
```

管道上游用原始 JSON，`-` 表示标准输入，`@文件` 读取 JSON。`--args` 可传整组参数。加 `--json` 时检查退出码和 `ok`，未写文件取 `result.value`，写文件取 `result.path`。`--out` 选新路径，防止覆盖上一版。

要改现成场景，参考 `$ROOT/docs/cli-modeling.zh-CN.md`，从 `$ROOT/examples/agent/` 复制最近的 `.model.json` 到工作区。只读相关例子。要从零开始，可把下面的小批次替换成用户的设计。

```sh
mkdir -p out
RUN=$(mktemp -d ./out/model.XXXXXX)
cat > "$RUN/plan.model.json" <<'JSON'
{
  "schema": "eirru.model/1",
  "steps": [
    {"id":"door","op":"opening","shape":"arch","width":1.8,"height":2.4},
    {"id":"wall","op":"extrude","outline":[5,3],"depth":0.25,"openings":{"$ref":"door"}},
    {"id":"gate","op":"scene","items":[{"$ref":"wall"}]}
  ]
}
JSON
SCENE="$RUN/scene.json"
"$BIN" --json model batch "$RUN/plan.model.json" --out "$SCENE"
"$BIN" --json validate "$SCENE"
```

| 用户想要的效果 | 怎样组合 | 可改示例 |
| --- | --- | --- |
| 门两侧各一把椅子，只移动右椅 | 用 `box`、`round_box`、`rod` 做局部部件，`asset` 组合，`instance` 分开放置。固定 `scene.camera`，只改 `right_chair.at` | `two-chairs` |
| 有门洞的墙、曲线步道、成排路灯 | `opening` → `extrude` 开真洞。共用 `curve` 路径，`offset` 取边线，`sweep` 铺路，`array_along` 排灯 | `arcade` |
| 候车厅中间留过道 | `array_grid` 排一侧，`align` 贴边，`transform` 转到另一侧，`bounds` 量净宽，`bend` 弯顶梁 | `lounge` |
| 柱廊、穹顶和树群 | `bevel` 切柱脚，`taper` 收柱身，`array_radial` 布柱，`sweep_closed` 闭合环梁，`scatter` 固定种子 | `rotunda` |
| 门扇分开、人物穿过、切机位 | 移动部件各自做成实例。`scene.timeline.clips` 驱动实例和人物，`camera.keys` 切镜 | `sliding-doors` |
| 跨河车站、列车和渡船 | `loft` 做变截面车头，`revolve` 生成站钟外圈，`mirror` 补齐船舷。用 `place_on` 让物件落在支撑面 | `river-station`，贴面另见 `arcade` |

### 组装与局部修改

1. 每步用唯一 `id`。`{"$ref":"wall"}` 复用前一步，`{"$ref":"extent/size/0"}` 取宽度，`{"$ref":"ring","pluck":"at"}` 取一列坐标。先做局部形变，再实例化。阵列省略 `template` 只返回位姿。变换返回副本，同时保留原件时用 `prefix` 区分 ID。
2. 默认取最后一步。`scene.items` 只放要看见的实体。单个部件可用 `--as asset` 或 `--as scene`。默认相机会按范围重算，锁机位时写明 `camera`。人物用 `{"id":"actor","kind":"mannequin","feet":[0,0,0],"height":1.75,"forward":[1,0,0]}`。
3. 修改源步骤后输出新场景。把用户说的左右换算到当前相机方向，20 厘米写成 0.2 米。比较前后 `camera`、实例 `at` 和相关物体边界。只改一个实例就保留共享资产。若只有展开场景，保留它的协议和未改字段直接修改副本。
4. 出错按 `error.path` 定位，例如 `steps[2].obj.$ref` 指第 3 步。检查拼写、引用顺序和输入类型，修正后重跑。检查中间值可临时在最外层用 `"output":{"$ref":"wall"}` 选取结果。全部步骤仍会执行。

## 多场景与剪辑

用户要多场景成片、重排原镜头、调速取段或转场时，先查 `capabilities` 的 `result.composition.native`。为 `true` 时用 `compose`，读 `$ROOT/docs/compose.zh-CN.md` 和 `$ROOT/examples/agent/arrival.compose.json`。单场景内只切机位仍可直接用 `animate`。

1. 写 `eirru.compose/1`。`scenes` 取可复用的名字，值为场景、动画、建模步骤或布局意图，也可以用相对编排文件的路径。把示例复制到其他目录时同步处理相对路径。
2. 按播放顺序写 `shots`。`scene` 选场景，`shot` 从 1 开始，`in_s` 相对于所选镜头，`duration_s` 为成片中的播放时长。让同一角色跨场景沿用 ID。
3. 视频生成参考默认硬切，省略 `transition`。只有用户明确要求时，才在进入镜头上指定 `{"type":"dissolve","duration_s":0.5}` 或 `{"type":"fade_black","duration_s":0.5}`。复用含特效的编排做硬切版时，确认 `result.composition.options` 含 `--cuts-only`，在试算、预览和导出时都加这个参数。
4. 用 `"$BIN" --json compose film.json --dry-run` 核对切点和总时长。读 `result.framing_warnings`，用成片 `worst_frame` 复核意外出画。全硬切时 `result.overlap_frames` 为 0。需要预览且 `result.composition.preview.flag` 为 `--frame` 时，从 `result.shots[].transition.preview_frames` 选成片帧号。车站示例用 `"$BIN" --json compose "$ROOT/examples/agent/arrival.compose.json" --frame 72 --out "$RUN/after-cut.png"`，对照 71 帧看切点。只要求单帧时直接交付该 PNG。
5. 用 `"$BIN" --json compose film.json --out "$RUN/film"` 一次成片。逐镜生成时加 `--split-shots`，使用 `shots/01/reference.mp4` 和同目录的 `prompt.txt`，其他分镜依此类推。整片为 `reference.mp4`，`composition.json` 可独立重放。

## 检查与交付

静帧先检查 `result.object_count`、`instances` 及人物 `projections`。有图形设备时，按实际机位查看 PNG 的轮廓、间隙和遮挡。`in_frame` 只表示投影入画。无图形设备时可交付源步骤、场景与 CPU 校验结论，说明未出图。

```sh
LOOK=${LOOK:-director}
"$BIN" --json render "$SCENE" --appearance "$LOOK" --out "$RUN/preview.png"
```

- 动画先定 `timeline.shots[].start_frame`。新机位在 `timeline.camera.keys` 标 `cut:true`，`time_s` 用帧号除以帧率，保留完整精度或至少 6 位小数。帧从 0 起，`prompt --shot N` 从第 1 镜起。运动要有实际轨迹。
- 每镜把需要看全的主体 ID 放入 `subjects`。先用 `validate "$SCENE" --all-frames` 读 `result.review.warnings`。若 `capabilities` 含 `result.framing`，校验时加与导出一致的 `--appearance "$LOOK"`，同时检查 `result.review.framing_warnings`。用 `render --frame N` 看起止、关键动作、切点两侧和出画最严重的 `worst_frame`。出现 `PARTIAL_OUT_OF_FRAME` 时按 `part` 和 `edges` 复核。保留有意的特写和进出画，意外截断时只调整受影响的机位并复检。
- 需要视频时运行 `"$BIN" --json animate "$SCENE" --appearance "$LOOK" --out "$RUN/movie"`。编码用 FFmpeg 和 ffprobe，缺少时可用 `--frames-only`。分镜独立交付加 `--split-shots`，按 `manifest.json` 的 `shots` 配对。主片用无字幕的 `reference.mp4`，提示词单独放在 `prompt-short.txt`。
- 按用户要求交付可编辑的 `.model.json`、展开场景和所需预览。不要把演示场景当成用户成品。只有用户需要复用时再单独入库。

## 需要更多控制时

查 `$ROOT/docs/agent-api.zh-CN.md` 的字段与限制、`$ROOT/docs/modeling.zh-CN.md` 的尺寸与构图。多镜头、关键帧和车辆骨骼均可直接使用 JSON。缺少 Python 时，继续用 CLI 和 JSON，不要为建模示例自动安装解释器。以下 `.py` 文件可直接阅读，只有选择运行生成器时才需要同版的 `sdk/python`。

- 旋转关节、定时显隐和升格参考 `examples/agent/keyframes.py`。用 `parent`、`pivot` 处理联动，`airborne` 表示腾空，`motion_s` 控制升格。
- 骑手与司机参考 `examples/agent/autorig.py`。`drive_key` 定路线，`rider_key` 定回头、侧避和松手，道具可绑定 `palm_r`。检查 `result.poses.rigs` 和手脚接触。多镜头追车可参考 `examples/canal-chase/canal-run.json` 或 `undertow.json`。后者需要 `autorig.drive_fields` 支持 `bank_deg`。

## 初始化

**不要为初始化检查、下载或安装 Python，不运行旧包的初始化脚本。** 默认用 CPU，无需图形设备、FFmpeg 或额外安装技能。仅在用户明确要求预览时渲染。 即使旧包或标签文档中有其他初始化命令，也只按当前 README 操作。

1. 要最新正式版时，按 [README 的初始化指南](https://github.com/cillins/Eirru#agent-初始化指南)匹配系统和架构，复用已校验的同版环境，或验证同一发布的 ZIP 和 SHA-256 后解压。没有适配构建时取对应标签的源码。构建源码时在仓库根目录执行 `. ./scripts/env.sh` 和 `cargo build --release --locked --bin eirru`。
2. 使用所选根目录和程序的绝对路径 `ROOT`、`BIN`，在用户项目目录运行 `"$BIN" --json capabilities`。确认 `result.modeling.cli.native=true`。所有 CLI 调用都要检查退出码为 0、`ok=true` 且版本符合要求。
3. 若 `result.initialization.native=true`，运行 `"$BIN" --json init --root "$ROOT"`。检查 `result.frames=96`，`result.warnings` 和 `result.framing_warnings` 为空数组。保存 `result.root`、`result.bin`、`result.guide`。需要预览时可加 `--preview`。
4. 仅当缺少该能力时（如 v2.0.0 发布包），按 README 新建 `out/init.*/` 作为 `RUN`。依次运行 `"$BIN" --json model batch "$ROOT/examples/agent/sliding-doors.model.json" --out "$RUN/shot.json"` 和 `"$BIN" --json validate "$RUN/shot.json" --all-frames`。确认 `result.scene_id=sliding-doors`、`result.review.frame_count=96`，`result.review.warnings` 和 `result.review.framing_warnings` 均为空数组。记录 `ROOT`、`BIN` 和本版建模说明的位置。

仅请求初始化时，成功后只回复「Eirru 初始化成功」，场景、路径和回执留在本地。失败时停止并简述原因。若同时请求建模或查看示例，继续完成该任务。
