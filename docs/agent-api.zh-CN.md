# Eirru · Agent 建模 API

**用 Python 生成几何，用 CLI 校验、预览和导出。** 简单静帧直接编辑 JSON。一次提交整个场景，几千个部件也只需一次 `render`。已有明确坐标时跳过 `build`、MCP 和资产入库。

| 任务 | 从哪里开始 | 得到什么 |
| --- | --- | --- |
| 放物体、改尺寸、试机位 | [静帧模板](../examples/agent/scene.json) → `validate` → `render` | 可编辑场景、投影、PNG |
| 弯梁、屋檐、船身、沿路摆放和贴地 | [白模建模指南](modeling.zh-CN.md) → [步桥](../examples/agent/footbridge.py) 或 [小艇穿桥](../examples/agent/skiff.py) | 可改尺寸、路径与截面的造型 |
| 造重复结构、控制人物和镜头 | [柱廊生成器](../examples/agent/colonnade.py) → `validate --all-frames` → `animate` | 动画 JSON、逐帧轨迹、参考片 |
| 升桥、转弯、跳跃、组合关节、多机位剪辑 | [关键帧示例](../examples/agent/keyframes.py) → [关键帧与切镜](#关键帧与切镜) | 同一条时间线上的可编辑动画 |
| 写入镜头意图、关键事件，拆成独立参考片 | [镜头语义与独立分镜](#镜头语义与独立分镜) | 每镜 MP4、首尾图和镜内提示词 |
| 摩托车与骑手、汽车与司机 | [6 秒转弯示例](../examples/agent/autorig.py) → [车辆与骑手自动骨骼](#车辆与骑手自动骨骼) | 路径驱动车轮、悬挂与人物 |
| 根据文字或物体关系自动排布 | [布局意图](../examples/language/studio.intent.json) → `build --intent` 或 MCP `layout_solve` | 布局、约束检查、项目版本 |

## 初始化环境

用户要求最新正式版时，按 [README 的初始化指南](https://github.com/cillins/Eirru#agent-初始化指南)匹配系统和架构、校验下载或复用同版环境。用户指定本地版本时直接使用该目录。无需注册技能或修改全局配置。

将 `ROOT` 设为所选 Eirru 根目录的绝对路径。在用户项目目录运行以下命令，使用 Python 3.10+。无图形设备时给脚本加 `--no-preview`。

```sh
INIT="$ROOT/init.py"
if [ ! -f "$INIT" ]; then INIT="$ROOT/skills/init.py"; fi
python3 "$INIT"
```

脚本在当前目录新建 `out/init.*/`，向标准输出写一行 JSON。以下字段位于回执顶层。

- 检查退出码为 0、`ok` 为 `true` 且 `version` 符合要求，核对 `frames` 和 `warnings`。当前柱廊示例共 96 帧。
- 后续建模复用 `root`、`bin` 和 `sdk`。`scene` 和 `preview` 指向本地示例场景和预览图。加 `--no-preview` 时，`preview` 为 `null`。
- 有 `guide` 和 `modeling` 时，它们分别指向建模说明与白模造型指南。仅建模时按需打开。
- 仅请求初始化时，跳过建模提问，成功后只回复「Eirru 初始化成功」。预览图、场景、路径和回执留在本地。失败时检查 `error` 和标准错误，简述未解决的原因。用户另有建模或预览要求时，继续完成指定任务。

## 先出第一张图

以下是独立的建模示例，按需运行。在 Eirru 根目录用同一个 Shell 顺序执行命令。若使用自定义构建目录，用初始化回执中的 `bin` 替换前两行的路径选择。源码首次使用时先运行 `python3 skills/init.py` 构建 CLI。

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
| `schema` | 静帧 `director.scene/0.3`，动画 `director.animation/0.3`。1.2.0 沿用文件协议，带新版可选字段的场景请用配套 CLI。 |
| `id`、`revision`、`seed` | 非空场景名、无符号整数版本和种子，三项都要写。 |
| `objects` | 必填数组，可为空。物体均需 `id` 与 `kind`。ID 保持唯一，便于改动和跟拍。 |
| `kind="box"` | 必填 `center` 和 `size`，后者为局部 X、Y、Z 的完整正边长。可加 `yaw_deg`、`tone`、`profile`。1.1.0 起支持 `rotation_deg`、`tint`。 |
| `kind="mannequin"` | 必填 `feet`、`height`、`forward`。分别为双脚中点、正身高、朝向向量。 |
| `kind="car"` | 必填 `ground`、`size`、`forward`。分别为车底中心的地面投影、[宽,高,长]、车头朝向。人物和车辆的朝向都须有非零水平分量。 |
| `instances` | 可选数组，放置程序化组合体。每项含 `id`、`asset`、`at`，可选 `yaw_deg`、正数 `scale` 和 `label`。 |
| `camera` | 必填 `eye`、`target`、`up`、`fov_y_deg`、`near`、`far`。目标与视点不同，视线与上向量不平行。垂直视场角在 0° 和 180° 之间，`0 < near < far`。正俯拍可用 `up=[0,0,-1]`。 |
| `output` | 必填 `width`、`height` 和 `pass:"clay"`。通过 CLI 的 `--appearance` 选外观。 |
| `timeline`、`terrain` | 仅用于动画。必须有时间线，坡面按需提供。 |

`box` 默认长方体。可选轮廓为 `cylinder`（沿 Y 的圆柱或椭圆柱）、`narrow_top`、`narrow_base`、`leaf`。圆柱的 X、Z 尺寸为直径。`tone` 为 0 到 1 的线性灰度，使用 `--appearance clay` 查看。默认 `director` 用球头和柱身表达走位，按场景分配色调。其他可选值为 `action`、`pose`、`minimal`、`structure`。

## 用 Python 批量建模

[Python 模块](../sdk/python/eirru.py) 只用 Python 3.10+ 标准库。下面沿用前面的 `RUN`，把柱廊生成器复制到修改过的场景旁边。也可以直接在原始模板上试运行。每次写入请选择新文件。

```sh
cp examples/agent/colonnade.py "$RUN/colonnade.py"
PYTHONPATH=sdk/python python3 -B "$RUN/colonnade.py" "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --time 2 --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/shot.json" --frame 48 --out "$RUN/middle.png"
```

原始模板加上 5 组各 7 个部件的门柱，`object_count` 应为 40。`check.json` 中的 `result.instances` 有 5 项。修改 `portal(span=5.2)` 的实参即可一次改变所有门柱间距。动画里 `walk.to` 固定了终点，平移整条路线时同步修改起点和终点。

| Python 接口 | 用法 |
| --- | --- |
| `@eirru.asset(id, label=..., version=1, tags=())` | 装饰 `def portal(b, *, span=4.6): ...`。调用 `portal()` 获取含参数和几何的 `eirru.asset/1` 字典。参数支持数值、字符串和布尔值。 |
| `b.box(center, size, id=..., yaw_deg=0, profile=..., tone=...)` | 加入局部部件。`id` 可自动生成，省略不用的参数。`b.extend(boxes)` 可复用局部盒体。 |
| `b.rod(start, end, diameter, id=..., tone=..., tint=...)` | 连接两个不同端点的圆柱，适合扶手、车轴和手臂。 |
| `b.sweep(profile, path, up=(0,1,0), sides=16, ...)` | 沿三维折线扫掠。数字表示直径，二元组表示矩形全宽和全高。 |
| `b.loft(sections, axis="y", profile="rect", sides=16, ...)` | 连接一组矩形或椭圆截面。每行填轴向位置、两个全尺寸，可再加两个横向偏移。 |
| `eirru.array_along(path, spacing=..., count=..., yaw_offset=0)` | 间距和数量二选一。按三维弧长返回一组可直接传给 `instance(..., **pose)` 的位置和朝向。 |
| `eirru.mirror(parts, axis="x", about=0, prefix="mirror_")` | 返回镜像部件副本。用 `b.extend(...)` 加入原组合。 |
| `eirru.place_on(surface, obj, part=None, gap=0)` | 按曲面、平顶盒、地形、固定高度或高度函数摆放。用 `part="deck"` 选中实例内的桥面。返回保留 XZ 和朝向的副本。 |
| `b.anchor(name, position, yaw_deg=0)` | 定义局部锚点及朝向。 |
| `eirru.instance(asset, id, at=(0,0,0), yaw_deg=0, scale=1, label=None, anchor=None)` | 返回放入 `instances` 的独立快照。指定 `anchor` 会让该点落在 `at`。生成后的 JSON 中 `at` 是反算出的实例原点。 |
| `eirru.write(path, document)`、`eirru.read_asset(path)` | 写入新 JSON 文件，或读取局部资产。读取后仍用 CLI 做完整校验。 |

场景内嵌资产快照。改变形状应重新调用生成器。手写 `asset.parts` 时每项使用 `id`、`center`、`size` 与可选轮廓、灰度、摆角，省略 `kind`。不要占用展开后的 `实例ID.部件ID`。需要取回组合体时用 `asset extract "$RUN/shot.json" --instance bay_0 --out "$RUN/portal.json"`。

上述五个造型函数自 1.2.0 起提供，需要同一份 SDK 中的 `eirru.py` 和 `eirru_model.py`。运行 `"$BIN" --json capabilities` 查看 `result.modeling`。没有该字段的旧 CLI 无法读取新曲面。扫掠和放样各生成一个可设置 `id`、`tone`、`tint`、`detail` 的部件。曲面保存为部件局部包围盒内的 `surface.rings` 和 `surface.smooth`，与 `profile` 互斥。用生成器改形状，保留截面顺序和端盖。用法与限制见[白模建模指南](modeling.zh-CN.md)。

## 动画与导出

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

使用 1.1.0 或以上版本的 CLI 和同版本的 Python 模块。运行 `"$BIN" --json capabilities`，确认 `result.keyframes.schema` 为 `director.animation/0.3`。先跑 3 秒的活动桥面、栏杆和飞车示例，沿用上面的 `BIN` 和 `RUN`。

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

先运行 `"$BIN" --json capabilities`，确认有 `result.autorig`。使用配套的 `sdk/python/eirru.py` 和 `eirru_rig.py`。可以先跑 [6 秒双车示例](../examples/agent/autorig.py)，每辆车只写 7 个路径点。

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

## 让 Agent 判断结果

CLI 加 `--json` 后从 stdout 读一行 JSON，先检查退出码与 `ok`。成功读 `result`，失败读 `error.code`、`error.path` 和 `error.message`。保留 stderr 诊断。`validate` 只需 CPU，`doctor` 可探测图形设备。

| 信号 | 下一步 |
| --- | --- |
| `projections[].in_frame` | 头脚投影是否入画。像素原点在左上角，X 向右、Y 向下。入画仍可能被挡，检查实际 PNG。 |
| `review.warnings` | 仅动画加 `--all-frames`。检查 `OUT_OF_FRAME`、`CAMERA_INTERSECTION`、`POSSIBLE_OCCLUSION`，抽看对应帧，保留有意遮挡。 |
| `INVALID_FIELD`、`UNKNOWN_KIND`、`DUPLICATE_ID` | 按路径改字段、物体类型或 ID。不把布局词表里的 `chair`、`table` 写进 `objects[].kind`。 |
| `INVALID_UP`、`INVALID_FORWARD` | 检查俯视上向量或人物、车辆的水平朝向。 |
| `ANIMATION_REQUIRED`、`FRAME_OUT_OF_RANGE` | 静帧省略时间选择和全帧检查。动画的最大帧号为帧数减一。 |
| `NO_ADAPTER` | 保留输入和 CPU 校验结果，出图需要可用的图形适配器。 |

单文件上限 8 MiB，每镜最多 4096 个展开物体。单边不超过 8192 像素，每帧最多 16,777,216 像素。动画 1–120 fps，时长乘帧率必须为 1–7200 的整数，总像素数最多 40 亿。

## 按关系布局与 MCP

`capabilities` 返回模板、语义对象、关系和动作。`director.intent/0.3` 通过 `entities` 交给求解器。`patch`、`query` 操作项目目录。自定义几何直接修改生成器并重写场景即可。

```sh
"$BIN" --json capabilities > "$RUN/capabilities.json"
"$BIN" --json build --intent examples/language/studio.intent.json --no-preview --out "$RUN/studio"
"$BIN" --json query "$RUN/studio" --id table
```

已有 MCP 客户端可启动同一可执行文件，参数为 `["mcp","--root","/绝对路径/项目集合"]`，使用 stdio。先调用 `tools/list`。`layout_solve` 可试算 `text` 或 `intent`，`scene_create`、`scene_patch`、`preview_render` 处理项目。工具错误检查 `isError` 与 `structuredContent.error`。MCP 的 `scene_validate` 接收项目名，校验自定义场景文件请用 CLI。

[可运行的 JSON-RPC 会话](../examples/language/agent.jsonl) 包含握手、建场、改柜子与取图。可在新目录试跑，回执含图像，建议重定向。

```sh
mkdir -p "$RUN/mcp"
"$BIN" mcp --root "$RUN/mcp" < examples/language/agent.jsonl > "$RUN/replies.jsonl"
```
