# 用 Eirru CLI 建模

从一张图开始，试着只移动一把椅子，保持人物和机位不变。再用两扇移门拍一段 4 秒的双镜头动画。

## 直接复制给 Agent

> 用 Eirru 拍一张白模全景。拱门两侧各摆一把靠背椅，人物站在中间，面向右边的椅子。相机正对拱门，给我看预览图，保留场景方便修改。

看完构图，可以接着说「把右边的椅子再往右挪 20 厘米，人物、左椅和机位都不动」。

想试试切换机位，可以换一个场景。

> 用 Eirru 拍一段 4 秒的白模短片。格栅移门向两侧打开，访客走进来。前两秒从背后看，后两秒切到门内正面。视频不加字，单独给我第二个镜头的提示词。

## 选好程序和工作目录

在 Eirru 根目录打开终端，依次运行下面的命令。如果在其他目录操作，用 `EIRRU_ROOT` 指定 Eirru 根目录，用 `EIRRU_BIN` 指定可执行文件。

```sh
ROOT=${EIRRU_ROOT:-"$PWD"}
BIN=${EIRRU_BIN:-"$ROOT/bin/eirru"}
if [ -z "${EIRRU_BIN:-}" ] && [ ! -x "$BIN" ]; then BIN="$ROOT/target/release/eirru"; fi
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/cli.XXXXXX)
```

在输出中确认 `result.modeling.cli.native=true`。试一个部件用 `model`，组合整场用 `model batch`。两者共用 21 个建模函数和 5 个组装命令。

## 单步试一个部件

先查函数，再做椅面。外形尺寸是 58 × 10 × 55 厘米，椅面中心离地 45 厘米。`bounds` 测量的是实际模型，应该看到 `min[1]≈0.40`、`max[1]≈0.50`。

```sh
"$BIN" --json model list round-box
"$BIN" model round-box --id seat --center 0,0.45,0 --size 0.58,0.1,0.55 --radius 0.04 |
  "$BIN" --json model bounds --obj -
```

`--json` 为 Agent 添加回执，检查退出码和 `ok`。下游要读几何时，上游直接输出原始 JSON。单个参数用 `-` 读标准输入，用 `@文件` 读文件。保存部件时可直接封装成资产或场景。

```sh
"$BIN" model round-box --args '{"id":"seat","center":[0,0.45,0],"size":[0.58,0.1,0.55],"radius":0.04}' --as asset -o "$RUN/seat.asset.json"
"$BIN" model instance --asset "@$RUN/seat.asset.json" --at 1.6,0,0.85 --yaw-deg -22 --as scene -o "$RUN/seat.json"
"$BIN" --json validate "$RUN/seat.json"
```

| 输入或产物 | 下一步 |
| --- | --- |
| 路径、轮廓、尺寸、位姿 | 作为下一步的参数。例如 `opening` 给 `extrude.openings`，路径给 `sweep.path`。单独的位姿没有几何 |
| 局部部件 | 用 `asset.parts` 组合，用 `--as asset` 保存，或用 `--as scene` 自动取景 |
| `eirru.asset/1` | 用 `instance` 放置。位置、朝向和缩放可按实例分别调整 |
| `eirru.model/1` | 可编辑的生成步骤，交给 `model batch`。每步只能引用之前的结果 |
| `director.scene/0.3`、`director.animation/0.3` | 已展开的三维工程，交给 `validate`、`render`，动画还可 `animate`。保留源步骤方便下次修改 |

## 从双椅场景开始

![门前两把共用同一套部件的靠背椅，中间的人物面向右椅。](../examples/agent/two-chairs.png)

[双椅源文件](../examples/agent/two-chairs.model.json)里先做墙和拱洞，再用 `asset` 把椅面、椅背及支撑组合成 `chair`。两个 `instance` 共享这个定义，分别叫 `left_chair` 和 `right_chair`。最后的 `scene.items` 选择进入画面的物体。同一物体在建模步骤中出现几次，不决定它在画面中的数量。

```sh
cp "$ROOT/examples/agent/two-chairs.model.json" "$RUN/v1.model.json"
"$BIN" --json model batch "$RUN/v1.model.json" --out "$RUN/v1.json"
"$BIN" --json validate "$RUN/v1.json"
```

场景中两把椅子的中心分别在 X = −1.6 米和 1.6 米处。人物站在 `[0,0,0.85]`，朝向右椅。球头看不出朝向时，可在校验结果中查看 `forward=[1,0,0]`，或改用 `--appearance action` 渲染。

下面的命令生成预览图。没有图形设备时，可跳过 `render` 和 `animate`，照常建模、校验和生成提示词。

```sh
"$BIN" --json render "$RUN/v1.json" --appearance director --out "$RUN/v1.png"
```

### 只把右椅挪 20 厘米

相机从 +Z 望向原点方向，画面右方在这里是 +X。把 `v1.model.json` 另存为 `v2.model.json`，找到 `id="right_chair"` 的步骤，**只把 `at` 从 `[1.6,0,0.85]` 改到 `[1.8,0,0.85]`**。换一个机位时，先确认画面方向再换算位移。

改 `chair.parts` 会同时改变两把椅子。只移动右椅时，改它自己的位置，保留 `scene.camera`。省略相机会让系统根据新的场景范围自动取景。

也可以用 `jq` 直接生成修改后的副本。

```sh
jq '(.steps[] | select(.id=="right_chair") | .at[0]) = 1.8' "$RUN/v1.model.json" > "$RUN/v2.model.json"
```

