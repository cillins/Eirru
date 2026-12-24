# Agent 用 JSON 搭建与修改布局项目

用户可以用自然语言向 Agent 描述镜头。Agent 决定对象 ID、相对位置、尺寸、动作和机位，写出 JSON。Eirru 负责求解、校验、渲染和保存版本。执行下列示例前，在仓库根目录选择程序并创建工作目录。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
"$BIN" --json capabilities
```

## 从旧命令迁移

| 用户想做什么 | Agent 提交的输入 |
| --- | --- |
| 新建带历史的布局项目 | `build --intent FILE --out DIR`，把 `id` 和可选的 `seed` 写在 `director.intent/0.3` 文件中 |
| 移动一个物体，其他保持不变 | `query DIR --full` 取得对象 ID，再 `patch DIR FILE --lock camera`，文件内容为 JSON 操作数组 |
| 整体更改布局 | 复制已保存的 `intent.json` 到工作目录，保留 `id` 和需要沿用的 `shot.camera`，修改副本后 `edit DIR --intent FILE` |
| 只改外观或视频生成要求 | `edit DIR --appearance minimal` 或 `edit DIR --note '雨后黄昏'` |
| 自定义几何和复杂镜头 | 用 [model batch](cli-modeling.zh-CN.md) 或 [Python SDK](agent-api.zh-CN.md) 生成场景，直接交给 `validate`、`render` 或 `animate` |

2.0.0 已移除 MCP 服务和 `build TEXT`、`edit DIR TEXT`、`--prompt-file` 等自由文本建模入口。原来通过 MCP 接入的 Agent 可按上表直接调用 CLI。`examples/language/` 中的旧 `.txt` 文件仅供人和 Agent 参考。旧工程继续读取各版保存的结构化意图，查询和恢复无需重新解析历史文字。

## 试一次换边

用户先说「门左边放一把椅子，人物面向它」，再说「把椅子挪到右边，其他保持不变」。Agent 分别使用[门口意图](../examples/language/doorway.intent.json)和[换边操作](../examples/language/chair-right.json)。

```sh
ROOM=$(mktemp -d ./out/room.XXXXXX)
"$BIN" build --intent examples/language/doorway.intent.json --out "$ROOM" --no-preview
"$BIN" patch "$ROOM" examples/language/chair-right.json --base-revision 1 --request-id switch --lock camera,door,actor.position --no-preview
"$BIN" query "$ROOM" --id actor --history --json
"$BIN" restore "$ROOM" 1 --base-revision 2 --request-id return --no-preview
```

![门边椅子移到另一侧，人物原地转向](../artifacts/v0.3/doorway-pair.png)

第 2 版改变椅子的位置。`actor.facing` 始终指向 `chair`，人物随之原地转身。`actor.position` 只锁脚点，`actor` 同时锁住朝向。恢复操作创建第 3 版，前两版仍可查看。省略 `--no-preview` 可同时生成主视图和俯视图。

## 双人近身打斗

[过街镜头](../examples/language/street.intent.json)共 8 秒、192 帧。[调速操作](../examples/language/faster.json)让汽车加速 20%，仍在第 2.8 秒经过路口。下面再用[双人意图](../examples/language/duel.intent.json)把同一工程改成近身打斗，沿用原项目 ID、机位和已经修改的车速。示例用 `jq` 编辑 JSON，也可由 Agent 直接写入副本。

```sh
STREET=$(mktemp -d ./out/street.XXXXXX)
"$BIN" build --intent examples/language/street.intent.json --out "$STREET" --no-preview
"$BIN" patch "$STREET" examples/language/faster.json --lock camera,actor --base-revision 1 --no-preview
jq --slurpfile old "$STREET/rev-000002/intent.json" '.id=$old[0].id | .shot=$old[0].shot | .sequence.car_speed_m_s=$old[0].sequence.car_speed_m_s' examples/language/duel.intent.json > "$STREET-pair.json"
"$BIN" edit "$STREET" --intent "$STREET-pair.json" --lock camera,car --base-revision 2 --appearance action --no-preview
"$BIN" prompt "$STREET" --short
```

`sequence.opponent` 指向第二位演员，决定双人调度。`--appearance action` 显示肢体，`director` 使用球头柱身。需要视频时可将写入命令中的 `--no-preview` 换为 `--video`，或对具体版本的 `scene.json` 执行 `animate`。坡路转身见[接地示例](footing.zh-CN.md#自己生成一条)。

## 把角色设定和调度分开

```sh
"$BIN" edit "$STREET" --note '甲穿深色外套，乙穿白衬衫。雨后傍晚。' --no-preview
"$BIN" prompt "$STREET" --short --note '正午晴天，甲穿风衣，乙穿衬衫。'
```

- 仅改 `--note` 会新增版本，不更改人物、机位和时间线。补充文字最多 4096 字符，按原意附在两版提示词末尾，不参与场景解析。`--no-preview` 仍写出提示词。
- `build`、`edit`、`patch`、`restore` 保存该版补充要求。修改时继承现有要求，恢复时沿用目标版本。传入 `--note ""` 清除。`prompt` 和 `reference` 的 `--note` 只替换本次输出的补充段。
- 在 `--json` 回执中通过 `result.prompt` 和 `result.prompt_short` 读取生成文字。可用 `query` 查看已保存版本的提示词。其他档位和单帧用法见[参考导出](reference.zh-CN.md#视频生成时怎么用)。

## 项目和版本约定

```text
room/
  .eirru
  rev-000001/
    request.json      结构化请求、请求 ID 和锁定项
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
"$BIN" --json build --intent examples/language/studio.intent.json --dry-run
STUDIO=$(mktemp -d ./out/studio.XXXXXX)
"$BIN" build --intent examples/language/studio.intent.json --out "$STUDIO"
"$BIN" patch "$STUDIO" examples/language/move-cabinet.json \
  --base-revision 1 --lock camera,table,chair,lamp --request-id shift
