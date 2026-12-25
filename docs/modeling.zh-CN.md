# Eirru 白模建模指南

给视频模型的白模主要交代空间、轮廓和动作。把用户最在意的一件事翻译成画面，再决定哪些几何值得建。比如「桥上有人等船，小艇穿桥驶近」需要一个通透的拱洞、一艘船、一条穿过洞口的航线和一个能同时看见人、船、桥的机位。瓦片、衣服、木纹可留给提示词。

## 用 JSON 搭景

先用 `eirru --json capabilities` 确认 `result.modeling.cli.native=true`。下面六个例子各自只需要一份 JSON。建模与校验只需要 CPU，预览需要图形设备。第一次使用可以从[双椅静帧和移门动画](cli-modeling.zh-CN.md)开始。命令参数、输入格式和返回值见[原生 CLI 建模](agent-api.zh-CN.md#原生-cli-建模)。

![曲线步道从拱门下通过，左侧沿线立柱，人偶站在门后。](../examples/agent/arcade.png)

在 Eirru 根目录执行。只改 `NAME` 就能切换示例。建议保留 `.model.json` 作为可编辑源文件，每次修改后用新的输出名重建。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
DIR=$(mktemp -d ./out/batch.XXXXXX)
NAME=arcade
cp "examples/agent/$NAME.model.json" "$DIR/plan.json"
"$BIN" --json model batch "$DIR/plan.json" --out "$DIR/scene.json"
"$BIN" --json validate "$DIR/scene.json"
"$BIN" render "$DIR/scene.json" --appearance director --out "$DIR/preview.png"
```

| 例子 | 先改哪里 | 画面里检查什么 |
| --- | --- | --- |
| [`two-chairs` 双椅](../examples/agent/two-chairs.model.json) | 改 `right_chair.at[0]`，单独移动右椅。改 `chair` 则两把椅子一起变化 | 机位、人物和左椅应保持不变。人物正对右椅时 `forward` 沿 +X |
| [`sliding-doors` 格栅移门](../examples/agent/sliding-doors.model.json) | 改 `open_l`、`open_r` 的终点或时间。切镜在 `timeline.camera.keys`，门槛事件在第 2 镜的 `events` | 先用 `validate --all-frames`，看第 36 帧门是否打开、第 47 和 48 帧切镜、第 60 帧人物是否通过门槛 |
| [`arcade` 拱门步道](../examples/agent/arcade.model.json) | 改 `door.width` 或 `route.points`。`wall` 同时减去三个洞口，`edge` 和 `posts` 沿同一条步道生成 | 人物能从洞口看见，铺面和立柱不穿墙。`cap` 用 `bounds` 取得墙宽，再用 `place_on` 贴墙顶 |
| [`lounge` 候机厅](../examples/agent/lounge.model.json) | 改 `seats.columns`、`seats.rows` 或 `lane.size[0]`。椅子先贴过道右侧，再整体转到左侧 | 默认 40 把椅子，过道净宽 3.6 米。两条边线引用同一宽度，最外侧座椅需避开承重柱 |
| [`rotunda` 圆亭](../examples/agent/rotunda.model.json) | 改 `columns.count`、`tapered.factor` 或 `grove.seed`。`ring` 的坐标由 `pluck` 取出交给 `sweep_closed` | 环梁应闭合，入口留在两柱之间。改柱圈半径时也要同步调整梁和屋面截面。JSON 版用同一棵树作模板，Python 版另有树高变化 |
| [`river-station` 跨河车站](../examples/agent/river-station.model.json) | 改 `timeline.clips` 中车船的终点，或调 `timeline.camera.keys` 的机位。修改拱洞时同步修改饰边 | 第 112 帧查看车头和站钟，第 178 帧看桥下净空，第 231 帧看车船的相对位置。改切点要同步修改 `shots[].start_frame` |

表中的 `door.width` 表示找到 `id` 为 `door` 的步骤，修改它的 `width`。要先检查中间产物，可在最外层添加 `"output":{"$ref":"wall"}`，用 `model batch plan.json --as scene --out wall.json` 检查这一面墙。`output` 只选择结果，整份文件仍会按顺序执行。还在草拟后续步骤时先把未完成的部分移出数组。

### 从模型到多镜头动画

![跨河车站的拉远镜头，列车通过拱桥，渡船迎向镜头。](../examples/agent/river-station.png)

跨河车站沿 X 轴布轨，沿 Z 轴通航。先用 `opening` 和 `extrude` 创建单跨，再重复桥墩、轨枕和栏杆。`curve` 生成棚顶截面，外桁架、内桁架和顶板共用这条弧线。站钟的刻度由 `array_radial` 排列，整体旋转到竖直平面，同一个钟面同时用在站棚和钟楼。

列车和船各自封装成资产，时间线只需移动 `train` 和 `ferry` 两个实例。桥下低机位最容易暴露船顶与桥拱相交、尾流穿过桥墩等问题。审核投影之外还应检查实际帧，尤其是剪辑点两侧。以下命令沿用上面的 `BIN` 和 `DIR`，生成 12 秒、24 fps、4 个镜头的预演。

```sh
"$BIN" model batch examples/agent/river-station.model.json -o "$DIR/station.json"
"$BIN" --json validate "$DIR/station.json" --all-frames > "$DIR/review.json"
for FRAME in 0 71 72 112 149 150 178 227 228 231 287; do
  "$BIN" render "$DIR/station.json" --frame "$FRAME" --out "$DIR/f-$FRAME.png"
done
"$BIN" animate "$DIR/station.json" --appearance director --out "$DIR/movie"
```

默认生成 1,715 个物体，`review.json` 的 `result.review.frame_count` 为 288，`warnings` 为空。视频在 `movie/reference.mp4`，分镜意图和事件写在单独的 `movie/prompt.txt`。需要 FFmpeg 和 ffprobe。只需建模时在 `validate` 后结束。

## 按画面选手法

| 想让观众看懂什么 | 先怎么搭 | 可借用的代码 |
| --- | --- | --- |
| 街巷纵深、人物尺度 | 先放人，再定门高、路宽和建筑体量。沿路重复门廊，给人留出走位空间 | [柱廊](../examples/agent/colonnade.py)的 `portal`。有弯道时配合下文的 `array_along` |
| 人从门中出现、相机穿过桥洞 | 用 `opening` 描述净空，让 `extrude` 同时生成墙面、背面与洞内侧壁 | [月亮门](../examples/agent/moongate.py)的 `gate` |
| 曲折的步道与两侧路沿 | 用 `curve` 定必经点，`offset` 从中心线得到边线。宽度改一处，两侧一起动 | 同文件的 `garden` |
| 轮胎中心通透、灯座有收放 | 用 `revolve` 旋转半径随轴向位置变化的截面。轮胎截面闭合，实心灯座补到轴心 | [滚动车轮](../examples/agent/wheel.py)的 `wheel` |
| 成排座椅之间有一条走道 | 用 `array_grid` 布置一侧，`align` 贴着过道外沿放，`transform` 整组转到另一侧，`bounds` 量净宽 | [候机厅](#候机厅的过道)的 `scene` |
| 座椅和箱子边角柔和，顶梁起拱 | 用 `round_box` 保住外尺寸，用 `bend` 压低梁端 | [候机厅](../examples/agent/lounge.py)的 `chair`、`suitcase` 和 `hall` |
| 柱脚有斜面，柱身上细下粗 | 普通盒体用 `bevel` 切平角，柱身用 `taper` 收窄 | [圆亭](../examples/agent/rotunda.py)的 `pillar` |
| 一圈柱子托住穹顶，远处散布树林 | 用 `array_radial` 和 `sweep_closed` 共用半径，`scatter` 固定树木间距下限 | [圆亭与树群](#圆亭与树群)的 `scene`、`canopy` 和 `park` |
| 过桥、绕弯、沿坡延伸 | 把中心线写一次，桥面、扶手和立柱共用它。拱洞用两条拱肋围出，留空船道 | [步桥](../examples/agent/footbridge.py)的 `bridge` |
| 一眼看出中式屋檐 | 用檐口、转折、屋脊三个不同宽度的水平截面。近景再补脊线和挑檐 | 同文件的 `shelter` |
| 船首抬起、车身收窄 | 沿长度取最宽处、转折处和两端的截面。用局部偏移抬高船头，保持驾驶舱水平 | [小艇](../examples/agent/skiff.py)的 `skiff` |
| 两个角色交错或追车 | 先定路线、相遇地点和相对速度。仅当手要脱把、乘员要回头时，再给对应主体补关节 | [自动骨骼](../examples/agent/autorig.py)与[切镜](../examples/agent/keyframes.py) |

## 把尺寸和构图放在一起考虑

- **用熟悉的物体定比例。** 步桥示例把身高 1.75 米的人放在桥顶，扶手约高出桥面 1 米。把人移到门边、车旁或近岸，能直观看出场景的尺度。用户给了尺寸时沿用用户的数值。
- **把开口和间距也当成造型。** 桥的净空按水面到拱底的距离计算，船高按水面到篷顶计算。留出间隙才容易看出「穿过」。门洞、巷道、追车避让同理。转弯时给外侧车头和内侧后轮都留空间。
- **让前中后景各做一件事。** 小艇从后景进入桥洞，驶入前景。桥上的人交代尺度，远处水榭交代岸线。镜头贴近水面时，给最近处的船底留边。桥栏如果挡住人物头部，先调整机位高度或横向位置。
- **只细化改变画面的结构。** 远处一座亭子用屋顶和四根柱子就能成立。靠近后，近处可补门廊的厚度、车窗的凹陷、船舷的挑出。用 `core` 保住故事必需的轮廓和遮挡，`action` 留给动作部件，`decor` 留给完整白模的装饰。远处细杆密到连成一片时，减少数量常比加粗更清楚。
- **按运动范围安排镜头。** 车从侧面横穿时在行驶方向留空间，跟拍从斜后方留出前车的位置。物体朝镜头冲来时先构图最近的一刻，再看起点和转折。需要被挡住再露出的角色，保留遮挡的时长。文字描述只解释剧情，动作要落在路径、关键帧或骨骼控制上。

## 直接改一份能出图的场景

![小艇穿桥的第 119 帧。船已出洞，桥上人物和右岸水榭仍在画面里。](../examples/agent/skiff.png)

下方的小艇、月亮门、车轮等生成器是可选的 Python SDK 示例。仅用 CLI 时，参考[用 JSON 搭景](#用-json-搭景)和[CLI 命令速查](agent-api.zh-CN.md#命令速查)，无需安装 Python。

运行小艇生成器时，在 Eirru 根目录使用同版的 CLI 和 SDK。`BIN` 可直接用初始化时记录的 `bin`。扫掠和放样需要 Eirru 1.2.0 或更高版本，确认 `capabilities` 有 `result.modeling`。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/bridge.XXXXXX)
cp examples/agent/footbridge.py examples/agent/skiff.py "$RUN/"
PYTHONPATH=sdk/python python3 -B "$RUN/footbridge.py" "$RUN/bridge.json"
"$BIN" --json render "$RUN/bridge.json" --appearance director --out "$RUN/bridge.png"
PYTHONPATH=sdk/python python3 -B "$RUN/skiff.py" "$RUN/boat.json"
"$BIN" --json validate "$RUN/boat.json" --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/boat.json" --frame 119 --appearance director --out "$RUN/near.png"
```

只搭桥时可单独复制 `footbridge.py`。把 `scene` 的 `span` 和 `rise` 改成 13 和 1.7 可拉宽桥跨、抬起拱顶。做船时把两个脚本放在一起。`skiff.py` 复用步桥，换成低机位。在第 65 帧附近船身经过桥洞，第 119 帧最靠近摄影机。需要成片时执行 `"$BIN" --json animate "$RUN/boat.json" --appearance director --out "$RUN/movie"`。保存新版本时换一个输出路径。

## 月亮门与车轮

![月亮门两旁是拱窗，弯曲步道穿过墙脚，门后的人物显示实际净空。](../examples/agent/moongate.png)

运行这两个 Python 示例时，在 Eirru 根目录执行下方命令。先查 `result.modeling.python`，确认包含 `Builder.extrude`、`opening`、`Builder.revolve`、`curve` 和 `offset`。请使用同一目录下的 CLI 和 SDK，1.2.0 的 CLI 无法读取带 `mesh` 的场景。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/shapes.XXXXXX)
cp examples/agent/moongate.py examples/agent/wheel.py "$RUN/"
PYTHONPATH=sdk/python python3 -B "$RUN/moongate.py" "$RUN/garden.json"
"$BIN" --json render "$RUN/garden.json" --appearance director --out "$RUN/garden.png"
PYTHONPATH=sdk/python python3 -B "$RUN/wheel.py" "$RUN/roll.json"
"$BIN" --json validate "$RUN/roll.json" --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/roll.json" --frame 11 --appearance clay --out "$RUN/wheel.png"
```

两个脚本都可单独复制。把 `moongate.py` 中的 `gate()` 改为 `gate(radius=1.85)`，圆洞、门框和墙顶会同步调整。把 `wheel.py` 末尾的 `scene()` 改为 `scene(radius=0.5)`，轮心高度、滚动距离和跟拍距离随半径变化。导出两秒跟拍用 `"$BIN" --json animate "$RUN/roll.json" --appearance clay --out "$RUN/movie"`。

## 候机厅和圆亭

可直接按[用 JSON 搭景](#用-json-搭景)运行 `lounge.model.json` 和 `rotunda.model.json`。以下步骤仅用于修改 Python 生成器。

在 Eirru 根目录运行。先查 `result.modeling.python`，按[整组定位与排列](agent-api.zh-CN.md#整组定位与排列)和[倒角、形变与闭合扫掠](agent-api.zh-CN.md#倒角形变与闭合扫掠)核对所用函数。`result.modeling.layout_examples` 列出了两个独立脚本的相对路径。只搭其中一个场景时，可以只复制对应脚本。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/layout.XXXXXX)
for name in lounge rotunda; do
  cp "examples/agent/$name.py" "$RUN/"
  PYTHONPATH=sdk/python python3 -B "$RUN/$name.py" "$RUN/$name.json"
  "$BIN" --json validate "$RUN/$name.json" > "$RUN/$name-check.json"
  "$BIN" --json render "$RUN/$name.json" --appearance director --out "$RUN/$name.png"
done
```

