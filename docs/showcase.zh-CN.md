# Eirru 白模样片与场景示例

想试视频生成，先选一条带提示词的原速短片。想自己改场景，可以从[挪动一把椅子](#从一句话开始)、[给人物换动作](#动作白模--双人近身打斗)或[给同一段戏换船](#按需保留资产与剧本)开始。

## 直接试一条视频

[![双人交锋的导演白模预览，点击查看原速视频](../artifacts/v0.8/duel/rev-000001/video/preview.png)](../artifacts/v0.8/duel/rev-000001/video/reference.mp4)

| 8 秒镜头 | 可编辑场景 | 给模型的原速片 | 配套文字 |
| --- | --- | --- | --- |
| 双人近身交锋 | [JSON](../artifacts/v0.8/duel/rev-000001/scene.json) | [MP4](../artifacts/v0.8/duel/rev-000001/video/reference.mp4) | [简短版](../artifacts/v0.8/duel/rev-000001/prompt-short.txt) · [分段版](../artifacts/v0.8/duel/rev-000001/prompt.txt) |
| 单人让车过街 | [JSON](../artifacts/v0.8/street/rev-000001/scene.json) | [MP4](../artifacts/v0.8/street/rev-000001/video/reference.mp4) | [简短版](../artifacts/v0.8/street/rev-000001/prompt-short.txt) · [分段版](../artifacts/v0.8/street/rev-000001/prompt.txt) |

把同一行的 MP4 和简短版提示词交给支持视频参考的模型。双人交锋看谁先出手、谁来格挡，过街看人物是否等到车尾通过才起步。想更精确地控制时机，可以保留同一条视频，换用分段版提示词。

## 从一句话开始

> 在门左边放一把椅子，让人物面向它。

> 把椅子挪到门右边。人物站在原地跟着转身，机位别动。

[![同一机位下的两次真实渲染。椅子换到门右侧，人物原地转向](../artifacts/v0.3/doorway-pair.png)](../artifacts/v0.3/doorway-pair.png)

把这两句话依次发给 Agent。对照两张图，椅子换了位置，人物在原地转身，门和机位保持不变。[看看这次修改怎么做](natural-language.zh-CN.md#试一次换边)

| 继续试用 | 实际输出 |
| --- | --- |
| 把书桌往右挪三十厘米 | [台灯和盒子随桌移动，盆栽不动](../artifacts/v0.3/study-pair.png) |
| 给房间添置家具，随后只移动柜子 | [Agent 前后对比](../artifacts/v0.3/studio-pair.png) · [房间布局](../examples/language/studio.intent.json) · [移动柜子](../examples/language/move-cabinet.json) |
| 让人物穿过门洞后停留一秒 | [五秒视频](../artifacts/v0.3/through/export-000001/reference.mp4) · [逐秒抽帧](../artifacts/v0.3/through/export-000001/contact.png) |
| 让车先行，再过街。车开快一点 | [原速版](../artifacts/v0.3/street/rev-000001/video/reference.mp4) · [加速版](../artifacts/v0.3/street/rev-000002/video/reference.mp4) |

<details>
<summary>用命令行复现椅子换边</summary>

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

分别打开 `$ROOM/rev-000001/` 和 `$ROOM/rev-000002/` 里的 `preview.png` 与 `plan.png`，对比主视图和俯视图。每版的 `intent.json` 保存布景关系，`scene.json` 保存场景。

</details>

## 导演白模

想看谁先走、在哪里停、相机怎样跟随时，选**导演白模**。用球头和柱身表示人物，把服装、面部和具体步态留给视频模型。

[![人物在路边等车，橙红色球头柱身与蓝色车辆在斑马线前相遇](../artifacts/v0.6/street/director/preview.png)](../artifacts/v0.6/street/director/reference.mp4)

[播放 8 秒过街视频](../artifacts/v0.6/street/director/reference.mp4) · [同一机位的五种外观](../artifacts/v0.6/street/comparison.png) · [比较六种参考模式](#同一镜头切换六种参考)

<details>
<summary>导出这个过街镜头</summary>

在源码根目录用原过街项目的第 1 版直接导出。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
SHOT=$(mktemp -d ./out/director.XXXXXX)
"$BIN" reference artifacts/v0.3/street --revision 1 --appearance director --video --out "$SHOT/street"
```

原速视频在 `$SHOT/street/reference.mp4`。

</details>

## 动作白模 · 双人近身打斗

[![甲在斑马线前出拳，乙抬手格挡，蓝色汽车从身后驶过](../artifacts/v0.7/duel/action/preview.png)](../artifacts/v0.7/duel/action/reference.mp4)

[播放 8 秒原速片](../artifacts/v0.7/duel/action/reference.mp4) · [六档同帧对比](../artifacts/v0.7/duel/comparison.png) · [同镜头导演白模](../artifacts/v0.7/duel/director/reference.mp4) · [可编辑项目](../artifacts/v0.7/duel-project/)

橙红色的甲走出酒吧，紫色的乙从右侧迎上。两人在路边错步交手，车开过后侧步过街。动作白模保留四肢，能看清出拳、格挡和闪避的时机。

<details>
<summary>逐帧看出拳和格挡</summary>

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

[把已有过街项目改为双人镜头](natural-language.zh-CN.md#双人近身打斗)

</details>

## 需要具体步态时

想看清脚步，选**极简剪影**。留意人物转身时如何换脚，以及走上坡时脚底是否贴着地面。

- 原速视频　[上坡转弯再下坡](../artifacts/v0.5/turn/reference.mp4)、[翻坡侧拍](../artifacts/v0.5/hill/minimal/reference.mp4) 和 [垫上转身](../artifacts/v0.5/pivot/reference.mp4)。
- 检查接地　[坡面转弯对比](../artifacts/v0.5/footing/comparison.png) · [连续翻坡对比](../artifacts/v0.5/hill/comparison.png) · [逐帧看支撑点](footing.zh-CN.md#用固定机位看脚有没有滑)

[![坡面转弯的离线预览，开启接地检查后可见双脚支撑点](../artifacts/v0.5/inspection.png)](footing.zh-CN.md#用固定机位看脚有没有滑)

## 按需保留资产与剧本

![同一机位与调度，左为 6.8 米乌篷船，右为 4.5 米敞篷小舟](../artifacts/v0.9/boats.png)

《桥上逢君》共 45 秒、11 个镜头。左边是 6.8 米的乌篷船，右边是 4.5 米的敞篷小舟。换船后，人物走位、船的航线和切镜时刻保持不变。

[乌篷船视频](../artifacts/v0.9/sampan.mp4) · [提示词](../artifacts/v0.9/sampan.txt)　/　[敞篷小舟视频](../artifacts/v0.9/skiff.mp4) · [提示词](../artifacts/v0.9/skiff.txt)

[保存剧本和复用道具](library.zh-CN.md) · [江南水镇场景](../examples/jiangnan/)

## 运行示例前

以下命令在 Eirru 根目录运行。发布包里可以试[双椅与移门](cli-modeling.zh-CN.md)、[车站短片](compose.zh-CN.md#先试-13-秒的车站短片)和 `examples/language/` 中的场景。

用到 `artifacts/`、`examples/jiangnan/` 或 `scripts/` 的例子需要[源码仓库](../README.md)。在仓库根目录将 `EIRRU_BIN` 设为已有程序的绝对路径，或使用[从源码构建](../README.md#从源码构建)的 `target/release/eirru`。渲染图片需要图形设备，导出 MP4 还需要 FFmpeg 和 ffprobe。

## 为自己的镜头生成提示词

给两位演员指定不同服装，方便视频模型区分角色。只想拿到文字时，把第一条 `build` 命令中的 `--video` 换成 `--no-preview`，执行到 `prompt` 即可。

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

[如何使用提示词](reference.zh-CN.md#视频生成时怎么用) · [给角色补充外观和风格](natural-language.zh-CN.md#把角色设定和调度分开)

## 同一镜头切换六种参考

用浏览器打开下面生成的 `$TAKE/review/compare.html`，按数字键 `1` 到 `6` 切换外观，用左右方向键逐帧查看。按 `5` 看走位和机位，按 `6` 看肢体动作。「接地检查」和「半速」只影响预览。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
TAKE=$(mktemp -d ./out/reference.XXXXXX)
"$BIN" reference examples/walk-profile.json --video --appearance minimal --out "$TAKE/minimal"
"$BIN" reference artifacts/v0.3/street --revision 1 --video --all --portable --out "$TAKE/review"
```

第一条命令导出 6 秒侧拍 `$TAKE/minimal/reference.mp4`。第二条生成 8 秒过街对比页。用 `reference` [比较外观](reference.zh-CN.md#直接试用)会保留项目当前的选择，想保存新外观时用 `edit`。

## 让人物走上坡、转弯再下坡

沿用上一节的 `BIN` 和 `TAKE`。先让行人上坡 3.2 米，右转横穿坡面 1.4 米，再右转下坡。最后一条命令用另一段连续翻坡场景生成审片页。

```sh
"$BIN" build --intent examples/language/footing-turn.intent.json --appearance minimal --out "$TAKE/ramp" --video
"$BIN" validate examples/footing-turn.json --all-frames --json
"$BIN" reference examples/footing-hill.json --all --video --portable --out "$TAKE/hill"
```

<details>
<summary>查看早期动画和静帧示例</summary>

## V0.2 动画兼容性

[播放八秒过街样片](../artifacts/v0.2/crossing/reference.mp4) · [单人环绕动作](../artifacts/v0.2/motion-study/reference.mp4) · [汽车加速前后对比](../artifacts/v0.2/speed-comparison.png) · [动画用法](animation.zh-CN.md)

[![人从酒吧走到路边，让车先行后过街。九个画面均取自实际解码的视频](../artifacts/v0.2/keyframes.png)](../artifacts/v0.2/crossing/reference.mp4)

## V0.1 静帧兼容性

| [门洞原图](../artifacts/v0.1/preview.png) | [人物沿 X 轴右移 0.5 米](../artifacts/v0.1/shifted.png) |
| --- | --- |
| ![门洞中的人偶，头顶和鞋底完整可见](../artifacts/v0.1/preview.png) | ![只移动人物，保持相机和门框原位](../artifacts/v0.1/shifted.png) |

[双人台阶场景](../artifacts/v0.1/staging.png)

## 直接渲染 JSON

在源码根目录执行。下列命令使用仓库中的 `examples/doorway.json`、`examples/staging.json` 和 `examples/crossing.json`。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
"$BIN" doctor --json
"$BIN" validate examples/doorway.json --json
"$BIN" render examples/doorway.json --out out/doorway.png --json
"$BIN" render examples/staging.json --out out/staging.png --json
```

用 `--frame` 选取动画中的一帧。只要 PNG 序列时，给 `animate` 加上 `--frames-only`。

```sh
"$BIN" validate examples/crossing.json --all-frames --json
"$BIN" render examples/crossing.json --frame 67 --out out/vehicle.png
RUN=$(mktemp -d ./out/shot.XXXXXX)
"$BIN" animate examples/crossing.json --out "$RUN" --json
```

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

</details>

[返回项目首页](../README.md) · [建模 API](agent-api.zh-CN.md) · [分镜和动画](animation.zh-CN.md) · [历次验收记录](verification/)
