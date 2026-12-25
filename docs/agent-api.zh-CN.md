# Eirru · Agent 建模 API

**单个部件用 `eirru model`，整场用 `eirru model batch`。** CLI 原生支持 21 个通用建模函数。可直接用 JSON 编排部件、资产、机位和时间线。需要动态循环、自定义数学函数或自动骨骼时可用 Python SDK。已有明确坐标时跳过 `build` 和资产入库。

| 任务 | 从哪里开始 | 得到什么 |
| --- | --- | --- |
| 首次搭景或只改一个实例 | [CLI 建模上手](cli-modeling.zh-CN.md) → [双椅](../examples/agent/two-chairs.model.json) | 不改机位，移动右椅并核对结果 |
| 用命令行试造型、重复搭景 | [原生 CLI 建模](#原生-cli-建模) → [拱门步道](../examples/agent/arcade.model.json) | 可复用步骤和可直接渲染的 JSON |
| 多场景成片、重排镜头和转场 | [`compose` 编排字段与示例](compose.zh-CN.md) → [车站短片](../examples/agent/arrival.compose.json) | 无字幕整片、自包含编排、独立分镜和提示词 |
| 用一个 JSON 文件编排单场预演 | [两镜移门](../examples/agent/sliding-doors.model.json) → [四镜跨河车站](../examples/agent/river-station.model.json) · [六个示例的用法](modeling.zh-CN.md#用-json-搭景) | 物体运动、机位、切镜和提示词 |
| 放物体、改尺寸、试机位 | [静帧模板](../examples/agent/scene.json) → `validate` → `render` | 可编辑场景、投影、PNG |
| 弯梁、屋檐、船身、沿路摆放和贴地 | [白模建模指南](modeling.zh-CN.md) → [步桥](../examples/agent/footbridge.py) 或 [小艇穿桥](../examples/agent/skiff.py) | 可改尺寸、路径与截面的造型 |
| 凹轮廓、门洞、轮胎、弯道边线 | [月亮门与车轮](modeling.zh-CN.md#月亮门与车轮) → [庭院](../examples/agent/moongate.py) 或 [滚动车轮](../examples/agent/wheel.py) | 真实通孔、中空轮胎和多条共用控制点的路径 |
| 成排座椅、移动整组、给通道留空 | [整组定位与排列](#整组定位与排列) → [候机厅](../examples/agent/lounge.py) | 按实际外沿测量净宽，改变行列数仍保留过道 |
| 圆角、渐缩立柱、弯梁、闭合环梁 | [倒角、形变与闭合扫掠](#倒角形变与闭合扫掠) → [圆亭](../examples/agent/rotunda.py) | 可复用的立柱、连续环梁与固定位置的树群 |
| 造重复结构、控制人物和镜头 | [柱廊生成器](../examples/agent/colonnade.py) → `validate --all-frames` → `animate` | 动画 JSON、逐帧轨迹、参考片 |
| 升桥、转弯、跳跃、组合关节、多机位剪辑 | [关键帧示例](../examples/agent/keyframes.py) → [关键帧与切镜](#关键帧与切镜) | 同一条时间线上的可编辑动画 |
| 写入镜头意图、关键事件，拆成独立参考片 | [镜头语义与独立分镜](#镜头语义与独立分镜) | 每镜 MP4、首尾图和镜内提示词 |
| 摩托车与骑手、汽车与司机 | [6 秒转弯示例](../examples/agent/autorig.py) → [车辆与骑手自动骨骼](#车辆与骑手自动骨骼) | 路径驱动车轮、悬挂与人物 |
| 按物体关系自动排布 | [布局意图](../examples/language/studio.intent.json) → `build --intent FILE`，可加 `--dry-run` 试算 | 布局、约束检查、项目版本 |

## 初始化环境

按 [README 的初始化指南](https://github.com/cillins/Eirru#agent-初始化指南)选择并校验正式版，或使用用户指定的本地版本。默认仅用原生 CLI 和 CPU。无需 Python、图形设备、FFmpeg 或技能安装。随包的 Python SDK 供有需要的建模脚本使用。

用所选 Eirru 根目录和可执行文件的绝对路径设置 `ROOT`、`BIN`，在用户项目目录运行 `"$BIN" --json capabilities`。先确认 `result.modeling.cli.native=true`。每条 CLI 命令都要检查退出码为 0、`ok=true`、`version` 与所选版本一致。根据能力选择一种方式。

**有 `result.initialization.native=true`** 时使用原生初始化。标准目录下可自动定位根目录，程序单独放置时用 `--root` 指定完整的发布包或源码目录。

```sh
"$BIN" --json init --root "$ROOT"
```

每次在当前工作目录新建 `out/init.*/`，通过校验后保留 `shot.json` 和 `receipt.json`。标准输出和回执文件是同一份 JSON。以下字段均位于 `result`。

| 字段 | 用途 |
| --- | --- |
| `frames`、`warnings`、`framing_warnings` | 移门示例应为 96 帧，两类告警均为空数组。示例身份、帧数或告警不符合预期时返回 `INIT_CHECK_FAILED`。 |
| `root`、`bin`、`guide` | Eirru 根目录、可执行程序和本版本的 Agent 建模说明。后续建模复用这些路径。 |
| `cli_modeling`、`modeling`、`sdk` | CLI 上手指南、白模造型指南和可选的 SDK 目录。没有 SDK 时 `sdk` 为 `null`。 |
| `scene`、`receipt`、`preview` | 场景与回执路径。默认 `preview=null`，仅在要求看图时加 `--preview`，使用图形设备渲染第 48 帧。 |

**缺少该能力时（含已发布的 v2.0.0）**，使用包内 JSON，在新的工作目录中执行以下命令。没有 `init` 的版本不返回上述 `result` 字段，按 README 保留程序和说明文件的路径。

```sh
set -e
mkdir -p out
RUN=$(mktemp -d "$PWD/out/init.XXXXXX")
"$BIN" --json model batch "$ROOT/examples/agent/sliding-doors.model.json" --out "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --all-frames > "$RUN/validation.json"
```

读取 `validation.json`，确认 `result.scene_id=sliding-doors`，`result.review.frame_count=96`，`result.review.warnings` 和 `result.review.framing_warnings` 均为空数组。用户已明确要求看图时，可运行 `"$BIN" --json render "$RUN/shot.json" --frame 48 --out "$RUN/preview.png"`。

仅请求初始化时，跳过建模提问，成功后只回复「Eirru 初始化成功」。场景、路径和回执留在本地。失败时检查 `error` 和标准错误，简述原因。不要改用旧版 Python 脚本。用户另有建模或预览要求时，继续完成指定任务。

## 原生 CLI 建模

先看 `eirru --json capabilities` 的 `result.modeling.cli`。`native=true` 表示当前二进制可以独立建模，`operations` 列出 21 个函数，`helpers` 列出 5 个组装命令，`guide` 和 `examples` 分别指向相对于 Eirru 根目录的[用法文档](cli-modeling.zh-CN.md)和示例。旧版本没有 `model` 时，可直接编辑[场景 JSON](../examples/agent/scene.json)，再用 `validate` 校验。`model` 使用米、角度、Y 向上、XZ 地面、+Z 向前。

### 单步、管道与文件

在 Eirru 根目录运行。全局安装的 `eirru` 或初始化时记录的 `bin` 也可以直接用。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
WORK=$(mktemp -d ./out/parts.XXXXXX)
"$BIN" --json model list
"$BIN" --json model list bend
"$BIN" model round-box --size 2,1,3 --radius 0.1 | "$BIN" model bounds --obj -
"$BIN" model box --id beam --center 0,3,0 --size 6,0.28,0.45 --out "$WORK/beam.json"
"$BIN" model bend --obj "@$WORK/beam.json" --angle -26 --as asset --out "$WORK/rib.json"
"$BIN" model opening --shape arch --width 2 --height 2.6 |
  "$BIN" model extrude --outline 6,3 --depth 0.25 --openings - --as scene --out "$WORK/gate.json"
"$BIN" --json validate "$WORK/gate.json"
```

- 命令用 `round-box` 或 `round_box`，标志用 `--yaw-deg` 或 `--yaw_deg`。JSON 参数用 `yaw_deg`。`--angle` 是 `--angle-deg` 的简写。向量支持 `--size 2,1,3` 和 `--size '[2,1,3]'`。多维数组和对象用严格 JSON。布尔标志可以单写 `--closed`，也可传 `--smooth false`。
- 单个参数可以取自 `@文件名` 或 `-`（标准输入，限用一次）。整组参数支持 `--args '{"size":[2,1,3],"radius":0.1}'`、`--args @params.json` 或 `--args -`，另加标志时不能重复指定同一参数。管道上游不要加 `--json`，这样下游直接读到返回值。
- `--as value` 是默认值。`--as asset` 把局部部件封装成 `eirru.asset/1`。`--as scene` 接收可摆放的几何或现成场景。只有路径、测量结果或位姿时，先用扫掠、挤出或带模板的阵列创建实体。
- 省略 `--out` 时标准输出是原始 JSON 值。使用 `--json` 时从 `result.value` 取值。指定 `--out` 只写新文件，`--json` 回执含 `operation`、`steps`、`format`、`bytes` 和 `path`，有协议名时还含 `schema`。`model list` 的清单在 `result.operations` 与 `result.helpers`，`model list OP` 直接返回单个操作的说明。

### JSON 批量执行

以下命令一次完成拉伸、贴面与组合。将 `-` 换成文件路径即可重跑保存的建模步骤。

```sh
"$BIN" --json model batch - --out "$WORK/arch.json" <<'JSON'
{
  "schema": "eirru.model/1",
  "steps": [
    {"id":"door","op":"opening","shape":"arch","width":2,"height":2.6},
    {"id":"wall","op":"extrude","outline":[6,3],"depth":0.25,"openings":{"$ref":"door"}},
    {"id":"span","op":"bounds","obj":{"$ref":"wall"}},
    {"id":"trim","op":"box","size":[{"$ref":"span/size/0"},0.15,0.4]},
    {"id":"cap","op":"place_on","obj":{"$ref":"trim"},"surface":{"$ref":"wall"}},
    {"id":"arch","op":"scene","items":[{"$ref":"wall"},{"$ref":"cap"}]}
  ]
}
JSON
"$BIN" validate "$WORK/arch.json"
```

1. 输入可用上述对象或直接传步骤数组。`model batch plan.json`、`model batch --file plan.json`、`model batch --args @plan.json` 和从标准输入读取等价。每步包含 `op`、可选 `id` 和函数参数。也可写成 `{"id":"block","op":"box","args":{"id":"leg","size":[1,2,1]}}`。同一步内，`args` 和平铺参数二选一。
2. 步骤 ID 唯一且不含 `/`。省略时按顺序取 `step_1`、`step_2` 等。创建部件、资产、实例和场景时，步骤 ID 也作为默认的实体 ID。上例用 `block` 引用结果，部件名为 `leg`。变形与移动保留输入的实体 ID。把原件和副本同时放进一个场景时，用 `prefix` 区分它们。
3. `{"$ref":"wall"}` 取前面步骤的结果。`{"$ref":"span/size/0"}` 用 JSON Pointer 取嵌套字段。`{"$ref":"ring","pluck":"at"}` 逐项提取坐标，可从 `array_radial` 的位姿生成 `sweep_closed` 的路径。引用只读取先前的值，不修改原件。批量文件中的字符串不会触发文件访问、命令或脚本执行。
4. 默认输出最后一步。要同时取多个结果，可在 `steps` 同级写 `"output":[{"$ref":"wall"},{"$ref":"cap"}]`，然后用 `--as asset` 或 `--as scene` 组装。`scene` 步骤自己的 `output` 设置宽、高和渲染通道。
5. 最多 4096 步，输入、单个展开值与输出文件各限 8 MiB，保留的步骤结果总计最多 32 MiB，嵌套深度最多 64 层。整批完成前不写文件。失败时按 `error.path` 修正，例如 `steps[2].obj.$ref` 指第 3 步的对象引用。输入错误退出码为 2，文件读写失败为 4。

### 命令速查

下表参数采用 JSON 字段名。用 `eirru --json model list 操作名` 查看完整签名、形状限制与命令行示例。后面的 Python 签名也可用于核对几何含义和默认值。

| 操作 | 输入及返回值 |
| --- | --- |
| `curve`、`offset` | `points` 插值为路径，`path` 加 `distance` 生成平行边线。均保留二维或三维输入的维数。 |
| `sweep`、`sweep_closed`、`loft` | `profile` 与三维 `path` 生成开放或闭合构件。`loft` 使用一组 `sections`。 |
| `opening`、`extrude`、`revolve` | 生成洞口轮廓，给 `outline` 加 `depth` 及可选 `openings`，或将半径截面 `profile` 旋转成型。 |
| `round_box`、`bevel`、`taper`、`bend` | `size` 与 `radius` 生成圆角盒。对 `obj` 传 `width`、`factor` 或 `angle_deg` 取得倒角、收分或弯曲后的副本。 |
| `transform`、`mirror` | `obj` 围绕 `pivot` 变换，`parts` 围绕 `axis` 的 `about` 坐标镜像。镜像返回部件数组。 |
| `bounds`、`align`、`place_on` | 测量 `obj`，按 `target` 的 `side` 对齐，或落在 `surface`。支撑面可用标高、平顶盒、网格、地形或实例中的 `part`。自定义可调用高度函数只适用于 Python。 |
| `array_along`、`array_grid`、`array_radial`、`scatter` | 沿线、按网格、绕圆或按最小间距布置。省略 `template` 得到 `[{at,yaw_deg},…]`，提供局部部件或实例得到副本，提供资产得到实例。沿线的 `spacing` 与 `count` 二选一。 |
| `box`、`rod` | 创建局部部件。传 `size` 和可选 `center` 或传 `start`、`end`、`diameter`。局部形状支持 `id`、`tint`、`tone` 和 `detail`。 |
| `asset`、`instance` | `parts` 可混合部件和部件列表，`anchors` 可定义位置。`asset` 加 `at`、`yaw_deg`、`scale`、可选 `anchor` 得到实例。 |
| `scene` | `items` 可混合部件、资产、实例、普通场景物体和上述各项的数组。局部部件自动合成资产，资产自动放在原点。省略相机时按当前几何取景。提供 `timeline` 则生成动画，动画可选 `terrain`。运动镜头建议显式设置 `camera`。 |

## 先出第一张图

以下是独立的建模示例，按需运行。在 Eirru 根目录用同一个 Shell 顺序执行命令。若使用自定义构建目录，用初始化时记录的 `bin` 替换前两行的路径选择。源码首次使用时先运行 `cargo build --release --locked --bin eirru` 构建 CLI。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
RUN=$(mktemp -d ./out/model.XXXXXX)
cp examples/agent/scene.json "$RUN/scene.json"
"$BIN" --json validate "$RUN/scene.json"
"$BIN" --json render "$RUN/scene.json" --appearance director --out "$RUN/view.png"
```

预期 `result.object_count=5`，`result.projections[0].in_frame=true`。打开 `result.path` 指向的 960 × 540 PNG，人物应在左，长椅在右。试着把 `actor.feet[0]` 从 `-0.45` 改到 `0.35`，保留相机并换一个 PNG 文件名再渲染。人物的 `feet_px[0]` 应增大。

## 场景字段速查

坐标为右手系 `[x,y,z]`，单位米，Y 向上，XZ 为地面，局部正前方为 +Z。绕 Y 轴的 `yaw_deg=90` 将 +Z 转向 +X。地面要显式建模。盒底贴地时 `center.y = 地面高度 + size.y / 2`。模板地板中心高 −0.1 米、厚 0.2 米，顶面恰好在 Y=0。

| 字段 | 规则 |
| --- | --- |
| `schema` | 静帧 `director.scene/0.3`，动画 `director.animation/0.3`。带 `mesh` 的场景需要 1.3.0 或更高版本的 CLI。2.0.0 沿用这两种格式，多场景编排另用 [`eirru.compose/1`](compose.zh-CN.md)。 |
| `id`、`revision`、`seed` | 非空场景名、无符号整数版本和种子，三项都要写。 |
| `objects` | 必填数组，可为空。物体均需 `id` 与 `kind`。ID 保持唯一，便于改动和跟拍。 |
| `kind="box"` | 必填 `center` 和 `size`，后者为局部 X、Y、Z 的完整正边长。可加 `yaw_deg`、`tone`、`profile`。1.1.0 起支持 `rotation_deg`、`tint`。 |
| `kind="mannequin"` | 必填 `feet`、`height`、`forward`。分别为双脚中点、正身高、朝向向量。 |
| `kind="car"` | 必填 `ground`、`size`、`forward`。分别为车底中心的地面投影、[宽,高,长]、车头朝向。人物和车辆的朝向都须有非零水平分量。 |
| `instances` | 可选数组，放置程序化组合体。每项含 `id`、`asset`、`at`，可选 `yaw_deg`、正数 `scale` 和 `label`。 |
| `camera` | 必填 `eye`、`target`、`up`、`fov_y_deg`、`near`、`far`。目标与视点不同，视线与上向量不平行。垂直视场角在 0° 和 180° 之间，`0 < near < far`。正俯拍可用 `up=[0,0,-1]`。 |
| `output` | 必填 `width`、`height` 和 `pass:"clay"`。通过 CLI 的 `--appearance` 选外观。 |
| `timeline`、`terrain` | 仅用于动画。必须有时间线，坡面按需提供。 |

`box` 默认长方体。可选轮廓为 `cylinder`（沿 Y 的圆柱或椭圆柱）、`sphere`、`narrow_top`、`narrow_base`、`leaf`。圆柱的 X、Z 尺寸为直径。`tone` 为 0 到 1 的线性灰度，使用 `--appearance clay` 查看。默认 `director` 用球头和柱身表达走位，按场景分配色调。其他可选值为 `action`、`pose`、`minimal`、`structure`。

## 用 Python 批量建模

本节是可选的 SDK 示例。纯 CLI 工作流可跳到[动画与导出](#动画与导出)，无需准备 Python 环境。

[Python 模块](../sdk/python/eirru.py) 只用 Python 3.10+ 标准库。下面沿用前面的 `RUN`，把柱廊生成器复制到修改过的场景旁边。也可以直接在原始模板上试运行。每次写入请选择新文件。

```sh
cp examples/agent/colonnade.py "$RUN/colonnade.py"
PYTHONPATH=sdk/python python3 -B "$RUN/colonnade.py" "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --time 2 --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/shot.json" --frame 48 --out "$RUN/middle.png"
```

原始模板加上 5 组各 7 个部件的门柱，`object_count` 应为 40。`check.json` 中的 `result.instances` 有 5 项。修改 `portal(span=5.2)` 的实参即可一次改变所有门柱间距。动画里 `walk.to` 固定了终点，平移整条路线时同步修改起点和终点。

先运行 `"$BIN" --json capabilities`，按 `result.modeling.python` 逐个确认需要的函数。`b` 指 `eirru.Builder`，例如 `b.sweep_closed` 在回执里叫 `Builder.sweep_closed`。1.2.0 只列出开放扫掠、放样、沿线排列、镜像和贴地。含 `mesh` 的场景需要列表中含 `Builder.extrude` 的 CLI。使用同一目录的 CLI 和整个 `sdk/python`。签名中的 `*` 表示后面的参数必须写名称。

### 基本造型与资产

| Python 接口 | 用法 |
| --- | --- |
| `@eirru.asset(id, *, label, version=1, tags=())` | 装饰 `def portal(b, *, span=4.6): ...`。调用 `portal()` 获取含参数和几何的 `eirru.asset/1` 字典。参数支持数值、字符串和布尔值。 |
| `b.box(center, size, *, id=None, yaw_deg=0, profile=None, tone=None, …)` | 加入局部部件。`id` 可自动生成。用 `b.extend(parts)` 加入一组局部部件。 |
| `b.rod(start, end, diameter, *, id=None, tone=None, tint=None, detail="core")` | 连接两个不同端点的圆柱，适合扶手、车轴和手臂。 |
| `b.sweep(profile, path, *, up=(0,1,0), sides=16, closed=False, …)` | 沿三维折线扫掠。数字表示直径，二元组表示矩形全宽和全高。 |
| `b.loft(sections, *, axis="y", profile="rect", sides=16, …)` | 连接一组矩形或椭圆截面。每行填轴向位置、两个全尺寸，可再加两个横向偏移。 |
| `b.extrude(outline, depth, *, axis="z", at=(0,0,0), openings=(), …)` | 挤出二维轮廓，或用 `(宽, 高)` 创建底边在 0 的墙。厚度向轴两侧各分一半。沿 Z、Y、X 挤出时，分别输入 XY、XZ、YZ。 |
| `eirru.opening(shape="rect", *, center=None, width=None, height=None, radius=None, sides=48)` | 返回二维洞口轮廓，传入 `openings=door` 或 `openings=[door, window]`。`rect` 与 `arch` 用全宽、全高，`circle` 用半径。中心默认让底部贴零。 |
| `b.revolve(profile, *, axis="y", at=(0,0,0), sides=32, closed=False, smooth=True, …)` | 将 `(半径, 轴向位置)` 截面绕轴旋转一周。开放截面封到轴心，中空体用 `closed=True`。 |
| `eirru.curve(points, *, steps=8, closed=False)` | 返回逐个穿过控制点的二维或三维点列。`steps` 是每段的采样间隔数。 |
| `eirru.offset(path, distance, *, miter_limit=4)` | 返回等距边线。三维路径在 XZ 平面偏移，保留每个点的 Y。朝 +Z 时正值向 +X，负值向 −X。 |
| `eirru.array_along(path, *, spacing=None, count=None, yaw_offset=0)` | 间距和数量二选一。按三维弧长返回一组可直接传给 `instance(..., **pose)` 的位置和朝向。 |
| `eirru.mirror(parts, axis="x", *, about=0, prefix="mirror_")` | 返回镜像部件副本。用 `b.extend(...)` 加入原组合。 |
| `eirru.place_on(surface, obj, *, part=None, gap=0)` | 按曲面、平顶盒、地形、固定高度或高度函数摆放。用 `part="deck"` 选中实例内的桥面。返回保留 XZ 和朝向的副本。 |
| `b.anchor(name, position, *, yaw_deg=0)` | 定义局部锚点及朝向。 |
| `eirru.instance(definition, id, *, at=(0,0,0), yaw_deg=0, scale=1, label=None, anchor=None, detail="core")` | 返回放入 `instances` 的独立快照。指定 `anchor` 会让该点落在 `at`。生成后的 JSON 中 `at` 是反算出的实例原点。 |
| `eirru.write(path, document, *, compact=False)`、`eirru.read_asset(path)` | 写入新 JSON 文件，或读取局部资产。读取后仍用 CLI 做完整校验。 |

场景内嵌资产快照。改变形状应重新调用生成器。手写 `asset.parts` 时每项使用 `id`、`center`、`size` 与可选轮廓、灰度、摆角，省略 `kind`。不要占用展开后的 `实例ID.部件ID`。需要取回组合体时用 `asset extract "$RUN/shot.json" --instance bay_0 --out "$RUN/portal.json"`。

开放扫掠与放样保存 `surface.rings`。闭合扫掠、圆角盒、挤出、旋转成型及空间形变使用归一化到局部包围盒的 `mesh.vertices` 和三角形索引 `mesh.triangles`。部件支持 `id`、`tone`、`tint`、`detail`，`profile`、`surface`、`mesh` 三者互斥。用生成器修改轮廓并重新写出场景，点多时可用 `eirru.write(path, scene, compact=True)`。尺寸、上限和组合方法见[白模建模指南](modeling.zh-CN.md)。

### 整组定位与排列

`transform` 和 `align` 都返回副本。对一组物体操作时直接传列表，整组共用一个支点或包围盒。保留原组时给新组不同的 `prefix`，避免 ID 重复。

| Python 接口 | 用法 |
| --- | --- |
| `eirru.transform(obj, *, translate=(0,0,0), rotation_deg=(0,0,0), yaw_deg=0, scale=1, pivot=(0,0,0), prefix="")` | 围绕 `pivot` 等比缩放，按 Z、X、Y 旋转，最后平移。`scale` 必须为正，`yaw_deg` 叠加到 Y 角。人物和车辆只绕 Y 轴旋转。 |
| `eirru.bounds(obj)` | 返回沿坐标轴的 `min`、`max`、`center`、`size`，每个值按 XYZ 排列。部件和资产用局部坐标，实例用世界坐标。传非空列表可测整组。 |
| `eirru.align(obj, target, side="center", *, axes=None, gap=0, outside=False)` | 默认三轴居中，`axes="xz"` 保持高度。贴边用 `left/right`、`bottom/top` 或 `back/front`。贴边时省略 `axes`，`outside=True` 贴外侧，正 `gap` 留空。 |
| `eirru.array_grid(template=None, *, rows, columns, spacing, layers=1, center=(0,0,0), yaw_deg=0, prefix="grid_")` | 列沿 X，行沿 Z，间距为 `(dx,dz)`。多层用 `(dx,dy,dz)`。`yaw_deg` 使整组绕中心旋转。 |
| `eirru.array_radial(template=None, *, count, radius, center=(0,0,0), start_deg=0, sweep_deg=360, facing="out", yaw_offset=0, prefix="radial_")` | 在 XZ 平面从 +Z 向 +X 计角。整圈不重复首点，局部圆弧含两端。朝外、朝内、沿切线和固定朝向分别用 `out`、`in`、`tangent`、`fixed`。 |
| `eirru.scatter(template=None, *, count, size, min_distance, center=(0,0,0), seed=0, yaw_range=(0,360), prefix="scatter_")` | 在 `(宽, 深)` 的 XZ 区域内按原点间距散布。相同参数和整数种子复现位置与朝向。无法排满时抛出 `ValueError`。 |

三种排列都根据 `template` 决定返回值。

| 传入什么 | 返回什么 | 接到哪里 |
| --- | --- | --- |
| 省略模板 | 每项含 `at`、`yaw_deg` 的列表 | `eirru.instance(asset, id, **pose)`，或取 `pose["at"]` 做路径 |
| 资产定义，如 `chair()` | 每个位置一份独立实例 | `scene.setdefault("instances", []).extend(items)` |
| 局部部件或部件列表，如 `beam.parts` | 展平的局部部件副本 | 在资产生成器内调用 `b.extend(items)` |
| 已有实例或实例列表 | 绕原点旋转后平移的实例副本 | 保留模板相对原点的偏移，加入 `instances` |

**示例 · 为两排座凳留出 2 米净宽。** 下方 Python 片段可各自保存为脚本，从 Eirru 根目录用 `PYTHONPATH=sdk/python python3 -B 脚本名.py` 运行。

```python
import math
import eirru as e

@e.asset("stool", label="圆角座凳")
def stool(b):
    b.round_box((0, 0.21, 0), (0.52, 0.42, 0.52), 0.05, segments=2)

lane = {"center": [0, 0, 0], "size": [1.8, 0.01, 6]}
row = e.array_grid(stool(), rows=5, columns=1, spacing=(0, 1.1))
right = e.align(row, lane, "right", outside=True, gap=0.1)
left = e.transform(right, pivot=lane["center"], yaw_deg=180, prefix="west_")
width = e.bounds(right)["min"][0] - e.bounds(left)["max"][0]
assert math.isclose(width, 2.0)
print(len(left + right), round(width, 2))
```

输出 `10 2.0`。过道盒子只用来定位，向场景的 `instances` 加入 `left + right` 即可。完整机位和过道示例见[候机厅](modeling.zh-CN.md#候机厅和圆亭)。

### 倒角、形变与闭合扫掠

`b.round_box` 和 `b.sweep_closed` 直接往 `b.parts` 追加一个部件，返回 `None`。`bevel`、`taper`、`bend` 返回副本。先对局部部件或整份资产做形变，再调用 `instance` 或排列函数。

| Python 接口 | 用法 |
| --- | --- |
| `b.round_box(center, size, radius, *, segments=3, id=None, yaw_deg=0, rotation_deg=None, tone=None, tint=None, detail="core")` | 给完整外尺寸，圆角向内收。半径为正且不超过最短边的一半。 |
| `eirru.bevel(obj, width, *, segments=1)` | 接受普通局部盒体、盒体列表或二维简单多边形。1 段切平角，多段做圆角。二维结果可交给 `b.extrude`。 |
| `eirru.taper(obj, factor, *, axis="y")` | 从轴向最小端到最大端渐变横截面。`factor=0.7` 让末端缩到 70%，沿 Y 时也可给 `(X 比例, Z 比例)`。 |
| `eirru.bend(obj, angle_deg, *, axis="x", toward="y", segments=24)` | 按整组跨度弯曲。默认沿 X，正角向 +Y 抬高两端，负角压低两端。`axis` 与 `toward` 必须不同。 |
| `b.sweep_closed(profile, path, **options)` | 等价于 `b.sweep(profile, path, closed=True, …)`。至少三个不同的三维点。截面、`up`、`sides` 和外观参数同 `sweep`。接缝处没有端盖。 |

**示例 · 8 根柱子托住一圈连续的梁。** 先把柱脚和柱身放进同一个局部坐标系，再用同一半径布柱、取环梁路径。柱顶高 3 米，梁中心高 3.12 米、厚 0.24 米，梁底恰好落在柱顶。

```python
import eirru as e

@e.asset("portico", label="环形柱廊")
def portico(b, *, radius=3.0):
    post = e.Builder()
    post.box((0, 0.1, 0), (0.6, 0.2, 0.6), id="base")
    post.box((0, 1.6, 0), (0.4, 2.8, 0.4), id="shaft", profile="cylinder")
    base, shaft = post.parts
    column = [e.bevel(base, 0.04), e.taper(shaft, 0.7)]
    b.extend(e.array_radial(column, count=8, radius=radius, facing="in"))
    poses = e.array_radial(count=48, radius=radius, center=(0, 3.12, 0))
    b.sweep_closed((0.55, 0.24), [p["at"] for p in poses], id="ring")

frame = portico()
print(len(frame["parts"]), round(e.bounds(frame)["max"][1], 2))
```

输出 `17 3.24`，即 8 对柱脚与柱身加 1 根环梁。用 `e.instance(frame, "hall")` 放置整组。

**另外两种常用改法**

- [拱形顶梁](modeling.zh-CN.md#先做单件的轮廓再成组摆放)用 `rib = e.bend(beam.parts, -26, axis="x", toward="y")` 弯曲局部直梁，再用 `b.extend(rib)` 把结果加入资产。`beam.parts` 仍保留直梁。
- [圆亭树群](modeling.zh-CN.md#圆亭与树群)用 `trees = e.scatter(count=25, size=(32, 9), center=(0, -0.54, -11.8), min_distance=2.7, seed=23)` 取位置。取 `trees[0]["at"]` 得第一棵树的根部坐标，`min_distance` 只约束树根间距。

## 动画与导出

下面的 `shot.json` 可直接使用初始化时生成的移门动画。也可以在 Eirru 根目录沿用前面的 `BIN` 和新建的 `RUN`，运行 `"$BIN" --json model batch examples/agent/sliding-doors.model.json --out "$RUN/shot.json"`。已有动画时直接使用其路径。

`timeline` 必填 `fps`、`duration_s`，可加 `clips`、`camera`、`preview_s`。有动作、物体关键帧或移动摄影机时才可导出动画。`clips` 中每项要有唯一 `id`、`target`、`action`、`start_s`、`end_s`。同一目标的片段可首尾相接，不能重叠。时间单位为秒。

- 人偶用 `walk`、`shuffle` 加绝对终点 `to`，`turn` 加新 `forward`，`stop` 或 `idle` 原地停留。
- 盒子、车、组合实例用 `move` 加绝对终点 `to`。车沿车头方向水平行驶。组合实例取根 ID，整组平移到新原点。要在同一段中改变朝向、高度或缩放，可用下方的 `transforms`。
- 顶层 `camera` 决定初始构图。`timeline.camera` 可省略或选 `{"mode":"fixed"}`、`{"mode":"follow","subject":"actor","lag_s":0.1}`、`{"mode":"dolly","distance_m":1}`、`{"mode":"orbit","degrees":45}`。纯推拉或环绕可用空 `clips`。
- `--frame` 从 0 开始，与 `--time` 互斥。示例为 4 秒 × 24 fps，编码帧为 0 至 95。用 `--time 4` 单独检查精确终点。

```sh
"$BIN" --json animate "$RUN/shot.json" --out "$RUN/movie"
"$BIN" --json prompt "$RUN/shot.json" --short
```

`result.directory` 下的 `reference.mp4` 是原速片，`prompt-short.txt` 是配套提示词，`trajectory.jsonl` 记录逐帧轨迹。MP4 需要偶数宽高、支持 libx264 的 FFmpeg 和 ffprobe。只需帧序列可加 `--frames-only`。只检查构图时用 `render` 即可。

## 关键帧与切镜

使用 1.1.0 或以上版本的 CLI。运行 `"$BIN" --json capabilities`，确认 `result.keyframes.schema` 为 `director.animation/0.3`。可直接在 JSON 中编写关键帧。以下 3 秒升桥示例使用可选的同版 Python SDK，沿用上面的 `BIN` 和 `RUN`。

```sh
PYTHONPATH=sdk/python python3 -B examples/agent/keyframes.py "$RUN/lift.json"
"$BIN" --json validate "$RUN/lift.json" --all-frames --frame 27 > "$RUN/lift-check.json"
"$BIN" --json animate "$RUN/lift.json" --appearance clay --out "$RUN/lift"
```

预期 `result.timeline.frame_count=72`，`cuts_s=[1.125]`。第 27 帧切到第二个机位。原始场景和完整生成器见 [keyframes.py](../examples/agent/keyframes.py)。

下面以两个盒体示意如何在 `director.animation/0.3` 中给桥面和栏杆写轨道。假设顶层已定义相机、输出与其他场景字段。桥面从原点沿 −Z 伸出，栏杆底座在桥面的局部坐标中。

```python
from eirru import camera_key, key, track

scene["objects"] = [
    {"kind": "box", "id": "deck", "center": [0, -0.1, -3], "size": [5, 0.2, 6]},
    {"kind": "box", "id": "bar", "center": [-1, 0.45, -5], "size": [2, 0.1, 0.1]},
]
scene["timeline"] = {
    "fps": 24, "duration_s": 3,
    "transforms": [
        track("deck", [key(0), key(2, rotation_deg=[22, 0, 0])], pivot=[0, 0, 0]),
        track("bar", [key(0, interpolation="smooth"), key(1, rotation_deg=[0, 0, 90])],
              parent="deck", pivot=[-2, 0.45, -5]),
    ],
    "camera": {"mode": "keyframes", "keys": [
        camera_key(0, [9, 4, 1], [0, 0, -4]),
        camera_key(1, [7, 2, -3], [0, 0.6, -5]),
        camera_key(1.125, [-5, 2.3, -11], [0, 1, -5], cut=True, fov_y_deg=38),
    ]},
}
```

- **对象与层级**　`track(target, keys, parent=..., pivot=...)` 生成 `timeline.transforms` 的一项。目标可用盒子、车或整个实例的 ID。一个目标只写一条轨道，不能同时绑定 `clips`。父级可以是其他轨道或已绑定的骨骼实例，顺序不限，不能成环。`track("child", parent="root")` 会补一帧静止的局部姿态。需要独立动作的部件拆成不同实例。内置人偶继续用动作片段和脚底 IK。
- **转轴与坐标**　`pivot` 指定初始转轴所在的点，默认取 `center`、`ground` 或实例 `at`。`key(time_s, at=..., rotation_deg=..., scale=1, visible=True)` 的 `at` 指定该点的新位置。根轨道在世界空间，子轨道在父级转轴为原点的局部空间，继承父级旋转、缩放和显隐。每一帧关键姿态独立，省略 `at` 回到初始转轴位置，省略角度回到零增量，缩放为正数且各轴相同。
- **角度与形体**　`rotation_deg=[俯仰X, 偏航Y, 滚转Z]` 遵循右手系，按 Z、X、Y 的顺序作用。角度逐分量插值，0 到 720 会转两圈。轨道变换作用于原有形体。静态 `box` 和 `b.box` 也可指定 `rotation_deg`，再叠加 `yaw_deg`。`profile="sphere"` 以三轴尺寸为直径创建球或椭球。`tint=[r,g,b]` 为 0 到 1 的线性乘色，在 `clay`、`director`、`action` 中生效。
- **时钟与切镜**　每条轨道至少一个关键帧，时间严格递增，可从 0 到 `duration_s`，首尾之外保持最近姿态。左侧关键帧的 `interpolation` 控制下一段，支持 `linear`、`smooth`、`step`。显隐到点切换。摄影机用 `camera_key(time_s, eye, target, up=..., fov_y_deg=..., cut=True)`，缺省的上向量和视场角取顶层相机。新机位设置 `cut=True` 时，前一个机位一直保持到切点，视线不会扫过两个机位之间的空间。剪辑点、闪光等短事件推荐按零基帧号除以帧率生成。
- **检查**　`result.timeline` 给出 `transform_targets`，关键帧摄影机另有 `camera_key_count` 和 `cuts_s`。读取 `sample.motions[]` 或 `trajectory.jsonl` 中的 `position`（对象原点）和 `transform`（世界转轴、相对初始姿态的四元数 `rotation_xyzw`、缩放倍数和可见性）。隐藏时 `screen_center_px` 为 `null`。轨迹密集时用 `eirru.write(path, scene, compact=True)` 减小文件。

## 车辆与骑手自动骨骼

先运行 `"$BIN" --json capabilities`，确认有 `result.autorig`。可直接用 CLI 校验和渲染[运河追车 JSON](../examples/canal-chase/canal-run.json)。下面的[6 秒双车生成器](../examples/agent/autorig.py)是可选的 SDK 示例，使用同版的 `sdk/python/eirru.py` 和 `eirru_rig.py`。

```sh
PYTHONPATH=sdk/python python3 -B examples/agent/autorig.py "$RUN/bend.json"
"$BIN" --json validate "$RUN/bend.json" --frame 56 --all-frames > "$RUN/bend-check.json"
"$BIN" --json animate "$RUN/bend.json" --appearance clay --out "$RUN/bend"
```

在已有的 `director.animation/0.3` 场景中调用一次 `autorig`，它会写入 `instances` 和 `timeline.rigs`，同时返回各部件的实例 ID。下例需要至少 3 秒的时间线。

```python
import eirru as e

ids = e.autorig(
    scene, "bike", kind="motorcycle",
    path=[e.drive_key(0, [0, 0, 0]),
          e.drive_key(1.5, [-1.2, 0, -12]),
          e.drive_key(3, [0, 0, -24])],
    controls=[e.rider_key(0), e.rider_key(1, look_deg=-55),
              e.rider_key(2, tuck=0.6), e.rider_key(3)],
)
# 如已有名为 bag 的实例，可把它固定到后座。
# scene["timeline"].setdefault("transforms", []).append(
#     e.track("bag", [e.key(0, at=[0, 1.05, 0.78])], parent=ids["body"]))
```

| 要做的事 | 传入的参数 |
| --- | --- |
| 换成汽车或只要车 | `kind="car"` 或 `kind="motorcycle"`。默认有一个身高 1.8 米的乘员。用 `height_m=None` 去掉乘员，并省略 `controls`。 |
| 安排行驶 | `drive_key(time_s, at)` 以米指定两轴之间的路面参考点。车头朝局部 −Z，右侧为 +X，上方为 +Y。通常自动推断朝向和坡度。倒车、漂移或跨坡可逐点指定 `yaw_deg`、`pitch_deg`。每个可选角度须全程提供或全程省略。 |
| 保留指定侧倾 | 先看 `capabilities` 的 `result.autorig.drive_fields` 是否包含 `bank_deg`。例如 `drive_key(0, [0, 0, 0], bank_deg=-12)` 让车身向右倾 12°。绕本地 +Z 旋转，正值朝左。角度须在 −90° 和 90° 之间，不含端点，每个路径点都要给出。整条路径省略此字段时按转弯自动侧倾。转向、悬挂和四肢仍由引擎求解。 |
| 飞跃和慢动作 | 自行给出轨迹高度。离地段的每个点加 `airborne=True`，到着地点改回默认值。升格可给每个点加递增的 `motion_s` 表示实际运动时间，例如播放 1 秒对应运动 0.2 秒。切镜和人物提示仍用播放时间 `time_s`。 |
| 回头、趴低、躲闪 | `rider_key(time_s, look_deg=0, tuck=0, duck=0)` 为完整姿态提示，默认平滑插值。视线左右各 180°，正值向左。骑手俯身用 0 到 1，侧避用 −1 到 1，正值向右。首个动作前先放一个中性提示。 |
| 单手离把再握回 | 在某个提示中加 `right_hand=e.hand_goal([0.42, 1.24, 0.18], rotation_deg=[0, -45, 0])`。坐标相对车架，`weight` 从 0（跟随握把）到 1（跟随目标）。下一提示省略该手就会重新握把。左手同理。用 `parent=ids["palm_r"]` 绑定道具。 |
| 换模型与调整坐姿 | `parts` 用部件名映射到 `eirru.asset/1` 字典，`names` 可替换生成的子实例 ID。`mounts` 用车身局部坐标覆盖 `seat`、`steering`、`grip_l/r`、`foot_l/r`、车轮轮心和摩托车的 `rear_pivot`。例如 `mounts={"seat": [0, 0.97, 0.28]}`。 |

**查结果。** `result.timeline.rigs` 给出绑定表。`result.poses.rigs` 和导出的 `poses.jsonl` 给出世界坐标关节、车速、侧倾角、轮角、接触点、悬挂压缩量与乘员数据。离地时 `wheels[].contact` 为 `null`。`rider.grip_weight` 的 1 表示手锁在握把上。手脚数据按左、右排列。残差超过 5 毫米时，`validate --all-frames` 的 `result.review.warnings` 会报告 `RIG_HAND_OUT_OF_REACH` 或 `RIG_FOOT_OUT_OF_REACH`。优先调整坐垫、脚踏、握把和手势目标，引擎保持骨长不变。

**自定义刚性部件。** `target` 是车身 ID，`bones` 将其余骨骼名映射到实例 ID。所有绑定实例以原点、单位缩放和零偏航建模。两类车都有 `steering`。摩托车有 `front_wheel`、`rear_wheel`，可配 `front_fork` 和 `swingarm`。汽车有 `front_left`、`front_right`、`rear_left`、`rear_right`。车轮以 X 为轴，轮心锚点的 Y 值为半径。人物有 `pelvis`、`torso`、`head` 和左右各一组 `upper_arm`、`forearm`、`palm`、`thigh`、`shin`、`boot`，左右后缀分别为 `_l` 与 `_r`。四肢长段沿局部 +Y 从 0 建到 1，由引擎缩放到骨长。每个实例只能由一种控制器驱动。

此功能适用于分件白模。道路、坡面与飞跃路线由场景作者给定，暂不提供任意网格蒙皮、地形碰撞检测或交通模拟。

两套 30 秒工程都能直接交给 `validate --all-frames` 和 `animate`。[20 镜工程](../examples/canal-chase/canal-run.json) 以路线计算侧倾，可用 `--frame 563` 观察飞跃。[15 镜工程](../examples/canal-chase/undertow.json) 沿用 Blender 机位和摩托车侧倾曲线，用 `--frame 259` 看右手脱把、`--frame 544` 看过船。命令行从第 0 帧计数。两套场景均可用 [check.py](../examples/canal-chase/check.py) 检查原始调度的导出目录。

## 镜头语义与独立分镜

同一场景中的机位切换跟随 `timeline.camera.keys`。如需重排或复用某一镜、剪入其他场景，用 [`compose`](compose.zh-CN.md) 的 `shots[].shot` 选取从 1 开始的源镜头。视频参考默认省略 `shots[].transition`，对应 `result.composition.default_transition="cut"`。仅在用户明确要求时在进入镜头上设置 `dissolve` 或 `fade_black` 和 `duration_s`。复用带转场的编排做硬切参考时，加 `--cuts-only`。逐镜生成可加 `--split-shots`。

用 `--dry-run` 核对 `result.overlap_frames` 和总时长，硬切版重叠为 0。从 `result.shots[].transition.preview_frames` 选一个成片帧号，执行 `eirru --json compose PLAN --frame N --out preview.png`。如使用 `--cuts-only`，试算、预览、成片都要带上。硬切首帧的 `result.shots` 只含新镜头，重叠区内可查 `result.transition.weights`。见[转场预览示例](compose.zh-CN.md#单帧预览转场)。

先看 `"$BIN" --json capabilities` 的 `result.shots` 和 `result.detail`。基础模型只表达构图、轮廓、运动、接触和遮挡。Agent 依据用户给的故事为动作写明动机与结果。程序根据实际剪辑编排文字，不依赖网络或额外的语言模型。

[三秒升桥](../examples/agent/keyframes.py) 是完整例子。在 24 fps 的时间线上，第 2 镜由 `camera_key(1.125, ..., cut=True)` 开始。以下代码把落地时点标到整片第 56 帧，对应镜内第 29 帧。

```python
doc["timeline"]["shots"] = [
    eirru.shot_cue(0, "栏杆升起，汽车沿抬高的桥面加速", subjects=["arm", "deck", "car"]),
    eirru.shot_cue(27, "从对岸跟拍汽车越过水面", subjects=["car", "bank"],
                   events=[(56, "车轮落地")], highlight=True),
]
```

- **时钟**　`start_frame` 从 0 开始，首镜为 0，后续取新机位实际出现的第一帧。硬切与前段的 `step` 都会分镜。两个切点之间没有可见帧时不产生空片。校验回执 `timeline.shots` 给出含起点、不含终点的范围。使用播放时钟，不使用升格动作时间 `motion_s`。
- **切镜精度**　建议先定帧号，再用 `time_s = start_frame / fps` 填新机位的关键帧。24 fps 的第 82 帧写成 `3.4166667` 或 `3.416667` 都能对齐。与正整数帧时刻相差不超过 0.5 微秒的秒数会归到该帧，切镜、可见性和取样使用同一时钟。真正落在两帧之间的切点仍从下一个可见帧算起。`INVALID_SHOT` 会给出最近的合法起始帧。负时间、归一后重复或倒序的关键帧仍会报错。
- **意图**　`intent` 用一句话描述该镜的主要关系。把只出现一瞬的结果单独填入 `events`。输入事件用整片帧号，按时间排序，必须落在本镜内。意图和事件各限 1 到 512 个单行可打印字符。`subjects` 可省略，填写时必须引用不同的物体或实例 ID。改切点后须同步修改标注，错误会指向 `timeline.shots[i]` 中的相应字段。
- **提示词**　可以只标注部分镜头。未标注时按实际片段和骨骼控制推断回头、脱把、俯身、侧倾、腾空和落地等动作，不臆测道具用途。设置任意 `highlight=True` 后，整片短提示词只汇总重点镜头，完整提示词保留所有镜头。`prompt --frame N` 优先给出该帧事件，其余帧使用本镜意图。标注只解释动作，不会自动驱动几何。
- **外观**　`Builder.box`、`Builder.rod` 和 `eirru.instance` 都支持 `detail`。默认 `core` 在所有档位保留，`action` 只在动作和完整白模出现，`decor` 仅在 `clay` 出现。实例和部件都应满足当前档位。可把轮胎、桥面与决定剧情的玻璃裂纹留作核心，把轮辐标为动作细节，窗带和车身条纹标为装饰。导演白模另将自动骨骼乘员简化为球头和柱身，持物或有手势时保留手臂，腿部挂有道具时保留双腿。显示策略不改变锚点、骨骼或轨迹。

```sh
mkdir -p out
RUN=$(mktemp -d ./out/shots.XXXXXX)
PYTHONPATH=sdk/python python3 -B examples/agent/keyframes.py "$RUN/lift.json"
"$BIN" --json validate "$RUN/lift.json" --all-frames
"$BIN" prompt "$RUN/lift.json" --shot 2
"$BIN" --json animate "$RUN/lift.json" --split-shots --appearance director \
    --note "清晨薄雾，保持车辆外观连续。" --out "$RUN/film"
```

`--shot N` 从 1 开始，和 `--frame`、`--time` 互斥。也可使用 `reference --video --split-shots`。整片保留原有文件，新增 `shots/01/`、`shots/02/` 等目录。每镜有独立的 `reference.mp4`、`first.png`、`last.png`、`prompt.txt`、`prompt-short.txt` 和 `prompt.json`。在 `animate` 上使用 `--frames-only` 可跳过视频，连续 PNG 仍在整片的 `frames/` 下共享。清单中各镜 `paths` 相对于整片根目录，`decoded_stream` 是该镜独立解码的结果。全部成功后才会写出根目录的 `manifest.json`。

`manifest.json` 中的 `shots[].cue.events[].frame` 仍是全片帧。单镜 `prompt.json` 的 `events[].frame` 和 `time_s` 从本镜 0 开始。整片的 `prompt.json` 以 `segments` 保存全局时间，`shots` 提供各镜局部文案。无标注且没有切镜时，保留原有单镜动作分段和提示词格式。

### 检查主体是否完整入画

把需要看全的主体 ID 放进源动画每一镜的 `timeline.shots[].subjects`，例如 `["jet"]`。引擎检查实例的可见部件、子物体和绑定的骨骼。未列主体时依次取跟拍或环绕目标、唯一的运动主体、场景中唯一的物体。多主体场景没有明确目标时，主动标注该镜，避免漏检。校验和渲染使用相同的 `--appearance`。

`validate --all-frames` 返回 `result.review.framing_warnings`。`validate --frame N`、`validate --time T` 与直接渲染动画文件的 `render --frame N` 返回该次取样的 `result.framing_warnings`。`animate` 在回执和 `manifest.json` 中保留全片的 `framing_warnings`，有出画时也写入 `validation.json`。每镜按主体和告警类型汇总，帧号从 0 开始。

- `PARTIAL_OUT_OF_FRAME` 表示部分出画，`OUT_OF_FRAME` 表示整体出画。`first_frame` 和 `last_frame` 是首次和末次出现的帧，均含该帧。`affected_frames` 只统计实际命中的帧，中间可能有间断。
- 先看 `worst_frame`。`part` 给出该帧越界最远的部件，`edges` 列出该帧涉及的边。`overflow_px` 是最远越界像素，仅触及近、远裁剪面时为 `null`。例如翼尖越过左边缘，可先拉宽该镜头的视野，再用同一批帧检查。
- 系统按摄影机投影检查几何。曲面和网格使用实际顶点，导演人物用球头和柱身，关节人偶检查骨架关键点，内置汽车按定向车身范围估算。遮挡另看 `review.warnings` 和预览图。刻意的特写、进出画可保留，告警不改变机位或阻止导出。

## 让 Agent 判断结果

CLI 加 `--json` 后从 stdout 读一行 JSON，先检查退出码与 `ok`。成功读 `result`，失败读 `error.code`、`error.path` 和 `error.message`。保留 stderr 诊断。`validate` 只需 CPU，`doctor` 可探测图形设备。

| 信号 | 下一步 |
| --- | --- |
| `projections[].in_frame` | 头脚投影是否入画。像素原点在左上角，X 向右、Y 向下。入画仍可能被挡，检查实际 PNG。 |
| `review.framing_warnings` | 动画加 `--all-frames`。按 `shot`、`target` 和 `part` 定位出画部件，复看 `worst_frame`。 |
| `review.warnings` | 仅动画加 `--all-frames`。检查 `OUT_OF_FRAME`、`CAMERA_INTERSECTION`、`POSSIBLE_OCCLUSION`，抽看对应帧，保留有意遮挡。 |
| `INVALID_FIELD`、`UNKNOWN_KIND`、`DUPLICATE_ID` | 按路径改字段、物体类型或 ID。不把布局词表里的 `chair`、`table` 写进 `objects[].kind`。 |
| `INVALID_UP`、`INVALID_FORWARD` | 检查俯视上向量或人物、车辆的水平朝向。 |
| `ANIMATION_REQUIRED`、`FRAME_OUT_OF_RANGE` | 静帧省略时间选择和全帧检查。动画的最大帧号为帧数减一。 |
| `NO_ADAPTER` | 保留输入和 CPU 校验结果，出图需要可用的图形适配器。 |

单文件上限 8 MiB，每镜最多 4096 个展开物体。单边不超过 8192 像素，每帧最多 16,777,216 像素。动画 1–120 fps，时长乘帧率必须为 1–7200 的整数，总像素数最多 40 亿。

## 按关系布局与局部修改

由 Agent 将自然语言转成 JSON。`capabilities` 返回模板、语义对象、关系和动作。`director.intent/0.3` 通过 `entities` 交给求解器。`patch`、`query` 操作项目目录。自定义几何直接修改生成器并重写场景即可。

```sh
"$BIN" --json capabilities > "$RUN/capabilities.json"
"$BIN" --json build --intent examples/language/studio.intent.json --dry-run
"$BIN" --json build --intent examples/language/studio.intent.json --no-preview --out "$RUN/studio"
"$BIN" --json query "$RUN/studio" --id table
"$BIN" --json patch "$RUN/studio" examples/language/move-cabinet.json --base-revision 1 --lock camera,table,lamp,chair --no-preview
"$BIN" --json render "$RUN/studio" --revision 2 --plan-view --out "$RUN/studio-plan.png"
```

`--dry-run` 只返回布局、约束检查和提示词。`--no-preview` 保存项目版本，前面的试算、读写和查询无需 GPU。最后的渲染需要图形设备，去掉 `--plan-view` 可从原机位取图。处理失败时检查 `error.code` 和 `error.path`，修改前用 `query --full` 核对版本和对象 ID。
