# Eirru · 导演白模、提示词与外观档位

自定义几何和机位见 [Agent 建模 API](agent-api.zh-CN.md)。在场景里保持 `output.pass="clay"`，渲染时用 `--appearance` 选择外观。

优先用导演白模确定镜头和节奏。可以直接下载[双人交锋和过街样片及配套提示词](showcase.zh-CN.md#直接试一条视频)，具体用法见[视频生成时怎么用](#视频生成时怎么用)。

需要分清两个人的出手顺序、接触点和闪避时机时，使用 **动作白模**。只指定走位、让行时机、遮挡和运镜时，使用 **导演白模**。让视频模型参考具体步态时，使用 **极简剪影**。检查关节摆动可以切到骨架，检查道具体积或灯光可以切到体块或白模。

[双人交锋视频](../artifacts/v0.7/duel/action/reference.mp4) · [六档同帧对比](../artifacts/v0.7/duel/comparison.png) · [动作与机位验收](verification/v0.7.zh-CN.md)

[导演白模过街视频](../artifacts/v0.6/street/director/reference.mp4) · [过街五档同帧对比](../artifacts/v0.6/street/comparison.png) · [过街调度与机位复核](verification/v0.6.zh-CN.md)

[上坡、横穿和下坡](../artifacts/v0.5/turn/reference.mp4) · [翻坡跟拍](../artifacts/v0.5/hill/minimal/reference.mp4) · [极简过街](../artifacts/v0.5/street/minimal/reference.mp4) · [原速侧拍](../artifacts/v0.5/profile/minimal/reference.mp4) · [行走与转身](../artifacts/v0.5/orbit/reference.mp4) · [穿过门洞](../artifacts/v0.5/through/reference.mp4) · [新旧步态对比](../artifacts/v0.5/comparison.mp4)

V0.5 会把已有的 `walk` 动作按身高、速度和路程分配步长。脚跟先接触地面，重心移过支撑腿后脚尖离地。躯干略前倾，肩胯反向转动，手肘的弯曲稍晚于肩膀摆动。起步、收步和停下都有过渡。现在五个带四肢的档位使用同一套关节位置。要给模型看走路，优先使用上面的单段原速视频。带分屏和半速的版本供人工审片。

## 直接试用

需要交互审片时，在[源码仓库根目录](showcase.zh-CN.md#运行示例前)生成单文件页。已初始化时，可用 `EIRRU_BIN` 指定回执中 `bin` 的绝对路径。以下命令需要可用的图形设备、FFmpeg 和 ffprobe。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
PAIR=$(mktemp -d ./out/duel-review.XXXXXX)
"$BIN" reference examples/duel.json --all --video --portable --out "$PAIR"
```

用浏览器打开 `$PAIR/compare.html`，无需启动服务。页面默认选中导演白模，显示简短版提示词。按 `1` 到 `6` 或点击模式按钮即可切换。`#action` 和 `#director` 分别进入动作白模和导演白模。暂停后用左右方向键或上、下一帧按钮逐帧查看，拖动进度条可直接定位。切换时保留当前播放时间和暂停状态。切到动作白模，在 **第 67 帧** 能同时看到出拳、格挡、汽车和斑马线。帧号从 0 开始。

双人审片页上方的色点对应甲、乙。在动作白模中，「下一次交锋」跳转到下一个出拳时刻并暂停，也可以用 01 至 08 直接定位。点「接地检查」查看甲的脚底，再点「人物甲」切到乙。切换到导演白模时，脚底标记自动关闭。

检查上坡、转弯和下坡时的脚底支撑点，参见[接地检查与原速片源](footing.zh-CN.md#用固定机位看脚有没有滑)。

![侧拍，左上骨架、右上极简、左下体块、右下白模](../artifacts/v0.5/profile/comparison.png)

| 按键 | `--appearance` | 画面信息 | 适合检查 |
| --- | --- | --- | --- |
| 1 | `pose` 骨架 | 细杆连接三维关节，保留头部方向和足底 | 走位、关节摆动、步频 |
| 2 | `minimal` 极简剪影 | 中性灰轮廓，左右肢体用固定的浅深灰区分，简化车辆与布景 | 轮廓、动作先后、构图、遮挡 |
| 3 | `structure` 简化体块 | 在相同轮廓上增加柔和的表面明暗 | 转身方向、体积、前后层次 |
| 4 | `clay` 白模 | 原有关节、车辆细节、投影和接触光照 | 白模审片、详细布景、旧项目重放 |
| 5 | `director` 导演白模 | 同色球头与柱身、简化车辆、中性布景，无四肢和足底标记 | 动作先后、停顿、遮挡、视线转向和运镜 |
| 6 | `action` 动作白模 | 纯色球头、躯干、分段四肢和球拳，保留脚底接地 | 出拳、格挡、下潜、错步与双人位置关系 |

导演白模沿用原人物的身高、根位置和朝向。球心固定在柱轴前方，偏移量为身高的 3%，因此原地向左或向右转时能看出方向。它不随步态摆动。每位人物在一个场景内按 ID 分配标识色，调换对象顺序不会改变配色。最多八种人物颜色，更多人物会复用颜色。切入这一档时关闭并隐藏「接地检查」。导出的 `poses.jsonl` 仍保存原片关节数据，便于还原和核查原始表演。

前三档使用真实三维几何和深度测试。墙、道具和小物体仍可以挡住人物。没有人物时，骨架和极简的差异可能很小。车辆用简化外形和轮胎保留车身朝向与接地位置，车轮没有辐条，逐帧转角仍在轨迹中。骨架是可见关节连杆的画面，未定义 OpenPose 等外部控制模型的关键点协议。

## 选择信息量与分镜输出

自 1.1.0 起，可为自定义组合资产按用途标注细节。构图或剧情必需的主体、遮挡与道具用默认 `core`，只在检查动作时需要的轮辐等用 `action`，窗带、格栅、涂装等用 `decor`。完整白模 `clay` 保留三者。导演白模中的骑手和司机由简化球头与柱身跟随座姿、倾斜和回头，手势或道具所需的肢体保留。动作白模保留关节和接触关系。三档共用相机、动作时间和骨骼求解结果。

多镜头输入使用 `prompt --shot N` 审核单镜文案。用 `animate --split-shots` 或 `reference --video --split-shots` 同时导出整片和每镜素材。可配合 `--note` 统一风格。分镜目录与时间换算见[建模 API](agent-api.zh-CN.md#镜头语义与独立分镜)。

## 从一个镜头输出参考

在源码根目录依次执行，所需的旧场景与 `artifacts/` 归档随源码提供。只有发布包时，可先用包内的 [JSON 意图生成双人交锋和审片页](showcase.zh-CN.md#动作白模--双人近身打斗)。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
REVIEW=$(mktemp -d ./out/review.XXXXXX)
"$BIN" reference examples/doorway.json --out "$REVIEW/still"
"$BIN" reference examples/walk-profile.json --video --out "$REVIEW/walk"
"$BIN" reference examples/motion-study.json --time 3.136 --all --out "$REVIEW/turn"
"$BIN" reference artifacts/v0.3/street --revision 1 --appearance minimal --video --out "$REVIEW/clip"
"$BIN" reference artifacts/v0.3/street --revision 1 --appearance director --video --out "$REVIEW/director"
"$BIN" reference artifacts/v0.3/street --revision 1 --all --video --portable --out "$REVIEW/six"
"$BIN" reference examples/duel.json --appearance action --video --out "$REVIEW/duel"
```

- `still/preview.png` 是导演白模静帧。输出保留输入尺寸，不添加文字、坐标轴、骨骼标签或时间码。
- `walk/reference.mp4` 是跟拍人物从静止起步、行走 6.8 米后停下的侧面参考。`walk/poses.jsonl` 包含 144 帧和画面一致的关节数据。[关节格式和接地验证](footing.zh-CN.md)
- `turn/comparison.png` 按快捷键顺序排布。横屏每行两张，竖屏每行三张。`compare.html` 可以切换六张完整分辨率的原图。
- `clip/reference.mp4` 是可直接交给视频模型的极简视频。每档有独立的首帧、尾帧、预览 PNG、原场景、解析后的时间轴、轨迹、校验报告和 `manifest.json`。
- `director/reference.mp4` 是同一镜头的球头柱身版本。
- `duel/reference.mp4` 是双人交锋原速片。
- `six/compare.html` 是包含六段视频、预览图、六档同帧图和本次导出记录的单文件页面。复制这一份 HTML 即可离线使用。长视频建议省略 `--portable`，保留整个目录。内嵌媒体会增加文件尺寸和浏览器内存占用。

`reference` 读取场景文件或项目目录，默认用导演白模。读取项目时优先使用该版本已保存的档位，省略 `--revision N` 取最新版。每次输出选择新目录或空目录。`--all` 与指定某一档互斥。`--portable` 需要 `--all`。不指定 `--video` 时输出静帧，动画默认取约定的预览帧，另可选 `--frame N` 或 `--time S`。`--video` 输出整段动画，不能同时选择单帧或单个时刻。

## 从布局意图建立项目并保存选择

```sh
"$BIN" build --intent examples/language/doorway.intent.json --appearance minimal --out "$REVIEW/room"
"$BIN" edit "$REVIEW/room" --appearance pose --lock door,camera,actor,chair
"$BIN" edit "$REVIEW/room" --appearance structure
"$BIN" restore "$REVIEW/room" 1
"$BIN" query "$REVIEW/room" --history --json
```

四个版本的档位依次是极简、骨架、体块、极简。只改档位时，`diff.changed_ids` 为空，`diff.appearance_changed` 记录变化。`--lock`、基准版本和请求重试机制仍然生效。只想比较、不想新增版本时使用 `reference`。

用 `--appearance` 显式指定档位。参数也可以写 `--detail`，命令行支持“骨架”“极简”“体块”“白模”“导演白模”“动作白模”六个中文值。

## 兼容以前的工作流

```sh
"$BIN" render examples/doorway.json --appearance minimal --out "$REVIEW/silhouette.png"
"$BIN" render examples/doorway.json --out "$REVIEW/clay.png"
"$BIN" animate examples/motion-study.json --detail pose --frames-only --out "$REVIEW/pose-frames"
```

- 新建项目 `build` 和 0.3 格式场景的 `render`、`animate` 省略档位时选导演白模。旧的 0.1、0.2 格式场景用 `render`、`animate` 直接重放时仍用白模。要看具体攻守，向 Agent 说明「动作白模」，由它传入 `--appearance action`。`edit` 和 `patch` 默认继承项目当前档位，`restore` 默认恢复目标版本的档位。旧回执缺少档位时视为白模。
- 项目档位存在 `receipt.json`，独立导出记录在 `reference.json` 和各档 `manifest.json`。旧场景协议的 `output.pass` 保持 `clay`，直接传 `scene.json` 给旧命令时用 `--appearance` 指定所需外观。场景本身不会因切换档位而改变位置、镜头或动作参数。
- 静帧和 PNG 序列需要可用的图形适配器。输出 H.264 MP4 还需带 libx264 的 FFmpeg、ffprobe 和偶数宽高。直接播放现成的样片无需安装渲染工具。
- 骨架、极简剪影、简化体块和动作白模的俯视图保留采样时刻的肢体动作。导演白模的俯视图显示球头和圆柱。旧白模俯视图继续使用原来的中立姿态，以复现历史输出。

## 按项目版本和外观取图

用 `eirru --json capabilities` 查询 `appearances` 和各入口的默认值。以下命令读取已有的 `street` 项目，临时更换档位。省略 `--revision` 时读取最新版本，省略 `--appearance` 时沿用所选版的外观。

```sh
eirru --json render street --revision 1 --frame 67 --appearance minimal --out minimal.png
eirru --json render street --revision 1 --frame 67 --appearance pose --plan-view --out pose-plan.png
eirru --json reference street --revision 1 --video --reuse --appearance minimal
```

`--reuse` 核对源场景摘要、版本、外观、步态和必要文件，优先复用该版本自带的视频。缺少时在项目内另建 `export-…` 目录，旧步态的视频保留。记录不匹配时返回 `INVALID_EXPORT`，不会覆盖旧视频。可从回执的 `result.directory` 读取视频目录。另存文件时用 `--out DIR` 替换 `--reuse`。

如需将档位保存为新版本，可用 `eirru edit street --base-revision 1 --request-id style-02 --appearance pose`。

## 视频生成时怎么用

从[双人交锋和过街示例](showcase.zh-CN.md#直接试一条视频)选择同一行的 MP4 和提示词，将视频放入模型的参考视频输入框，再粘贴文字。两条原速片都是导演白模，画面不带编辑器和标记。

如果已[生成离线审片页](#直接试用)，可在页面上选择「导演白模」，点「保存参考视频」和「复制提示词」。若浏览器阻止剪贴板操作，页面会全选文字，按复制快捷键即可。

- **简短版**写明人物对应、镜头、走位和关键事件，尽量把具体表演交给模型。可在末尾加上角色、服装、时代或灯光要求。
- **分段版**写明实际取样时长、段落起止、来车方向和经过斑马线的时机。用同一条视频、相同模型设置、相同附加要求，对照两段文字的效果。如果可以固定种子，保持种子一致。
- **单帧**使用对应时刻的位置和构图，页面提供简短版和详细版，不带整段时间线。

六档和两种长度各自保留本页的修改，切换时可随时回来。「恢复原文」只重置当前框。草稿在关闭或刷新后丢失，重要修改先点「保存 TXT」。编辑不会改动已发布的项目。输入框内可正常打字和移动光标。

### 命令行

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
GUIDE=$(mktemp -d ./out/text.XXXXXX)
"$BIN" prompt examples/duel.json --short
"$BIN" prompt artifacts/v0.8/duel --revision 1 --note '甲穿灰色夹克，乙穿黑色衬衫。夜雨刚停。' --out "$GUIDE/duel.txt"
"$BIN" prompt examples/duel.json --frame 67 --json
"$BIN" prompt examples/footing-turn.json --appearance minimal
"$BIN" reference artifacts/v0.8/street --video --all --portable --note '黄昏，街灯初亮。' --out "$GUIDE/page"
```

`prompt` 离线读取项目或场景 JSON，无需 GPU、模型账号或视频文件。省略 `--short` 时输出完整文本。选取单帧可用 `--frame N` 或 `--time S`。`--out` 接受新文件路径，`--json` 同时返回两版文字、`roles`、`camera`、`segments` 和选中的字段。已有场景文件缺少项目意图和已保存的补充要求，用项目目录可以一并读取这些信息。

项目版本、`animate` 和 `reference` 导出目录都会生成 `prompt-short.txt`、`prompt.txt`、`prompt.json`。`--all` 在每个外观子目录中保存相应版本，同时将导演白模的文字放在根目录。`reference.json` 的 `prompt` 和 `prompt_short` 对应该次主要输出，原有的 `guidance` 保留为通用说明。直接用 `render` 仍只写出 PNG。

中文文本由本地规则从已解析的场景、镜头方向、配色与调度生成。导演白模里，拳脚动作只在文字中给出攻守意图。人物超过八位可能复用标识色，手工编写的非标准场景可能只能描述移动和转向。对不在场景数据里的剧情、服装、材质或灯光，可用 [`--note`](natural-language.zh-CN.md#把角色设定和调度分开) 补充。软件不会把素材上传到外部模型。