```sh
"$BIN" --json model batch "$RUN/v2.model.json" --out "$RUN/v2.json"
"$BIN" --json validate "$RUN/v2.json"
"$BIN" --json render "$RUN/v2.json" --appearance director --out "$RUN/v2.png"
```

对比两份展开场景，只有 `instances` 中 `right_chair.at[0]` 应改变。相机、人物、左椅以及两把椅子的几何均保持原值。这里的 `model batch` 生成独立 JSON 文件。`build` 创建的带历史项目才用 `edit` 或 `patch`。

## 用两扇移门安排两镜动画

![第 36 帧，移门已经打开，访客离门槛还有约 1.33 米。](../examples/agent/sliding-doors.png)

[移门源文件](../examples/agent/sliding-doors.model.json)在最后的 `scene` 步骤中加入 `timeline`。门板、格栅和横杆合成一个 `leaf` 资产，放置为 `left` 与 `right` 两个实例。每个实例只需一段 `move`，所有部件一起移动。`visitor` 是人偶，使用 `walk`。三段动作都引用场景中的实体 ID，`to` 是世界坐标中的终点。

```sh
cp "$ROOT/examples/agent/sliding-doors.model.json" "$RUN/doors.model.json"
"$BIN" --json model batch "$RUN/doors.model.json" --out "$RUN/doors.json"
"$BIN" --json validate "$RUN/doors.json" --all-frames > "$RUN/review.json"
"$BIN" --json validate "$RUN/doors.json" --frame 60
"$BIN" --json prompt "$RUN/doors.json" --appearance director --shot 2
```

检查 `review.json` 中 `ok=true`，`result.review.frame_count=96`、`warnings=[]`、`result.timeline.cuts_s=[2.0]`。这份 4 秒动画使用 24 fps，输入帧从 0 开始。`timeline.shots` 记录剧情，动作由 `clips` 执行，切镜由 `timeline.camera.keys` 的 `cut:true` 执行。

按帧号除以帧率计算切点，秒数至少保留 6 位小数。把要看全的物体写入该镜的 `subjects`。如果 `result.review.framing_warnings` 提示出画，用 `worst_frame` [查看具体部件和边缘](agent-api.zh-CN.md#检查主体是否完整入画)。

| 全片帧号 | 在画面与回执中核对 |
| --- | --- |
| 0、36 | 两扇门起初在中线合拢，第 36 帧完全打开。实例中心 X 坐标从 ±0.62 米变到 ±1.85 米 |
| 47、48 | 第 48 帧切到门内，`shots[1].start_frame` 同为 48。人物继续向 −Z 移动 |
| 60 | `result.sample.motions` 中 `visitor.position[2]` 约为 0，人物经过门槛。第 2 镜提示词中事件在镜内 (60 − 48) / 24 = 0.5 秒 |
| 95 | 人物已停在 Z = −1.5 米。精确终点另用 `validate --time 4`，第 96 帧不在成片里 |

有图形设备时先看动作与切点两边，再按需导出。`--split-shots` 同时生成整片和两个独立镜头。视频需要 FFmpeg 与 ffprobe，只导 PNG 序列可以加 `--frames-only`。

```sh
for N in 0 36 47 48 60 95; do
  "$BIN" render "$RUN/doors.json" --frame "$N" --appearance director --out "$RUN/door-$N.png"
done
"$BIN" --json animate "$RUN/doors.json" --appearance director --split-shots --out "$RUN/movie"
```

打开 `$RUN/movie/reference.mp4` 看整片，第二镜的提示词在 `$RUN/movie/shots/02/prompt.txt`。想把这两镜插进车站外景，可以试试[用三处布景剪成 13 秒短片](compose.zh-CN.md#先试-13-秒的车站短片)。

## 改成自己的场景

- **看清一步的结果。** 在最外层和 `steps` 并列写 `"output":{"$ref":"chair"}` 可取出椅子资产，`"output":{"$ref":"right_chair/at"}` 可取出右椅位置。继续生成整场前移除该字段。`scene` 步骤内部的 `output` 专门控制出图尺寸和通道。
- **排查错误。** 批量失败先读 `error.code` 和 `error.path`。`UNKNOWN_REFERENCE` 通常是 ID 拼错或引用了后面的步骤。`steps[2].obj.$ref` 指第 3 步。`OUTPUT_CONFLICT` 时换新文件名。原始 JSON 和带 `ok` 的回执用途不同，遇到字段错误时先确认管道上游没有加 `--json`。
- **选择下一个例子。** [拱门步道](../examples/agent/arcade.model.json)展示曲线、偏移和沿线排列，[候机厅](../examples/agent/lounge.model.json)展示对齐与过道净宽，[圆亭](../examples/agent/rotunda.model.json)展示渐缩和闭合扫掠，[跨河车站](../examples/agent/river-station.model.json)展示 4 镜调度与 206 步组合。
- **按需深读。** [命令速查](agent-api.zh-CN.md#命令速查)列出 21 个函数和 5 个组装命令，[批量语法](agent-api.zh-CN.md#json-批量执行)说明 `args`、`$ref`、`pluck` 和容量限制。[建模指南](modeling.zh-CN.md#按画面选手法)按造型和拍摄意图选函数。需要自动骨骼或动态计算时可配合 [Python SDK](agent-api.zh-CN.md#车辆与骑手自动骨骼)。