打开 `$RUN/lounge.png` 和 `$RUN/rotunda.png`，对照下方预览。两个 `*-check.json` 的 `ok` 和 `result.projections[0].in_frame` 都应为 `true`。这只说明场景有效、人物头脚在画内，仍要从实际机位检查座椅或柱子是否挡住人。

### 候机厅的过道

![候机厅的两组座椅分列过道两侧，旅客带着拉杆箱面向停机坪。](../examples/agent/lounge.png)

[`lounge.py`](../examples/agent/lounge.py) 把过道当成只参与计算的盒子。座椅离过道的距离由整排外沿决定。`spacing=(0.73, 1.8)` 是相邻座椅原点的距离，宽 0.63 米的椅子之间还剩 0.10 米。下方片段可在 Eirru 根目录用 `PYTHONPATH=sdk/python:examples/agent python3 -B` 进入解释器后运行。

```python
import math
import eirru as e
from lounge import chair

seats = e.array_grid(chair(), rows=4, columns=5, spacing=(0.73, 1.8))
lane = {"center": [0, 0, 0], "size": [3.6, 0.01, 14]}
right = e.align(seats, lane, "right", outside=True)
left = e.transform(right, yaw_deg=180, pivot=lane["center"], prefix="west_")
clearance = e.bounds(right)["min"][0] - e.bounds(left)["max"][0]
assert len(left + right) == 40 and math.isclose(clearance, 3.6)
```

