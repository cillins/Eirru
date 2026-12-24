# Eirru 动画与时间线

Eirru 2.0.0 起可用 [`eirru compose`](compose.zh-CN.md) 编排多个场景。一份 JSON 可引用多个动画或静帧。默认硬切，只有逐镜指定才会使用叠化或淡黑。

单场景内的[物体与相机关键帧](agent-api.zh-CN.md#关键帧与切镜)、[车辆与骑手自动骨骼](#自动骨骼)从 1.1.0 起支持，沿用 `director.animation/0.3`。可先试 [3 秒升桥](../examples/agent/keyframes.py)，再看[20 镜与 15 镜运河追车对比](../examples/canal-chase/COMPARISON.md)。

`animate` 导出目录中附带[两版提示词](reference.zh-CN.md#视频生成时怎么用)。直接重放 `director.animation/0.3` 时默认用导演白模，旧格式 `director.animation/0.2` 保留原白模。

V0.7 支持[双人交锋](#双人交锋)，保留 V0.2 动画输入，行走、转身、停步和侧步共用脚底 IK。[坡面、支撑点与接地测量](footing.zh-CN.md) · [V0.4.1 步态测量](verification/v0.4.1.zh-CN.md) · [外观和导出](reference.zh-CN.md)

[过街样片](../artifacts/v0.2/crossing/reference.mp4) · [过街输入](../examples/crossing.json) · [单人动作输入](../examples/motion-study.json) · [验收结果](verification/v0.2.zh-CN.md)

V0.2 引入了设计稿第 07 节的动作、运镜和固定时钟，以及第 09、11 节的素材输出与视频验收。引擎按输入计算模型和关节姿态，直接渲染三维场景。没有逐帧贴图，没有通过场景名选择某条预制动画。

## 第一次运行

以下命令读取源码仓库中的 `examples/crossing.json`。在[仓库根目录](showcase.zh-CN.md#运行示例前)执行。已初始化的用户可把 `EIRRU_BIN` 设为回执中 `bin` 的绝对路径。只有发布包时，可直接试包内的[车站短片](compose.zh-CN.md#先试-13-秒的车站短片)。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
RUN=$(mktemp -d ./out/shot.XXXXXX)
"$BIN" validate examples/crossing.json --all-frames --time 2.8 --json
"$BIN" render examples/crossing.json --frame 67 --out "$RUN/near-car.png"
"$BIN" animate examples/crossing.json --out "$RUN/normal" --json
"$BIN" render examples/crossing.json --time 8 --out "$RUN/endpoint.png"
```

- `validate` 和 `retime` 只使用 CPU。单帧渲染和动画需要能通过 `doctor` 读回检查的图形适配器。
- MP4 导出要求 PATH 中有支持 libx264 的 `ffmpeg` 和 `ffprobe`，输出宽高都要为偶数。程序通过标准输入逐帧传递 RGBA 数据，无需先把整段视频保存在内存或磁盘上。
- 没有视频工具时，用 `animate examples/crossing.json --out "$RUN/png" --frames-only` 生成 PNG 序列，也支持奇数宽高。`--keep-frames` 可同时保存 MP4 和 PNG 序列。两项互斥。
- `animate` 接受新目录或空目录。程序不会清空旧目录。`--json` 将标准输出限定为一行 JSON，适合脚本读取。

## 看懂八秒过街

[九宫格](../artifacts/v0.2/keyframes.png)从解码后的视频里抽取了 0、25、48、58、67、78、94、139、191 帧。镜头从酒吧里开始，人物朝世界坐标的 −Z 方向走，车沿 +X 行驶。

| 时刻 | 人物、车辆和镜头 |
| --- | --- |
| 0–2 秒 | 人偶从 Z=3.25 米走到 Z=0.25 米，停在车道外。相机在身后跟拍，延迟 0.10 秒。 |
| 2–3.7 秒 | 人物停步、转身观察再转回。车长 4.4 米，中心在 2.8 秒经过 X=0。约 3.176 秒时车尾连同余量已让出通行区域。 |
| 3.7–8 秒 | 人物横穿 6 米车道，到达 Z=−6.3 米。计入两端的人行道后，这一段共走 6.55 米，平均速度约 1.52 米/秒。 |

帧号从 0 开始，帧 `i` 的取样时刻为 `i / fps`。8 秒 × 24 fps 对应 192 帧。第 191 帧的时刻是 7.958333 秒。`--time 8` 单独取精确终点，不会多编码一帧。`--frame` 和 `--time` 互斥，省略时默认第 0 帧。静帧格式不能使用时间选择器。

## 编写动画场景

新建镜头从 [0.3 静帧](../examples/agent/scene.json) 开始，把 `schema` 从 `director.scene/0.3` 改为 `director.animation/0.3`，保留 `id`、`revision`、`seed`、`objects`、`camera`、`output` 和已有的 `instances`，再增加 `timeline`。[柱廊生成器](../examples/agent/colonnade.py) 演示完整转换，运行方法见 [Agent 建模 API](agent-api.zh-CN.md)。旧的 `director.scene/0.1` 静帧及 [0.2 动画](../examples/motion-study.json) 继续可用。

下面的片段需要一个名为 `walker` 的人偶，初始脚点为 `[0,0,3]`，面向 `[0,0,-1]`。完整相机仍写在顶层。

```json
{
  "fps": 24,
  "duration_s": 4,
  "preview_s": 1.0,
  "camera": {"mode":"follow","subject":"walker","lag_s":0.1},
  "clips": [
    {"id":"approach","target":"walker","action":"walk","start_s":0,"end_s":2,"to":[0,0,0.25]},
    {"id":"wait","target":"walker","action":"stop","start_s":2,"end_s":2.5},
    {"id":"turn","target":"walker","action":"turn","start_s":2.5,"end_s":3.2,"forward":[1,0,0]},
    {"id":"look","target":"walker","action":"idle","start_s":3.2,"end_s":4}
  ]
}
```

### 动作、对象与速度

时间单位为秒，空间单位为米，Y 向上。每个动作通过 `target` 引用对象 ID，动作 ID 在整条时间线中唯一。动作按对象和开始时间排序。采用左闭右开区间，前一段结束时刻可以直接接下一段，空档保持上次的终点和朝向。不同对象可以同时运动。`to` 是绝对世界坐标，起点由前一段的终点或对象的初始位置确定。

| 动作 | 对象和参数 | 行为 |
| --- | --- | --- |
| `walk` | 人偶，`to` | 沿 XZ 线段行走，有地形时按坡面路程分配步幅，自动朝向行进方向。脚掌交替固定，骨盆随重心移动，双臂反向摆动，两段式逆运动学保持大腿和小腿长度。 |
| `shuffle` | 人偶，`to` | 在平地侧步，保持初始朝向，领步脚先迈出，另一脚跟进。可用 `after_clear` 等待车辆。 |
| `turn` | 人偶，`forward` | 沿最短水平转角转身，重心先转移，双脚交替抬起，支撑脚留在地面。 |
| `idle` | 人偶 | 保持位置，胸部与手臂轻微摆动。 |
| `stop` | 人偶 | 保持位置、朝向和静止站姿。 |
| `move` | `car`、`box` 或 0.3 组合实例，`to` | 车辆沿车头方向水平行驶，车轮转角随路程变化。盒子和组合实例可直线平移。引用实例 ID 时，终点为整个实例的世界原点位置。 |

- 如需上下坡，在动画顶层加 [`terrain`](footing.zh-CN.md)。此时人偶的 `feet` 和 `walk.to` 按 XZ 位置求地面高度，`length_m` 计入每一段坡长。无地形的旧场景仍按水平路径校验。
- 人偶沿用 `feet`、`height` 和 `forward`。车辆使用 `ground` 表示车底中心在地面的投影，`size` 依次为车宽、车高、车长。`forward` 指定车头方向。盒子可增加 `tone` 设置 0 到 1 之间的线性灰度。
- `walk`、`shuffle` 和 `move` 可指定 `ramp_s`，表示起步和刹停各自占用的时间，最大为动作时长的一半。匀速段速度为 `路程 / (时长 − ramp_s)`。行走默认取 0.22 秒和动作时长四分之一中的较小值，移动默认匀速。要分段转弯，可在两次行走之间加入 `turn`。
- `preview_s` 默认为镜头中点，取最近的有效帧。`--time` 支持帧间取样，接近整帧时刻的小数舍入按[摄影机切镜规则](#摄影机)处理。
- 支持 1–120 的整数帧率，时长乘帧率须为 1–7200 的整数。单段总像素数上限为 40 亿，动作最多 4096 个。汽车、车辆骨架和带动作的人偶合计最多 64 个。原有 8 MiB 输入、4096 对象和单帧尺寸限制仍生效。

### 物体和部件的关键帧

人物走位、匀速直行继续用 `clips`。升桥、开门或其他刚体关节用 `timeline.transforms`，可以和其他目标的片段混用。每条轨道控制一个盒体、车辆或实例。把手臂、车轮、舱门等可独立转动的部件拆成子实例，将它们的 `parent` 设为承载物的轨道目标 ID。在局部坐标里指定转轴 `pivot`，用 `keys` 描述位置、旋转、等比缩放和显隐。

引擎按关键帧求值。内置人偶保留动作片段和原有接地逻辑。几何预检关注相机穿插、跟拍遮挡和主体出画，具体物体间的间距和事件时点由场景脚本另行验证。

### 自动骨骼

用 [`eirru.autorig`](agent-api.zh-CN.md#车辆与骑手自动骨骼) 给摩托车或汽车绑定车架、转向、车轮和可选的 15 段人物骨架。只需给定路线和少量姿态提示。引擎根据路面参考点、速度和转向计算侧倾、制动俯仰、内外轮转速、前叉伸缩和着地回弹。座位、车把或方向盘、脚踏以车身局部坐标定义。双臂和双腿通过两段逆运动学求解。手部道具可挂在手掌实例上，遇到够不到的目标会保留骨长并在逐帧检查中提示。

路面的高度、坡度与飞跃区间由路径给出。默认根据转弯计算侧倾。如果已有侧倾曲线，可像 [15 镜追车工程](../examples/canal-chase/undertow.json) 一样在每个路径点写入 `bank_deg`，正值向左、负值向右。运动时间 `motion_s` 与播放时间 `time_s` 可分开控制升格。引擎在编译时按时间线帧率计算车辆状态，任意时间采样会在相邻状态间插值，再解算姿态。来回跳帧不会重置悬挂。查看 [6 秒转弯](../examples/agent/autorig.py) 或 [30 秒追车](../examples/canal-chase/README.md)。

### 等车尾通过

在 `walk` 或 `shuffle` 动作中加入 `"after_clear":{"clip":"drive","margin_m":0.45}`。`drive` 必须引用一段汽车的 `move`，顺序可以在行走动作之前或之后。引擎把整条行走路径投影到车辆行进轴，加入车身沿该轴的半长、人物半宽估计值（身高的 20%）及额外余量，再反求车辆通过该位置的时间。只在有明确让行关系时使用此规则。

程序取请求时刻与清空时刻中的较晚值，保持结束时刻，重新计算速度和可用加减速时间。回执里的 `requested_start_s`、`clearance_s`、`start_s` 和 `peak_speed_m_s` 分别报告请求、清空、实际起步和峰值速度。若车辆在终点仍阻挡通道，返回 `CLEARANCE_BLOCKED`。动作重叠、让行后时间不足或步行峰值速度超过每秒 1.5 倍身高会返回 `TIME_CONFLICT`。

### 双人交锋

[完整场景](../examples/duel.json) 的 `timeline.duel` 控制同一对演员，`clips` 指定人物和车辆的路线。以下片段示意一次格挡和一次闪避，时间单位为秒。

```json
{
  "actors":["actor","actor_2"],
  "start_s":1.38,
  "end_s":8,
  "beats":[
    {"at_s":2.7916666666666665,"attacker":"actor","hand":"right","target":"high","response":"block"},
    {"at_s":3.2916666666666665,"attacker":"actor_2","hand":"right","target":"high","response":"duck"}
  ]
}
```

- `actors` 指向两位不同的人偶。两人可以共用一条交锋时间线并分别移动，也可以原地交手。若交锋区间延续至镜头末尾，两人会保持戒备直至切镜。
- `beats` 包含 1 至 64 次按时间排列的交锋。前后各留 0.4 秒，相邻出拳至少相隔 0.24 秒。`hand` 可选 `right` 或 `left`，分别对应 `poses.jsonl` 的 `sides[0]` 和 `sides[1]`。
- `target` 可选高位 `high` 或中段 `body`，`response` 可选格挡 `block` 或下潜 `duck`。省略时默认高位格挡。下潜只适用高位出拳。编译时校验双拳接触和下潜时的头顶净空，位置过远时返回 `INVALID_DUEL`。
- 平地 `turn` 的 `stagger_m` 可以在换脚时形成前后错步。正值让左脚前移、右脚后移，负值相反，每只脚的偏移不超过身高的 12%。停留和侧步期间沿用落脚位置。转回普通行走前，用一次 `turn` 将其设为 0。
- `trajectory.jsonl` 保存人物根位置、车辆和相机。`poses.jsonl` 保存每帧实际关节和脚底支撑点，`pose.arm_ik` 的肩肘四元数在交锋期间覆盖基础摆臂。`validation.json` 中的 `timeline.duel` 可用于核对事件和参与者。

### 摄影机

顶层 `camera` 决定起始构图。`timeline.camera` 可省略，默认固定机位。运动相机沿整段时间线取样，关键帧模式可显式切镜。跟拍和环绕的 `subject` 可引用实例 ID，内部部件跟随实例整体运动。

| 模式 | 配置示例 | 说明 |
| --- | --- | --- |
| 固定 | `{"mode":"fixed"}` | 保持初始参数。 |
| 跟拍 | `{"mode":"follow","subject":"walker","lag_s":0.1}` | 相机和目标点一起平移，保留原始观察方向与相对构图。延迟默认 0，须小于镜头时长。 |
| 推拉 | `{"mode":"dolly","distance_m":1.2}` | 平滑沿光轴移动，正数推近、负数拉远，不允许穿过目标点。 |
| 环绕 | `{"mode":"orbit","degrees":65,"subject":"walker"}` | 围绕目标点沿 Y 轴转动，正负角决定方向，最大绝对值 1440°。可选主体使环绕中心随之移动。 |
| 关键帧 | `{"mode":"keyframes","keys":[{"time_s":0,"eye":[6,3,8],"target":[0,1,0]}]}` | 每帧可指定 `up`、`fov_y_deg`，沿用顶层近远裁面。在新机位的第一帧写 `cut:true` 即可硬切。 |

从 2.0.0 起，输入切镜时间与正整数帧时刻相差不超过 0.5 微秒时自动对齐。以 24 fps 为例，`3.4166667` 秒会切在第 82 帧。变速产生的帧间时刻仍按实际时间取样。

在 `timeline.shots[].subjects` 标记要看全的主体，运行 `validate SCENE --all-frames --json`。[主体出画检查](agent-api.zh-CN.md#检查主体是否完整入画)的结果在 `result.review.framing_warnings`。局部出画时查看 `part` 和 `edges`，用 `render SCENE --frame N --out IMAGE.png` 复核 `worst_frame`。刻意安排的出画仍可导出。

人偶头脚投影、相机穿插和可能的遮挡另见 `result.review.warnings`。相机路径使用帧间线段近似，人偶视线只采样头、躯干和脚边三条射线，不能据此推断精确像素可见率或任意模型的碰撞。

## 只把车加快 20%

复用上面的 `BIN` 和 `RUN`。`--anchor` 是保留车辆位置的时刻，`--factor` 为速度倍数。命令按同一比例压缩动作时间和加减速时间，保持路径、相机和其余动作。保存为新的修订号，拒绝覆盖已有文件。

```sh
"$BIN" retime examples/crossing.json --clip drive --factor 1.2 --anchor 2.8 \
  --out "$RUN/faster.json" --json
"$BIN" animate "$RUN/faster.json" --out "$RUN/faster" --json
```

[调速对比](../artifacts/v0.2/speed-comparison.png)的左列为原速，右列为加速后。若更改会移动跟拍主体所绑定的相机，或需要改变其他动作的起步时间，程序会报告 `RETIME_CONFLICT`。若希望一起改变人物和跟拍机位，可编辑原场景副本中的时间，再用 `validate --all-frames` 检查。

## 交付目录

| 文件 | 用途 |
| --- | --- |
| `scene.json` | 输入原文。继续编辑让行关系时用这份文件。 |
| `resolved.json` | 把已计算的开始时间和加减速时间写回，移除已求解的让行条件，可重新渲染得到相同镜头。 |
| `first.png`、`preview.png`、`last.png` | 首帧、选定的预览帧、最后一个编码帧。 |
| `poses.jsonl` | V0.4.1 增加。每行保存实际渲染姿态、世界坐标关节、脚跟和脚尖接触状态及头脚投影。和轨迹共用帧号、时间。V0.5 在 `actors[].pose.feet[].ik` 提供法线、脚底支撑点、锁定位置和净空。 |
| `trajectory.jsonl` | 保留原版走位记录。每行含时间、机位、对象、初始姿态控制量、路程、速度、屏幕中心和原有头脚投影。坐标原点在左上，画外坐标保留，无法投影时为 `null`。 |
| `validation.json` | 实际动作表、延迟动作、取景范围、几何提示及解码检查结果。 |
| `reference.mp4` | 无声 H.264、yuv420p、固定帧率。仅在编码和读取验证都通过时发布。 |
| `frames/frame_000000.png` 等 | 仅在 `--keep-frames` 或 `--frames-only` 模式下写出。 |
| `manifest.json` | 成功后最后写入，含版本、种子、源文件 CRC32、素材说明、设备、尺寸、时钟、编码参数和相对路径。 |

缺少编码器或探测工具、编码失败、解码结果不匹配时，程序返回退出码 4，保留输入、已求解场景和可用预览。不会把未验证的视频标为成功。修复环境后换一个空目录重新导出。