```

`--dry-run` 不写入工程，也不需要 GPU。查看 `result.intent`、`layout`、`validation` 和 `prompt_short`，确认布局和约束后再用 `--out` 创建工程。需要保存布局但暂不渲染时用 `--no-preview`。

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

## 按版本预览和复用视频

下面读取前面过街项目的第 2 版，不会改动当前版本。主视图和俯视图都取第 67 帧。动画的帧号从 0 开始，可用 `--time` 按秒选取，省略两者时项目使用预览帧。

```sh
"$BIN" --json render "$STREET" --revision 2 --frame 67 --out "$STREET/view.png"
"$BIN" --json render "$STREET" --revision 2 --frame 67 --plan-view --out "$STREET/plan.png"
"$BIN" --json reference "$STREET" --revision 2 --video --reuse --appearance director
```

`render` 将图片保存到 `--out` 指定的位置，请放在 `rev-XXXXXX` 目录之外。要只检查某帧的投影，可用 `validate "$STREET/rev-000002/scene.json" --frame 67`，无需渲染。

`reference DIR --video --reuse` 只用于动画项目，自动选择输出目录。命中同版本和外观的有效视频时直接复用，缺少时生成，回执 `result.directory` 指向包含 `reference.mp4` 的目录。若要另存输出、生成全部档位或拆分镜头，改用 `reference DIR --video --out 新目录`。详见[参考导出](reference.zh-CN.md#按项目版本和外观取图)。

## 输入限制与常见问题

每条 `--note` 最多 4096 字符，每个意图最多 64 个语义对象，每次提交最多 64 项操作。每个输入文件上限为 8 MiB。单边最多 8192 像素，单帧不超过 16,777,216 像素。镜头最长 300 秒，1–120 fps，最多 7200 帧，总像素上限为 40 亿。帧数需为整数，MP4 需要偶数宽高。

| 错误 | 可以怎样调整 |
| --- | --- |
| `UNKNOWN_TARGET` | 用 `query` 找到稳定 ID，如 `chair_2`，核对锚点和朝向引用 |
| `COLLISION`、`NO_SUPPORT` | 增大间隔，减小道具尺寸，或换到更宽的台面 |
| `BLOCKED_EXIT`、`WALL_INTERSECTION`、`PATH_BLOCKED` | 移开阻挡通道或行走路线的道具，检查门洞高度 |
| `LOCK_CONFLICT` | 查看依附关系，区分锁位置与锁整个对象 |
| `INVALID_ARGUMENTS`、`INVALID_INTENT`、`INVALID_CHANGE` | 核对输入类型、字段路径与 `capabilities` 中的意图和操作示例 |
| `NO_ADAPTER` | 可先用 `--no-preview` 保存布景和检查报告，移到可用的 GPU 环境重放 |