- `bounds` 给出静态轴对齐包围盒，能计入旋转、缩放和网格顶点。人物用导演白模的柱身与球头估算，车辆用标称尺寸。动作中伸出的手和道具还要查看相应帧。
- `align(obj, target, axes="xz")` 在地面上居中，保留高度。指定面时只移动对应轴。`"right"` 默认让两组右边缘重合，`outside=True` 让物体左边靠住目标右边。正 `gap` 在内侧时向内退，外侧时向外退。沿坡落地仍用 `place_on`。
- `transform` 返回副本，`pivot` 默认是原点。要原地转动一组物体，用 `pivot=e.bounds(group)["center"]`。要保留两组，给副本设置新 `prefix`。实例俯仰或翻滚会写入自己的局部资产快照，人物和车辆的静态朝向只绕 Y 轴转。

### 圆亭与树群

![圆亭的渐缩柱、闭合环梁和台阶共用一个半径。入口位于相邻两根柱子之间。](../examples/agent/rotunda.png)

[`rotunda.py`](../examples/agent/rotunda.py) 把第一根柱子错开半个间隔，让人物站在入口。`array_radial` 从 +Z 起算，`facing="in"` 朝圆心。柱数决定开间，环梁采样数决定圆滑程度，两者只需共用圆心和半径。用上面的 Python 环境运行下面的片段。

