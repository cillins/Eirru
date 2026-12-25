# Eirru 场景示例与兼容性

[返回项目首页](../README.md) · [建模 API](agent-api.zh-CN.md) · [分镜和动画](animation.zh-CN.md)

## 运行示例前

首次使用请看[初始化指南](../README.md#agent-初始化指南)。以下两种方式都可以使用同一个 `eirru` 程序。

- **只有发布包**　进入初始化时记录的 `root` 目录。2.0.0 的 Apple Silicon Mac ZIP 含 [CLI 建模示例](cli-modeling.zh-CN.md)、[13 秒车站短片](compose.zh-CN.md#先试-13-秒的车站短片)和 `examples/language/` 下的 JSON。下文的双人交锋和门口换椅也能直接运行。
- **复现仓库样片**　过街原片、历史项目、机场和江南水镇的脚本或素材随源码提供。选择与 CLI 同版本的源码（例如 [v2.0.0](https://github.com/cillins/Eirru/tree/v2.0.0)），进入源码根目录，把 `EIRRU_BIN` 设为初始化时记录的 `bin` 绝对路径，或按[源码构建说明](../README.md#从源码构建)生成 `target/release/eirru`。

## 按需保留资产与剧本

![同一机位与调度，左为 6.8 米乌篷船，右为 4.5 米敞篷小舟](../artifacts/v0.9/boats.png)

《桥上逢君》的 11 镜共用一个船体生成器。左边的乌篷船有 156 个部件，右边的敞篷小舟有 84 个。两者都只用一条轨道，提示词也只描述一次船的运动。改船型时，保留原有机位、走位和 45 秒的剪辑节奏。

[乌篷船视频](../artifacts/v0.9/sampan.mp4) · [提示词](../artifacts/v0.9/sampan.txt)　/　[敞篷小舟视频](../artifacts/v0.9/skiff.mp4) · [提示词](../artifacts/v0.9/skiff.txt)

- **写代码搭景**　[Python 辅助库](../sdk/python/eirru.py) 将建模函数的参数、部件和锚点打包成一件道具。可以直接使用，想单独复用时再从镜头中取出。
- **按剧本留版本**　只有对白也可以保存。之后可以加入角色、分镜、场景和手写提示词，按台词检索，重放某一镜或导出整片。重放无需原来的建模脚本和单独的资产库。

[从一段对白开始](library.zh-CN.md) · [江南水镇源码](../examples/jiangnan/) · [V0.9 验收与复现](verification/v0.9.zh-CN.md)

## 直接试一条视频

[![双人交锋的导演白模预览，点击查看原速视频](../artifacts/v0.8/duel/rev-000001/video/preview.png)](../artifacts/v0.8/duel/rev-000001/video/reference.mp4)

| 8 秒镜头 | 可编辑场景 | 给模型的原速片 | 配套文字 |
| --- | --- | --- | --- |
| 双人近身交锋 | [JSON](../artifacts/v0.8/duel/rev-000001/scene.json) | [MP4](../artifacts/v0.8/duel/rev-000001/video/reference.mp4) | [简短版](../artifacts/v0.8/duel/rev-000001/prompt-short.txt) · [分段版](../artifacts/v0.8/duel/rev-000001/prompt.txt) |
| 单人让车过街 | [JSON](../artifacts/v0.8/street/rev-000001/scene.json) | [MP4](../artifacts/v0.8/street/rev-000001/video/reference.mp4) | [简短版](../artifacts/v0.8/street/rev-000001/prompt-short.txt) · [分段版](../artifacts/v0.8/street/rev-000001/prompt.txt) |

下载同一行的 MP4 和提示词。将 MP4 放进目标模型的视频参考输入框，先粘贴简短版，再用同一段参考片和相同设置试分段版。重点看两人是否互换身份、交手是否有先后、车尾通过后才起步，以及是否照搬了球头柱身或标识色。需要在浏览器里编辑文字或逐帧检查时，按下节命令生成离线审片页。

## 为自己的镜头生成提示词

以下命令可在发布包或源码根目录执行。只生成文字时，给 `build` 加 `--no-preview` 并去掉 `--video`，运行到 `prompt` 即可，无需渲染或联网。

```sh
BIN="${EIRRU_BIN:-./bin/eirru}"
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
GUIDE=$(mktemp -d ./out/guide.XXXXXX)
"$BIN" build --intent examples/language/duel.intent.json --appearance director --out "$GUIDE/pair" --video
"$BIN" prompt "$GUIDE/pair" --short --note '甲穿深色外套，乙穿白衬衫。' --out "$GUIDE/take.txt"
"$BIN" reference "$GUIDE/pair" --video --all --portable --out "$GUIDE/review"
```

`$GUIDE/pair/rev-000001/video/` 下有原速 `reference.mp4`、`prompt-short.txt`、`prompt.txt` 和 `prompt.json`。最后一条命令生成 `$GUIDE/review/compare.html`。`prompt --note` 只改变本次输出，若要随项目保存，用 `build --note` 或 `edit --note`。已有项目直接交给 `prompt` 即可读取当前版，传 `--revision N` 可指定历史版本。

[提示词与档位说明](reference.zh-CN.md#视频生成时怎么用) · [角色与风格补充](natural-language.zh-CN.md#把角色设定和调度分开) · [V0.8 验收与复现](verification/v0.8.zh-CN.md)

## 动作白模 · 双人近身打斗

[![甲在斑马线前出拳，乙抬手格挡，蓝色汽车从身后驶过](../artifacts/v0.7/duel/action/preview.png)](../artifacts/v0.7/duel/action/reference.mp4)

[播放 8 秒原速片](../artifacts/v0.7/duel/action/reference.mp4) · [六档同帧对比](../artifacts/v0.7/duel/comparison.png) · [同镜头导演白模](../artifacts/v0.7/duel/director/reference.mp4) · [可编辑项目](../artifacts/v0.7/duel-project/) · [逐帧核对结果](verification/v0.7.zh-CN.md)

橙红色的甲走出酒吧，紫色的乙从右侧迎上。两人在路边错步交手，车开过后侧步过街，最后保持戒备。沿用原片的 8 秒连续背后跟拍和车辆时序。球头、球拳和简化四肢保留接触、闪避和重心变化，服装与面部留给视频模型生成。

运行以下命令后，在浏览器打开 `$PAIR/review/compare.html`。按 `6` 切到动作白模，点 **02** 查看第 67 帧的格挡，点 **03** 或 **06** 检查下潜。打开「接地检查」，点「人物甲」切到乙。交锋编号、人物标识和支撑点只在页面上显示。

```sh
BIN="${EIRRU_BIN:-./bin/eirru}"
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
PAIR=$(mktemp -d ./out/duel.XXXXXX)
"$BIN" build --intent examples/language/duel.intent.json --appearance action --out "$PAIR/project"
"$BIN" reference "$PAIR/project" --video --appearance action --out "$PAIR/movie"
"$BIN" reference "$PAIR/project" --all --video --portable --out "$PAIR/review"
```

源码仓库中的[场景 JSON](../examples/duel.json) 也能直接用 `render` 或 `animate` 重放。当前双人打斗意图编排一对人物的八次交锋，支持高位、中段、格挡和下潜。仅切换「动作白模」会保留当前剧情。[把已有过街项目改为双人镜头](natural-language.zh-CN.md#双人近身打斗)

## 导演白模

只想指定谁先走、在哪里停、镜头怎样跟随时，选择 **导演白模**。同色球头与圆柱组成一个人物，整体移动和转向，不绘制四肢、关节和脚印。车辆保留车身轮廓和车轮，环境使用中性灰。六种模式共享场景、机位和时间轴。

[![人物在路边等车，橙红色球头柱身与蓝色车辆在斑马线前相遇](../artifacts/v0.6/street/director/preview.png)](../artifacts/v0.6/street/director/reference.mp4)

[播放 8 秒过街视频](../artifacts/v0.6/street/director/reference.mp4) · [V0.6 五档同帧对比](../artifacts/v0.6/street/comparison.png) · [逐帧验收记录](verification/v0.6.zh-CN.md)

在源码根目录用原过街项目的第 1 版直接导出。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
SHOT=$(mktemp -d ./out/director.XXXXXX)
"$BIN" reference artifacts/v0.3/street --revision 1 --appearance director --video --out "$SHOT/street"
```

原速视频保存在 `$SHOT/street/reference.mp4`。中文也可写 `--appearance 导演白模`。需要切换档位时，按[六档对比示例](#同一镜头切换六种参考)导出审片页。

## 需要具体步态时

**脚底逆运动学（IK）默认启用。** 行走时锁住承重的脚跟或前掌，脚底随坡面倾斜。转身时先把重心移到支撑腿，再抬起另一只脚调整方向。原项目可以直接重新导出，旧 MP4 保持原样。

- 给视频模型使用的原速极简片源有 [上坡转弯再下坡](../artifacts/v0.5/turn/reference.mp4)、[翻坡侧拍](../artifacts/v0.5/hill/minimal/reference.mp4) 和 [垫上转身](../artifacts/v0.5/pivot/reference.mp4)。
- 人工审片可看 [坡面转弯四档对比图](../artifacts/v0.5/footing/comparison.png)、[翻坡四档对比图](../artifacts/v0.5/hill/comparison.png) 和 [V0.4.1 与 V0.5 同机位对比片](../artifacts/v0.5/comparison.mp4)。要检查脚底支撑点，按[接地指南](footing.zh-CN.md#用固定机位看脚有没有滑)生成交互预览。

[![坡面转弯的离线预览，开启接地检查后可见双脚支撑点](../artifacts/v0.5/inspection.png)](footing.zh-CN.md#用固定机位看脚有没有滑)

## 同一镜头切换六种参考

在源码根目录生成侧拍视频和过街审片页。用浏览器打开 `$TAKE/review/compare.html`，按数字键 `1` 到 `6` 切换模式，用左右方向键逐帧检查。`5` 是导演白模，`6` 是动作白模。除导演白模外，其余档位可以打开「接地检查」查看支撑点。「接地检查」和「半速」都只影响预览。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
TAKE=$(mktemp -d ./out/reference.XXXXXX)
"$BIN" reference examples/walk-profile.json --video --appearance minimal --out "$TAKE/minimal"
"$BIN" reference artifacts/v0.3/street --revision 1 --video --all --portable --out "$TAKE/review"
```

第一条导出命令得到 6 秒侧拍 `$TAKE/minimal/reference.mp4` 和逐帧关节数据 `$TAKE/minimal/poses.jsonl`。第二条生成可单独传递的 8 秒过街对比页 `$TAKE/review/compare.html`。预览页不需要服务器。自己导出 MP4 需要 FFmpeg 和 ffprobe。

新项目和独立场景的 `reference` 默认使用导演白模，已有项目保留已保存的外观。`render`、`animate` 读取 V0.1 与 V0.2 场景时沿用历史白模，V0.3 场景默认用导演白模。前面的 `--appearance action` 明确指定了动作白模。项目可以执行 `edit 项目目录 --appearance minimal` 保存偏好，再次编辑会沿用。只想比较外观时直接用 `reference`，项目历史保持不变。

[参考模式用法](reference.zh-CN.md) · [V0.4.1 步态验收](verification/v0.4.1.zh-CN.md) · [V0.4 验收](verification/v0.4.zh-CN.md) · [结构化布局与 Agent 用法](natural-language.zh-CN.md) · [V0.3 验收](verification/v0.3.zh-CN.md) · [设计文档](Director-Engine.zh-CN.md) · [布局与修改样例](../examples/language/)

## 让人物走上坡、转弯再下坡

```sh
"$BIN" build --intent examples/language/footing-turn.intent.json --appearance minimal --out "$TAKE/ramp" --video
"$BIN" validate examples/footing-turn.json --all-frames --json
"$BIN" reference examples/footing-hill.json --all --video --portable --out "$TAKE/hill"
```

第一条命令读取 JSON 意图，让行人从左往右走上坡 3.2 米，右转横穿坡面 1.4 米，再右转下坡。第二条按帧检查接地与构图。第三条用连续翻坡场景导出单文件审片页，内含六档视频。

## 从一句话开始

将下面两句需求依次交给 Agent。对应的 CLI 操作分别读取布局意图和局部修改清单。

“在门左边放一把椅子，让人物面向它。” → “把椅子挪到右边，其他保持不变。”

[![同一机位下的两次真实渲染。椅子换到门右侧，人物原地转向](../artifacts/v0.3/doorway-pair.png)](../artifacts/v0.3/doorway-pair.png)

在发布包或源码根目录执行。

```sh
BIN="${EIRRU_BIN:-./bin/eirru}"
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
mkdir -p out
ROOM=$(mktemp -d ./out/room.XXXXXX)
"$BIN" build --intent examples/language/doorway.intent.json --out "$ROOM"
"$BIN" patch "$ROOM" examples/language/chair-right.json --base-revision 1 --lock camera,door,actor.position
"$BIN" query "$ROOM" --history --json
```

在 `$ROOM/rev-000001/` 与 `$ROOM/rev-000002/` 中分别查看 `preview.png` 和 `plan.png`。每版的 `intent.json` 保存布景关系，`scene.json` 可以交给 `validate`、`render` 或 `animate`。不需要 GPU 时可在创建和修改命令中加入 `--no-preview`。Agent 可用 `eirru capabilities` 查询可用的对象和关系，再用 `eirru build --intent FILE --dry-run` 检查布局。

| 继续试用 | 实际输出 |
| --- | --- |
| 把书桌往右挪三十厘米 | [台灯和盒子随桌移动，盆栽不动](../artifacts/v0.3/study-pair.png) |
| 给房间添置家具，随后只移动柜子 | [Agent 前后对比](../artifacts/v0.3/studio-pair.png) · [房间布局](../examples/language/studio.intent.json) · [移动柜子](../examples/language/move-cabinet.json) |
| 让人物穿过门洞后停留一秒 | [五秒视频](../artifacts/v0.3/through/export-000001/reference.mp4) · [逐秒抽帧](../artifacts/v0.3/through/export-000001/contact.png) |
| 让车先行，再过街。车开快一点 | [原速版](../artifacts/v0.3/street/rev-000001/video/reference.mp4) · [加速版](../artifacts/v0.3/street/rev-000002/video/reference.mp4) |

## V0.2 动画兼容性

[播放八秒过街样片](../artifacts/v0.2/crossing/reference.mp4) · [单人环绕动作](../artifacts/v0.2/motion-study/reference.mp4) · [汽车加速前后对比](../artifacts/v0.2/speed-comparison.png) · [动画用法](animation.zh-CN.md) · [V0.2 验收](verification/v0.2.zh-CN.md)

[![人从酒吧走到路边，让车先行后过街。九个画面均取自实际解码的视频](../artifacts/v0.2/keyframes.png)](../artifacts/v0.2/crossing/reference.mp4)

## V0.1 静帧兼容性

| [门洞原图](../artifacts/v0.1/preview.png) | [人物沿 X 轴右移 0.5 米](../artifacts/v0.1/shifted.png) |
| --- | --- |
| ![门洞中的人偶，头顶和鞋底完整可见](../artifacts/v0.1/preview.png) | ![只移动人物，保持相机和门框原位](../artifacts/v0.1/shifted.png) |

还可以查看 [双人台阶场景](../artifacts/v0.1/staging.png)、[641 像素宽的读回测试](../artifacts/v0.1/width-641.png) 和 [V0.1 验收记录](verification/v0.1.zh-CN.md)。

## 直接渲染 JSON

在源码根目录执行。下列命令使用仓库中的 `examples/doorway.json`、`examples/staging.json` 和 `examples/crossing.json`。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
"$BIN" doctor --json
"$BIN" validate examples/doorway.json --json
"$BIN" render examples/doorway.json --out out/doorway.png --json
"$BIN" render examples/staging.json --out out/staging.png --json
```

只需给动画文件加上时间选择即可渲染一张图片。导出 MP4 时，PATH 中还需有带 libx264 的 FFmpeg 和 ffprobe。只要 PNG 序列时，在 `animate` 后加上 `--frames-only`。每次导出使用新目录，防止与上次结果混在一起。

```sh
"$BIN" validate examples/crossing.json --all-frames --json
"$BIN" render examples/crossing.json --frame 67 --out out/vehicle.png
RUN=$(mktemp -d ./out/shot.XXXXXX)
"$BIN" animate examples/crossing.json --out "$RUN" --json
```

去掉 `--json` 可查看简短的人类可读结果。源码构建时加 `--bins` 还会生成兼容命令 `director`，保留了[设计文档](Director-Engine.zh-CN.md)第 11 节的调用方式和 `director.scene/0.1` 协议。2.0.0 的预编译包只提供 `bin/eirru`。

## 修改 V0.1 静帧场景

复制 [门洞输入](../examples/doorway.json)，在 `objects` 中找到 `id` 为 `actor` 的对象，把 `feet` 从 `[0, 0, 1.5]` 改成 `[0.5, 0, 1.5]`。也可以直接渲染已经准备好的[右移版本](../artifacts/v0.1/shifted.json)。

```sh
"$BIN" validate artifacts/v0.1/shifted.json --json
"$BIN" render artifacts/v0.1/shifted.json --out out/shifted.png --json
```

坐标使用右手系，Y 向上，向量顺序为 X、Y、Z，长度单位为米。屏幕坐标以左上角为原点，向右和向下为正。

| 字段 | 规则 |
| --- | --- |
| `schema`、`id`、`revision`、`seed` | 版本固定为 `director.scene/0.1`。ID 为非空字符串，修订号和种子为无符号整数。静帧没有随机动作。 |
| `objects` | 支持空数组和两类对象的任意组合。对象 ID 在场景内唯一。 |
| `kind: box` | `center` 为中心坐标，`size` 为三个方向的完整正边长，盒子与坐标轴对齐。 |
| `kind: mannequin` | `feet` 是双脚中点，`height` 从鞋底量到头顶。直立人偶的 `forward` 在 XZ 平面上的投影决定朝向，不能为零。 |
| `camera` | `eye` 与 `target` 必须不同。`up` 非零且不能与视线平行。垂直视场角 `fov_y_deg` 在 0° 和 180° 之间，且 `0 < near < far`。投影矩阵须在单精度下可逆。 |
| `output` | `pass` 为 `clay`，`width` 与 `height` 为正整数。输出为从上到下排列的 8 位 sRGB RGBA PNG。 |

输入上限为 8 MiB、4096 个对象。单边不超过 8192 像素，总像素数不超过 16,777,216，还受设备纹理尺寸限制。所有数据都来自输入场景。动作白模和导演白模用人物 ID 分配标识色，几何与机位来自场景数据。
