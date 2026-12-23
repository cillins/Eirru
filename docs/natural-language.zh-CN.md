# 用中文搭建与修改场景

Eirru 将文字或 Agent 提交的空间关系编译为三维白模。每个项目保存原始请求、可编辑意图、计算结果和图片。所有命令共用一个求解器，渲染和重放都在本机完成。

## 把角色设定和调度分开

V0.8 新项目默认使用导演白模。`--prompt-file` 是搭景的输入，`prompt.txt` 则是给视频模型的输出。下面的命令先搭建双人交锋，保存一段补充要求，再单独调整车速，最后临时试一个不同的风格。交付包使用 `BIN=./bin/eirru`。

```sh
BIN=./target/release/eirru
mkdir -p out
DEMO=$(mktemp -d ./out/story.XXXXXX)
"$BIN" build --prompt-file examples/language/duel-director.txt --out "$DEMO/duel" --name duel --no-preview
"$BIN" edit "$DEMO/duel" --note '甲穿深色外套，乙穿白衬衫。雨后傍晚。' --no-preview
"$BIN" edit "$DEMO/duel" '车开快一点，其他都不变' --video
"$BIN" prompt "$DEMO/duel" --short --note '正午晴天，甲穿风衣，乙穿衬衫。'
```

- 仅改 `--note` 会新增版本，不更改人物、机位和时间线。补充文字最多 4096 字符，按原意附在两版提示词末尾，不参与场景解析。`--no-preview` 仍写出提示词。
- `build`、`edit`、`patch`、`restore` 保存该版补充要求。修改时继承现有要求，恢复时沿用目标版本。传入 `--note ""` 清除。`prompt` 和 `reference` 的 `--note` 只替换本次输出的补充段。
- 本地 MCP 的 `layout_solve`、`scene_create`、`scene_patch`、`scene_restore` 支持 `note`。通过 `prompt`、`prompt_short` 读取生成文字，`scene_query` 和 `video_export` 也可读取。其他档位和单帧用法见[参考导出](reference.zh-CN.md#视频生成时怎么用)。

## 坡路与转身

可以给一位行人安排连续翻坡、转身折返或横穿坡面。坡度默认 18%，可用「坡度改为 20%」调整。距离按水平投影计算，折返描述中的距离表示单程。「左转」「右转」相对人物自身，横穿距离可单独指定。结构化意图和对应的坡面配置见 [脚底 IK 与接地检查](footing.zh-CN.md)。

```sh
BIN=./target/release/eirru
mkdir -p out
WORK=$(mktemp -d ./out/slope.XXXXXX)
"$BIN" build --prompt-file examples/language/footing-turn.txt --out "$WORK/bend" --video
"$BIN" build '一名行人走上坡3米，转身后原路下坡，坡度18%，8秒，极简剪影' --out "$WORK/back" --video
"$BIN" edit "$WORK/back" '坡度改为20%' --video
```

[右转横穿坡面](../artifacts/v0.5/traverse/rev-000001/video/reference.mp4) · [原路折返](../artifacts/v0.5/ramp/rev-000001/video/reference.mp4)

## 试一次换边

从项目根目录执行。解压版使用 `BIN=./bin/eirru`。`director` 与 `eirru` 都支持下列命令。

```sh
BIN=./target/release/eirru
mkdir -p out
ROOM=$(mktemp -d ./out/room.XXXXXX)
"$BIN" build '在门左边放一把椅子，让人物面向它' \
  --name doorway --out "$ROOM" --request-id first
"$BIN" edit "$ROOM" '把椅子挪到右边，其他保持不变' \
  --base-revision 1 --request-id switch --lock camera,door,actor.position
"$BIN" query "$ROOM" --id actor --history --json
"$BIN" query "$ROOM" --revision 1 --full --json
"$BIN" restore "$ROOM" 1 --base-revision 2 --request-id return
```

![门边椅子移到另一侧，人物原地转向](../artifacts/v0.3/doorway-pair.png)

第 1 版的椅子在门左，第 2 版在门右。`actor.facing` 始终指向 `chair`，求解器据此改变人物朝向。脚点和相机保持原值。恢复操作创建第 3 版，前两版仍可查看。可以用 `--prompt-file examples/language/doorway.txt` 代替引号内的文字。

直接查看随包示例可以运行 `"$BIN" query artifacts/v0.3/doorway --history`。要继续编辑示例，建议先把整个目录复制到 `out/`，保留隐藏文件 `.eirru`。它是写入锁文件。

## 中文描述的适用范围

解析器使用离线词汇、句式和数字规则。用逗号、句号或换行分开多个布景要求。一个分句尽量说明一个主体、参照物和动作。生僻物体、复杂剧情或相互矛盾的限定词可能无法识别。检查 `query --full` 和图片可发现漏解。需要更精确的控制时，用下文的结构化意图或修改列表。

| 要表达的内容 | 可以试的说法 | 结果 |
| --- | --- | --- |
| 门口布景 | 门两侧各摆一把椅子，人物站在中间，面向右边的椅子 | 生成 `chair`、`chair_2` 和 `actor` |
| 房间布景 | 沙发前摆茶几，茶几上放一盏台灯和一个小盒子 | 创建沙发和茶几，沿桌面排开台灯和盒子 |
| 间距与身高 | 在门的左侧八十厘米摆一把木椅，门口站一位身高一米七五的女士看向椅子 | 间距 0.8 米，人物等比缩放到 1.75 米 |
| 绝对关系 | 把椅子放到门右边 | 参照门重建左右关系 |
| 相对平移 | 把第二把椅子向右移 20 厘米 | 给选定对象的原位置加上 0.2 米 |
| 指代与歧义 | 把它往左挪半米，或单独说把 #chair_2 往左挪半米 | `它` 使用当前焦点，同类对象有多个时可用序号、方向或稳定 ID |
| 约束 | 人物位置不变，门和相机不变 | 允许人物原地转向。指定“人物不变”也会锁住朝向 |
| 增删 | 在门左侧添加一盆绿植，或删除绿植 | 保留其他对象 ID。删除被依赖的对象前先解除引用 |
| 画幅与机位 | 竖屏 9:16，相机从右前方拍摄 | 选择竖屏与侧前方机位。也可指定 `960×540`、俯拍、正面或顶视 |
| 运镜 | 让人物向前走一米，停留半秒，时长三秒，镜头不变 | 从原来的脚点发起一次行走。可改成跟拍、环绕、推近或拉远 |
| 机位平移 | 镜头往右移动半米 | 沿相机的右方向移动相机与目标点 |
| 转回静帧 | 改成静帧 | 移除时间线，保留布景的初始姿态 |

- 目前有门口 `doorway`、空场地 `studio`、街道 `street` 三类环境。可布置人物、椅子、凳子、桌子、长椅、箱子、灯、盆栽、沙发、柜子、床、汽车共 12 类对象。命令 `"$BIN" capabilities --json` 列出标准尺寸、锚点、运动方式和意图样例。
- 长度单位为米。世界坐标 Y 向上，地平面为 XZ，正面相机下 +X 向右、+Z 向前。`gap_m` 是沿放置方向的间隔，`offset_m` 是额外的世界 X、Z 偏移。门侧道具略向墙前摆放，避开门框。桌面支撑检查会核对边界和物体占地。
- `world` 参照世界方向，`screen` 按相机在地面的左右方向放置，`local` 按参照物的自身朝向放置。面向镜头的人物，其左手边通常在画面右边。若位置需要人物朝向，而朝向又要由这个位置决定，将得到 `RELATION_CYCLE`。可以改用“画面左侧”或独立参照物。
- 人物是同一类白模人偶。身高和身体朝向可以改变。“看向”采用水平转身。当前没有坐下、开门、拿取等骨骼交互。文本未提供明确距离时使用尺寸和默认间距，部分默认决定记录在 `assumptions`。
- 每次修改都会复核整个小场景。保留有效的相机参数和未改动的关系，报告实际变化的语义对象。没有跨版本求解缓存。遮挡与取景提示是几何检查，仍需查看预览图。

## 搭一间房，再单独修改

```sh
STUDY=$(mktemp -d ./out/study.XXXXXX)
"$BIN" build --prompt-file examples/language/study.txt --name study --out "$STUDY"
"$BIN" edit "$STUDY" '把书桌往右挪三十厘米，门和相机保持不变' \
  --base-revision 1 --lock camera,door,plant,actor.position
"$BIN" query "$STUDY" --id lamp --json
```

![桌子、台灯和盒子一起右移，人物随目标转身，左侧盆栽保持原位](../artifacts/v0.3/study-pair.png)

如果同时锁定 `lamp`，移动支撑它的桌子会触发 `LOCK_CONFLICT`。需要锁定位置但允许转身时用 `actor.position`。也可以锁定 `actor.forward`、`chair.place` 等具体字段。

## 双人近身打斗

“动作白模，双人近身打斗，保留过街案例的机位和节奏。” 这句会生成 [双人过街镜头](../artifacts/v0.7/duel/action/reference.mp4)。只说“动作白模”可以给已有项目换外观，不会增加人物。双人剧情使用街道、一辆车和一对演员，默认 8 秒、24 fps。

以下命令在新的工作目录中重建原案例，锁定相机和车辆，再将它改编为双人镜头。使用交付包时，第一行改为 `BIN=./bin/eirru`。

```sh
BIN=./target/release/eirru
mkdir -p out
TAKE=$(mktemp -d ./out/paired.XXXXXX)
"$BIN" build --prompt-file examples/language/street.txt --name street --out "$TAKE/street" --no-preview
"$BIN" edit "$TAKE/street" '双人近身打斗，动作白模' --base-revision 1 --lock camera,car
"$BIN" reference "$TAKE/street" --revision 2 --video --all --portable --out "$TAKE/duel"
```

第 1 版仍是原片。第 2 版只改变 `actor` 并新增 `actor_2`。主角的整条路线向左平移 0.36 米，跟拍仍按起点以来的位移计算。过街节奏由之前的到达时间和让车约束决定。编辑其他内容时，已选外观会保留。

结构化意图使用 `sequence.story = "crossing"` 和 `sequence.opponent` 标明第二个人物的 ID。可从[完整意图](../artifacts/v0.7/duel-project/rev-000001/intent.json)修改。动作事件和侧步参数见[动画格式](animation.zh-CN.md#双人交锋)。

## 从一句话生成过街镜头

```sh
STREET=$(mktemp -d ./out/street.XXXXXX)
"$BIN" build --prompt-file examples/language/street.txt --name street \
  --out "$STREET" --request-id take-1 --video
"$BIN" edit "$STREET" '车开快一点，其他都不变' \
  --video --base-revision 1 --lock camera,actor --request-id take-2
"$BIN" validate "$STREET/rev-000002/scene.json" --time 2.8 --all-frames --json
```

[原速版](../artifacts/v0.3/street/rev-000001/video/reference.mp4) · [加速版](../artifacts/v0.3/street/rev-000002/video/reference.mp4) · [穿门停步](../artifacts/v0.3/through/export-000001/reference.mp4)

![原速过街镜头，每秒取一帧](../artifacts/v0.3/street/rev-000001/video/contact.png)

过街示例为 8 秒、24 fps，共 192 帧。默认汽车于镜头的 35% 处经过路口。原速 8 米/秒，“快一点”默认提高 20% 到 9.6 米/秒，经过路口的时间保持在 2.8 秒。也能指定“车提速 25%”或“车速改为每秒十米”。若慢到无法保持时间或安全让行，求解器会拒绝相互冲突的要求。

不加 `--video` 时生成场景、主视图和俯视图。`--no-preview` 只编译和检查，不申请 GPU。之后可单独执行 `render` 或 `animate`。MP4 需要 PATH 中的 FFmpeg、libx264 和 ffprobe。只导出逐帧图可使用 `animate SCENE --frames-only --out DIR`。详见[动画命令](animation.zh-CN.md)。

## 项目和版本约定

```text
room/
  .eirru
  rev-000001/
    request.json      原始指令、请求 ID 和锁定项
    intent.json       director.intent/0.3，含关系、尺寸、相机与时间线意图
    scene.json        可独立重放的 director.scene/0.3 或 director.animation/0.3
    layout.json       对象位置、朝向、锚点、相机、屏幕投影
    validation.json   支撑、取景、片段调度与警告
    receipt.json      本版文件位置、实际差异与默认决定
    prompt-short.txt  简短版生成提示词
    prompt.txt        分段版或静帧详细版提示词
    prompt.json       两版文字、人物对应、镜头和分段
    preview.png       实际镜头预览，启用预览时写入
    plan.png          俯视图，启用预览时写入
    video/            --video 导出目录
  rev-000002/
    …
```

写入只使用新目录或已识别的 Eirru 项目。CLI 调用中 `--base-revision` 与 `--request-id` 可选，多轮或自动调用建议提供两项。相同请求 ID 和相同参数的重试返回原回执，即使之后已有新版本。相同 ID 配不同参数会得到 `REQUEST_CONFLICT`。版本落后会得到 `REVISION_CONFLICT`，错误中带 `current_revision` 和 `last_diff`。重新查询后另用新 ID 提交。

构建、修改或恢复会先在临时目录完成求解及所请求的输出，全部成功后再发布版本。发生冲突、设备不可用或编码失败时，旧版本不变。新建失败可能留下空项目和锁文件，可在原目录重试。若希望编码失败也能保留初始预览，可先 `build`，再对已发布的 `scene.json` 运行 `animate`。

`query DIR --full --history` 输出当前意图、求解后的坐标、检查及历史摘要。`--revision N` 可查看指定版本。`diff.changes` 区分新增、删除和修改，`changed_ids` 包括跟随支撑或视线关系实际发生变化的对象。

## Agent 的结构化入口

本节处理 `director.intent/0.3` 的语义对象和关系。要直接摆放几何、控制镜头坐标或生成组合道具，使用 [Agent 建模 API](agent-api.zh-CN.md) 的 `director.scene/0.3` 或 `director.animation/0.3`，直接交给 `validate`、`render` 或 `animate`。

Agent 可以自己理解更多语言和表述，直接提交[完整意图](../examples/language/studio.intent.json)或[局部操作](../examples/language/move-cabinet.json)。`build --intent` 使用文件内的项目 ID 和种子。`edit --intent` 接收同一项目 ID 的完整替代意图，版本由项目管理。修改既有意图时保留 `shot.camera` 即可沿用原机位。需要重新自动构图时清除该字段并提供拍摄参数。

```sh
STUDIO=$(mktemp -d ./out/studio.XXXXXX)
"$BIN" build --intent examples/language/studio.intent.json --out "$STUDIO"
"$BIN" patch "$STUDIO" examples/language/move-cabinet.json \
  --base-revision 1 --lock camera,table,chair,lamp --request-id shift
```

![外部 Agent 从中文创建房间，只将柜子向右移动 40 厘米](../artifacts/v0.3/studio-pair.png)

每份 `patch` 文件是一组声明式操作，按顺序应用到同一副本，最后一起校验。完整意图与操作都拒绝未知字段。下列每行表示列表中的一项。

| 操作 | 示例 |
| --- | --- |
| 新增对象 | `{"op":"add","entity":{"id":"plant","kind":"plant","place":{"anchor":"door","side":"left"}}}` |
| 改放置关系 | `{"op":"place","id":"chair","place":{"anchor":"door","side":"right","gap_m":0.45}}` |
| 在原位置平移 | `{"op":"move","id":"cabinet","offset_m":[0.4,0]}` |
| 设定或解除朝向 | `{"op":"face","id":"actor","target":"camera"}`，传 `null` 可解除 |
| 改尺寸 | `{"op":"resize","id":"table","size_m":[1.6,0.76,0.85]}` |
| 删除 | `{"op":"remove","id":"chair"}` |
| 保持过街事件调速 | `{"op":"retime","id":"drive","speed_factor":1.2,"keep_event":"cross_center"}`，也接受 `car_pass` |
| 替换拍摄意图 | `{"op":"shot","shot":{"view":"left","movement":"fixed","fov_y_deg":45}}` |
| 替换时间线 | `{"op":"sequence","sequence":{"story":"traverse","subject":"actor","axis":"forward","distance_m":1.5,"duration_s":4,"fps":24}}` |

## 本地 MCP

将 `eirru mcp --root /绝对路径/项目集合` 作为本地子进程启动。服务器只读写该根目录下用简单项目名指定的子目录。通过标准输入输出传递单行 JSON-RPC，不监听网络端口。示例使用 [MCP 的 stdio 传输](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports)、[初始化握手](https://modelcontextprotocol.io/specification/2025-06-18/basic/lifecycle)与[工具返回格式](https://modelcontextprotocol.io/specification/2025-06-18/server/tools)，协商版本为 `2025-06-18`。

```sh
AGENT=$(mktemp -d ./out/agent.XXXXXX)
"$BIN" mcp --root "$AGENT" < examples/language/agent.jsonl > "$AGENT/replies.jsonl"
"$BIN" query "$AGENT/studio" --id cabinet --history
```

[示例对话](../examples/language/agent.jsonl)包含初始化、发现工具、创建、取图、修改、查询和再次取图。`preview_render` 会直接返回 PNG 图像内容。命令行示例将较长的图像响应重定向到文件。

| 工具 | 用途 |
| --- | --- |
| `capabilities`、`asset_search` | 查看版本与意图示例。`asset_search` 返回内置 `assets` 和工作根目录下 `eirru-library` 中的 `procedural`，后者可按 ID、标签和名称筛选 |
| `layout_solve` | 输入 `text` 或 `intent`，试算构图、布局与约束，不创建项目 |
| `scene_create`、`scene_query` | 创建项目，或按 `revision`、`id`、`history`、`full` 查询 |
| `scene_patch`、`scene_restore` | `scene_patch` 接收 `text`、`intent`、`changes` 三者之一，也可仅改 `appearance` 或 `note`。恢复时指定 `revision`。两者都要求 `base_revision` |
| `scene_validate`、`preview_render` | 可选择动画 `frame` 或 `time_s`，前者从 0 开始。`preview_render` 的 `plan_view: true` 返回俯视图 |
| `video_export` | 为已有动画同步生成或复用对应版本的视频。已有 `video/` 优先，独立导出放在项目下的 `export-000001/` 等目录 |

MCP 创建、修改和恢复都需要 `request_id`，项目名为 1 至 80 个英文字母、数字、短横线或下划线。场景中不执行命令，不接收外部资源路径。协议错误返回 JSON-RPC 错误，场景问题返回 `isError: true` 和 `structuredContent.error`。单客户端顺序执行。当前没有异步任务队列。

## 输入限制与常见问题

每次中文指令最多 4096 字符，每个意图最多 64 个语义对象，单次同类放置最多 16 个，每次提交最多 64 项操作。输入文件和单条 MCP 请求上限为 8 MiB。单边最多 8192 像素，单帧不超过 16,777,216 像素。镜头最长 300 秒，1–120 fps，最多 7200 帧，总像素上限为 40 亿。帧数需为整数，MP4 需要偶数宽高。

| 错误 | 可以怎样调整 |
| --- | --- |
| `AMBIGUOUS_TARGET`、`UNKNOWN_TARGET` | 用 `query` 找到 ID，指定第几把椅子或使用 `#chair_2` |
| `COLLISION`、`NO_SUPPORT` | 增大间隔，减小道具尺寸，或换到更宽的台面 |
| `BLOCKED_EXIT`、`WALL_INTERSECTION`、`PATH_BLOCKED` | 移开阻挡通道或行走路线的道具，检查门洞高度 |
| `LOCK_CONFLICT` | 查看依附关系，区分锁位置与锁整个对象 |
| `UNSUPPORTED_ACTION`、`UNSUPPORTED_ASSET`、`UNSUPPORTED_PROMPT` | 用 `capabilities` 检查可用能力。复杂语义由 Agent 拆解，缺失的模型和动作仍需要新增资产或实现 |
| `NO_ADAPTER` | 可先用 `--no-preview` 保存布景和检查报告，移到可用的 GPU 环境重放 |