```python
import math
from itertools import combinations
import eirru as e
from rotunda import pillar

count, radius = 12, 4.8
columns = e.array_radial(pillar(), count=count, radius=radius,
                         start_deg=180 / count, facing="in")
ring = e.array_radial(count=64, radius=radius, center=(0, 4.49, 0))
roof = e.Builder()
roof.sweep_closed((1.09, 0.38), [p["at"] for p in ring], id="lintel")
assert math.isclose(e.bounds(columns)["max"][1], e.bounds(roof.parts)["min"][1])

trees = e.scatter(count=25, size=(32, 9), center=(0, -0.54, -radius - 7),
                  min_distance=2.7, seed=23)
assert min(math.dist(a["at"], b["at"]) for a, b in combinations(trees, 2)) >= 2.7
```

- 两个断言分别核对柱顶与梁底同高、树木原点间距足够。这里的柱顶和梁底都是 4.30 米。树冠直径 2.45 米，相邻树冠至少留 0.25 米。`scatter` 只约束原点，不检查树冠和其他场景物体是否相交。保持参数和 `seed` 不变，换机位时树木位置也固定。排不满时增大区域、减小间距或减少数量。
- 做半圈廊道时传 `sweep_deg=180`，用 `facing="tangent"` 让朝向沿圆弧变化。梁沿开放弧线用 `b.sweep`，整圈才用 `b.sweep_closed`。整圈首点只取一次，接缝处应当看不到堵住管道的端盖。

