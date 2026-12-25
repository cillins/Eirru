# 用 Eirru CLI 建模

Eirru 1.3.0 起支持 `model`。单步命令适合试一个部件。要反复修改、组合多个物体或安排镜头，把操作写进 `.model.json`，交给 `model batch` 执行。两种方式共用同一套 21 个造型与摆放函数、5 个组装命令。已有支持 `model` 的程序后，建模和校验只需 CPU。

多个布景共用一条成片时间线时，使用 2.0.0 新增的 [`eirru compose`](compose.zh-CN.md)。`scenes` 可以引用多个 `.model.json`，`shots` 决定顺序、源镜头、时长和转场。试跑[车站 6 镜](../examples/agent/arrival.compose.json)前确认 `capabilities` 返回 `result.composition.native=true`。

视频生成参考默认硬切，省略 `transition`。用 `eirru compose examples/agent/arrival.compose.json --frame 72 --out after-cut.png` 查看[切换后的第一帧](compose.zh-CN.md#单帧预览转场)，无需导出 MP4。仅在需要时[逐镜开启叠化或淡黑](compose.zh-CN.md#手动开启叠化和淡黑)。带有转场的旧编排可以用 `--cuts-only` 导出硬切版。

## 直接复制给 Agent

> 用 Eirru CLI 做一张导演白模。拱门两侧各摆一把靠背椅，人物站在中间，面向右椅。相机正对门。保留可修改的建模步骤、场景和预览图。

接下来可以说「把右椅往画面右侧挪 20 厘米，人物、左椅和机位不动」。也可以直接要求动画。

> 用 Eirru CLI 做 4 秒双镜头预演。格栅移门向两侧打开，访客走进来。前两秒从背后看，后两秒切到门内正面。保留可编辑 JSON，视频不加字，单独给出第二镜提示词。

初始化和 CLI 建模都无需 Python 或图形设备。Agent 可从原生初始化回执的 `result.guide` 找到 `SKILL.md`，从 `result.cli_modeling` 找到这份上手指南。已发布的 v2.0.0 可从初始化目录的 `paths.txt` 找到 `guide`。在源码仓库中也可直接阅读 `skills/SKILL.md`。不需要注册服务或安装技能。

## 选好程序和工作目录

以下命令用同一个 Shell 顺序运行。默认在 Eirru 根目录开始。在自己的项目目录运行时，先将 `EIRRU_ROOT` 设为初始化时记录的 `root`，`EIRRU_BIN` 设为 `bin`。路径含空格时也要保留引号。

```sh
ROOT=${EIRRU_ROOT:-"$PWD"}
BIN=${EIRRU_BIN:-"$ROOT/bin/eirru"}
if [ -z "${EIRRU_BIN:-}" ] && [ ! -x "$BIN" ]; then BIN="$ROOT/target/release/eirru"; fi
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/cli.XXXXXX)
```

查看 `result.modeling.cli`。`native=true` 表示可以开始，`guide` 和 `examples` 的路径相对于 `ROOT`。只拿到独立程序也能执行单步和自己编写的 JSON。旧版没有该字段时先检查程序路径。在源码仓库根目录可用 `cargo build --release --locked --bin eirru` 构建。首次[初始化](agent-api.zh-CN.md#初始化环境)时根据 `result.initialization.native` 选择命令。已有合适的程序无需重复初始化。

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

应得到 17 步、22 个物体。`result.instances` 中两把椅子的 `asset_crc32` 相同，X 坐标分别约为 −1.6 和 1.6 米。人物的 `feet` 位于 `[0,0,0.85]`，`forward=[1,0,0]` 指向右椅。球头朝向不明显时检查这个字段，或使用 `action` 查看身体朝向。

有图形设备时渲染静帧。无图形设备时跳过所有 `render`、`animate`，其余建模、校验和提示词命令仍可执行。

```sh
"$BIN" --json render "$RUN/v1.json" --appearance director --out "$RUN/v1.png"
```

### 只把右椅挪 20 厘米

相机从 +Z 望向原点方向，画面右方在这里是 +X。把 `v1.model.json` 另存为 `v2.model.json`，找到 `id="right_chair"` 的步骤，**只把 `at` 从 `[1.6,0,0.85]` 改到 `[1.8,0,0.85]`**。换一个机位时，先确认画面方向再换算位移。

- 改 `chair.parts` 会影响两把椅子。只改一把时选实例。保留原有 `scene.camera`，省略相机会使自动取景随场景范围变化。
- Agent 直接编辑 JSON 即可。有 `jq` 时也可以用下一条命令生成同样的副本，二选一即可。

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

写切点时优先用帧号除以帧率，秒数至少保留 6 位小数。把要看全的实例写入该镜的 `subjects`。启用取景检查的版本会在 `result.review.framing_warnings` 里列出局部或整体出画，用 `worst_frame` 查看具体部件和边缘。详见[取景检查](agent-api.zh-CN.md#检查主体是否完整入画)。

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

主片在 `movie/reference.mp4`，提示词在 `movie/prompt.txt`。按 `movie/manifest.json` 的 `shots` 读取各镜文件。修改速度或切点后，再次按轨迹核对事件帧和镜内时间。

## 改成自己的场景

- **看清一步的结果。** 在最外层和 `steps` 并列写 `"output":{"$ref":"chair"}` 可取出椅子资产，`"output":{"$ref":"right_chair/at"}` 可取出右椅位置。继续生成整场前移除该字段。`scene` 步骤内部的 `output` 专门控制出图尺寸和通道。
- **排查错误。** 批量失败先读 `error.code` 和 `error.path`。`UNKNOWN_REFERENCE` 通常是 ID 拼错或引用了后面的步骤。`steps[2].obj.$ref` 指第 3 步。`OUTPUT_CONFLICT` 时换新文件名。原始 JSON 和带 `ok` 的回执用途不同，遇到字段错误时先确认管道上游没有加 `--json`。
- **选择下一个例子。** [拱门步道](../examples/agent/arcade.model.json)展示曲线、偏移和沿线排列，[候机厅](../examples/agent/lounge.model.json)展示对齐与过道净宽，[圆亭](../examples/agent/rotunda.model.json)展示渐缩和闭合扫掠，[跨河车站](../examples/agent/river-station.model.json)展示 4 镜调度与 206 步组合。
- **按需深读。** [命令速查](agent-api.zh-CN.md#命令速查)列出 21 个函数和 5 个组装命令，[批量语法](agent-api.zh-CN.md#json-批量执行)说明 `args`、`$ref`、`pluck` 和容量限制。[建模指南](modeling.zh-CN.md#按画面选手法)按造型和拍摄意图选函数。需要自动骨骼或动态计算时可配合 [Python SDK](agent-api.zh-CN.md#车辆与骑手自动骨骼)。