单个场景最多 4096 个展开物体，文件上限 8 MiB。阵列中的每个实例都会保留独立几何快照。密集布景先减少远景的圆角细分，或只生成位置，给远处换成普通盒体。用 `eirru.write(path, scene, compact=True)` 写入后交给 `validate` 检查整场。

### 保持机位，试改尺寸

接着本节最开始的命令，在同一 Shell 里用复制出来的脚本生成两个新文件。`lounge-70` 把座椅增加到 70 把，通道净宽改为 3 米。`rotunda-8` 减少到 8 根柱子，穹顶、台阶和树群跟着半径一起移动。

```sh
PYTHONPATH="sdk/python:$RUN" python3 -B - "$RUN" <<'PY'
import sys
from pathlib import Path
import eirru as e
import lounge, rotunda

out = Path(sys.argv[1])
e.write(out / "lounge-70.json", lounge.scene(columns=7, rows=5, aisle=3.0), compact=True)
e.write(out / "rotunda-8.json", rotunda.scene(count=8, radius=4.2), compact=True)
PY
for name in lounge-70 rotunda-8; do
  "$BIN" --json validate "$RUN/$name.json" > "$RUN/$name-check.json"
  "$BIN" --json render "$RUN/$name.json" --appearance director --out "$RUN/$name.png"
done
```

把两版同机位的图并排看。座椅增加时，检查旅客和行李箱是否还能从中间通行。圆亭缩小时，检查入口是否正对步道、环梁是否仍落在柱头。`write` 只创建新文件，再试其他参数时换名称或新建 `RUN`。

## 造型操作怎么组合

以下片段放进自己的 `@eirru.asset` 生成器或场景脚本。坐标按米，Y 向上。先 `import eirru`。这里的 `b` 由资产装饰器传入，单独试形状也可以用 `b = eirru.Builder()`。用 `eirru.instance` 把生成的资产放到场景的 `instances`，完整字段见[建模 API](agent-api.zh-CN.md#用-python-批量建模)。

### 先做单件的轮廓，再成组摆放

```python
# 圆角箱体直接给外尺寸和半径。底座先修整二维轮廓再挤出。
import eirru
b = eirru.Builder()
b.round_box((0, 0.35, 0), (0.44, 0.7, 0.3), radius=0.06)
pad = eirru.bevel([(-1, -1), (1, -1), (1, 1), (-1, 1)], 0.12, segments=3)
b.extrude(pad, 0.08, axis="y", at=(0, -0.04, 0))

# 用同一根拱梁排出 4 道屋架。原来的直梁仍可复用。
beam = eirru.Builder()
beam.box((0, 4, 0), (8, 0.26, 0.32), id="beam")
rib = eirru.bend(beam.parts, -30, axis="x", toward="y")
b.extend(eirru.array_grid(rib, rows=4, columns=1, spacing=(0, 2), prefix="rib_"))
assert eirru.bounds(rib)["size"][0] < eirru.bounds(beam.parts)["size"][0]

# 只沿 X 收窄，柱脚和 Z 方向深度不变。
post = eirru.Builder()
post.box((0, 1.5, -2), (0.5, 3, 0.5), id="post")
b.extend(eirru.taper(post.parts, (0.7, 1), axis="y"))
```

- `bevel` 接受普通局部盒体、盒体列表或简单二维轮廓。二维轮廓上，`segments=1` 的 `width` 是沿相邻边切去的长度，多段时为圆弧半径。已有复杂网格要回到轮廓倒角后再挤出。`round_box` 和盒体倒角的半径不超过最短边的一半，`segments` 可用 1 到 16。
- `taper` 和 `bend` 以整组局部边界为准，可以传单个部件、部件列表或完整资产。保留锚点时对资产做形变，再实例化。`taper` 默认沿 Y 从下向上收放，`factor=(0.7, 1)` 只收窄 X 方向。比例必须大于 0。
- `bend` 默认沿 X 向 Y 弯，保留中线弧长。正角抬高两端，负角压低两端。角度绝对值小于 360°，`segments` 可用 2 到 128，每段转角小于 90°。弯曲后水平跨度会变短，可用 `bounds` 重算支座位置。先调跨度和轮廓，只有近景看得出折线时才增加细分。

### 先画轮廓，再挤出和开洞

```python
door = eirru.opening("arch", width=1.8, height=2.7)
window = eirru.opening("circle", center=(2.4, 1.8), radius=0.56)
b.extrude((8, 3.5), 0.3, openings=[door, window], id="wall")

# 沿 Y 加厚一块 L 形楼板，顶部对齐地面。
slab = [(-4, -3), (4, -3), (4, 1), (1, 1), (1, 3), (-4, 3)]
b.extrude(slab, 0.2, axis="y", at=(0, -0.1, 0), id="floor")
```

- `outline` 可以是沿边界依次排列的二维点，顺逆时针均可，允许凹角，不能自交。`(宽, 高)` 是矩形简写，第一维以 0 为中心，第二维从 0 起。`depth` 为完整厚度，向两侧各分一半。`at` 平移整个部件。沿 Z、Y、X 挤出时分别画 XY、XZ、YZ 轮廓。
- `opening` 返回同一平面里的二维点列。矩形 `rect` 和圆拱 `arch` 填全宽、全高，圆形 `circle` 填半径。`center` 是包围矩形的中心，省略时底部贴零。圆拱顶部默认半圆，净高不足时压扁成半椭圆。圆周 `sides` 默认 48，可用 8 到 128 之间的 4 的倍数。
- 单个洞口可直接写 `openings=door`，多个用 `openings=[door, window]`，也可放入自画的多边形。重叠部分合并，伸出外轮廓的部分自动裁掉。月亮门要让人通行，圆心高度应小于半径，让地面处也有宽度。做凸出的门框时，让墙的切口半径介于门框内外半径之间，避免重合表面闪烁。
- 外轮廓和所有洞口合计最多 512 点。每次挤出生成一个封闭部件，内壁会投影，也会挡住视线。`place_on` 只采样指定部件，在楼板通孔内没有落点时会报错。

### 围绕一根轴做轮胎、立柱和石灯

![车轮的轮胎与轮圈均为中空旋转体，透过辐条能看到后面的路沿。](../examples/agent/wheel.png)

```python
# 沿 X 轴旋转，轮心高 0.38 米。闭合的是橡胶截面，轮心留空。
rubber = [(0.27, -0.09), (0.36, -0.10), (0.38, -0.05),
          (0.38, 0.05), (0.36, 0.10), (0.27, 0.09)]
b.revolve(rubber, axis="x", at=(0, 0.38, 0), closed=True, id="tyre")
# 开放截面的两端自动封到轴心，做实心灯座。
b.revolve([(0.2, 0), (0.2, 0.08), (0.1, 0.16), (0.07, 0.6)], at=(2, 0, 0))
```

每点为 `(半径, 轴向位置)`。轴默认向 Y，穿过 `at`。半径非负，实心体可以在端点收至 0。沿中空截面的外侧走过去，再沿内侧走回来，设 `closed=True` 或重复首点。圆周默认 32 边，可选 3 到 64。近景轮胎可用 64 边，远处石灯用 `sides=12, smooth=False` 保留棱角。

挤出与旋转成型都支持 `id`、`tone`、`tint`、`detail`。每部件最多 8192 顶点和 16384 个三角形。相机穿墙和主体遮挡检查会在包围盒内继续检测实际三角面。静态网格可用于摆放，人物连续行走的脚底支撑仍由动画地形或水平盒体提供。

### 只写一条中心线，派生两侧边线

```python
road = eirru.curve([(0, 0, 0), (10, 0, 20), (30, 0, 30)])
width = 12
b.sweep((width, 0.2), road, id="road")
for side in (-1, 1):
    edge = eirru.offset(road, side * width / 2)
    b.sweep((0.15, 0.36), edge)
    lamps = eirru.offset(road, side * (width / 2 + 1))
    for pose in eirru.array_along(lamps, spacing=10):
        x, y, z = pose["at"]
        b.rod((x, y, z), (x, y + 4, z), 0.16)
```

`curve` 用向心 Catmull–Rom 样条穿过每个控制点。`steps=8` 把每段分成 8 个间隔，整条曲线最多 4096 个采样点。做闭环时用 `closed=True` 或重复首点，返回的首尾点相同。闭环可交给 `array_along`、`b.sweep_closed` 或当作二维轮廓。扫掠最多使用 512 个截面。

`offset` 保留每个点的 Y，在 XZ 平面按米偏移。沿 +Z 前进时正值朝 +X，负值朝 −X。拐角处取两侧偏移直线的交点。纯竖直段没有水平侧向。出现尖角超限（默认 `miter_limit=4`，即接缝距离至多为偏移量的 4 倍）或内侧路段折回时，放宽转弯或减小偏移。两种函数也接受二维点列，按第一、第二个坐标对应 X、Z 的方式处理。需要按实际距离布点时用 `array_along`，曲线采样点之间的距离会变化。

### 形状沿路径不变，用扫掠

```python
path = [(-3, 0, 0), (0, 0.6, 0), (3, 0, 0)]
b.sweep((2.4, 0.18), path, id="deck")
rail = [(x, y + 1.08, 1.1) for x, y, z in path]
b.sweep(0.085, rail, id="handrail")
```

数字表示圆管直径，二元组表示矩形全宽、全高。`up` 默认取世界上方，决定第一段截面的上向，后续沿折线传递。转角共用截面。需要圆弧时先采样弧上的点，急弯内侧折叠时增大转弯半径或缩小截面。避免相邻重复点和原路折返。直连两点也可直接用 `b.rod`。

环梁用 `b.sweep_closed((0.6, 0.3), ring)` 或 `b.sweep((0.6, 0.3), ring, closed=True)`，提供至少三个不同的三维点。重复首点也会自动闭合。首尾共用同一圈顶点，接缝处没有端盖。路径有起伏时，剩余扭转按沿线距离分摊。

### 形状沿轴变化，用放样

```python
b.loft([(3, 5.1, 4.6), (3.27, 3.8, 3), (4.16, 2.6, 0.14)], id="roof")
b.loft([(-2, 1.1, 0.6), (0, 1.6, 0.8), (2, 0.12, 0.28, 0, 0.35)],
       axis="z", profile="ellipse", id="hull")
```

每行写 `(轴向位置, 横向全尺寸, 纵向全尺寸)`，可追加一对截面中心偏移。`axis="y"` 时按 X、Z 排列，`"z"` 时按 X、Y，`"x"` 时按 Y、Z。位置递增，尺寸为正。屋脊或船尖留一点厚度。截面默认矩形，椭圆用 `profile="ellipse"`。

扫掠和放样各生成一个封闭部件，支持 `id`、`tone`、`tint`、`detail`。圆截面默认 16 边，`sides` 可设 3 到 64。每个部件支持 2 到 512 个截面，闭环最少 3 个，总计至多 8192 个截面点。开放扫掠和放样的遮挡预警采用保守的包围盒，闭合扫掠按三角网格检查。需要人物沿曲面走动时，按同一条高程线生成动画 `terrain`，静态曲面不会自动变成脚底支撑面。

### 重复和对称，只写一侧

```python
# 接着上面的 rail。桥面在中间，仅镜像扶手与立柱。
for pose in eirru.array_along(rail, count=7):
    x, y, z = pose["at"]
    b.box([x, y - 0.5, z], [0.09, 1, 0.09])
b.extend(eirru.mirror(b.parts[1:], axis="z"))
```

`count` 让首尾对齐，`spacing` 按固定米数跨过折点排列，两者选一个。首尾重合视为闭环，起点只放一次。返回值包含 `at` 和 `yaw_deg`，局部 +Z 朝行进方向，折点采用下一段的水平朝向。需要整组独立移动时可直接写 `eirru.instance(lamp, f"light_{i}", **pose)`。朝侧面摆摊位可用 `yaw_offset=90`。镜像返回副本，`about` 指定镜面所在的坐标。重复镜像时更换 `prefix` 避免重名。

### 放在桥面、台面或水面上

```python
actor = eirru.place_on(crossing, actor, part="deck")
pavilion = eirru.place_on(bank, eirru.instance(shelter(), "hall", at=[8, 0, -2]))
boat = eirru.place_on(water, eirru.instance(skiff(), "boat"), gap=-0.28)
```

`crossing` 是整个桥的实例。用 `part="deck"` 选中桥面，沿竖直线取实际曲面最高交点。即使上方另有顶棚，人物也会站在桥面上。修改步桥脚本里 `actor` 的 `feet` 为 `[3, 0, 0]`，人会从拱顶移到右坡，高度随桥面自动变化。超出所选部件时会提示调整位置。

`bank` 和 `water` 是水平盒体。也可传固定高度、`terrain` 字典或 `height(x, z)` 函数。目标可以是实例、局部部件、盒子、人偶或车。返回副本，保留原来的水平位置和朝向。`gap` 为正留空，为负模拟吃水。按原点所在的一个位置采样，物体保持直立。跨坡长物体用沿线扫掠，车轮和脚步接触由相应运动系统处理。
