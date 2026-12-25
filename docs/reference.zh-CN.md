# 为视频生成选择白模和提示词

先看你希望视频模型跟随什么。只要走位和机位，选**导演白模**。需要看清两个人谁出拳、谁格挡，选**动作白模**。想保留迈步和转身的节奏，选**极简剪影**。

[导演白模过街](../artifacts/v0.6/street/director/reference.mp4) · [双人交锋](../artifacts/v0.7/duel/action/reference.mp4) · [上坡转弯](../artifacts/v0.5/turn/reference.mp4) · [同一画面的六种外观](../artifacts/v0.7/duel/comparison.png)

## 视频生成时怎么用

从[双人交锋和过街示例](showcase.zh-CN.md#直接试一条视频)选择同一行的 MP4 和提示词，将视频放入模型的参考视频输入框，再粘贴文字。两条原速片都是导演白模，画面不带编辑器和标记。

如果已[生成离线审片页](#直接试用)，可在页面上选择「导演白模」，点「保存参考视频」和「复制提示词」。若浏览器阻止剪贴板操作，页面会全选文字，按复制快捷键即可。

- **简短版**写明人物对应、镜头、走位和关键事件，尽量把具体表演交给模型。可在末尾加上角色、服装、时代或灯光要求。
- **分段版**写明实际取样时长、段落起止、来车方向和经过斑马线的时机。用同一条视频、相同模型设置、相同附加要求，对照两段文字的效果。如果可以固定种子，保持种子一致。
- **单帧**使用对应时刻的位置和构图，页面提供简短版和详细版，不带整段时间线。

审片页会分别保留各档位的文字。刷新或关闭页面前，点「保存 TXT」保存修改。

<details>
<summary>用命令行生成提示词</summary>

在[源码仓库根目录](showcase.zh-CN.md#运行示例前)运行。前四条 `prompt` 命令直接读取场景或项目，最后一条 `reference` 导出视频审片页。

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

`prompt` 默认输出完整文本，`--short` 取简短版，`--frame N` 或 `--time S` 选取单帧。`--out` 指定新文件，`--json` 同时返回两版文字以及 `roles`、`camera` 和 `segments`。要包含项目中保存的补充要求，请传入项目目录。

</details>

导出后，`prompt-short.txt` 是简短版，`prompt.txt` 是分段版，`prompt.json` 保存结构化信息。`--all` 为每个档位分别保存提示词，根目录使用导演白模的文字。`render` 只输出图片。

提示词根据场景和动作生成。导演白模省略了拳脚细节，可以用文字交代攻守意图。服装、灯光和画面风格可用 [`--note`](natural-language.zh-CN.md#把角色设定和调度分开) 补充。素材由你选择并交给视频模型。

## 直接试用

想比较同一个镜头的六种白模，可以生成一份离线审片页。在[源码仓库根目录](showcase.zh-CN.md#运行示例前)运行，导出视频需要图形设备、FFmpeg 和 ffprobe。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
PAIR=$(mktemp -d ./out/duel-review.XXXXXX)
"$BIN" reference examples/duel.json --all --video --portable --out "$PAIR"
```

用浏览器打开 `$PAIR/compare.html`。页面默认选中导演白模，显示简短版提示词。按 `1` 到 `6` 或点击模式按钮即可切换。`#action` 和 `#director` 分别进入动作白模和导演白模。暂停后用左右方向键或上、下一帧按钮逐帧查看，拖动进度条可直接定位。切换时保留当前播放时间和暂停状态。切到动作白模，在 **第 67 帧** 能同时看到出拳、格挡、汽车和斑马线。帧号从 0 开始。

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

导演白模的球头略偏向人物正前方，转身时能看出朝向。标识色跟随人物 ID，超过八人时可能重复。想看清步态和支撑点，切到有四肢的档位。导出的 `poses.jsonl` 保留关节数据。

给视频模型用[原速行走片段](../artifacts/v0.5/profile/minimal/reference.mp4)，逐帧比对时再看[半速分屏](../artifacts/v0.5/comparison.mp4)。骨架模式显示三维关节连杆，不输出 OpenPose 关键点。

## 选择信息量与分镜输出

给组合道具标注细节时，影响构图或遮挡的部件用默认的 `core`，用来观察动作的轮辐等部件用 `action`，格栅、涂装等装饰用 `decor`。完整白模 `clay` 保留三者。

以骑手为例，导演白模用球头和柱身表现侧倾和回头，保留手势或道具所需的肢体。动作白模还能看清关节和接触位置。切换外观时，机位和动作时机保持不变。

多镜头输入使用 `prompt --shot N` 审核单镜文案。用 `animate --split-shots` 或 `reference --video --split-shots` 同时导出整片和每镜素材。可配合 `--note` 统一风格。分镜目录与时间换算见[建模 API](agent-api.zh-CN.md#镜头语义与独立分镜)。

## 从一个镜头输出参考

下面的命令使用仓库里的场景和样片。使用发布包时可直接试[双人交锋](showcase.zh-CN.md#动作白模--双人近身打斗)。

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

四版依次是极简、骨架、体块、极简。对比 `diff.appearance_changed` 和 `diff.changed_ids` 可确认只改了外观。临时比较时用 `reference`，可以保留当前版本。

用 `--appearance` 显式指定档位。参数也可以写 `--detail`，命令行支持“骨架”“极简”“体块”“白模”“导演白模”“动作白模”六个中文值。

## 按项目版本和外观取图

用 `eirru --json capabilities` 查询 `appearances` 和各入口的默认值。以下命令读取已有的 `street` 项目，临时更换档位。省略 `--revision` 时读取最新版本，省略 `--appearance` 时沿用所选版的外观。

```sh
eirru --json render street --revision 1 --frame 67 --appearance minimal --out minimal.png
eirru --json render street --revision 1 --frame 67 --appearance pose --plan-view --out pose-plan.png
eirru --json reference street --revision 1 --video --reuse --appearance minimal
```

`--reuse` 核对源场景摘要、版本、外观、步态和必要文件，优先复用该版本自带的视频。缺少时在项目内另建 `export-…` 目录，旧步态的视频保留。记录不匹配时返回 `INVALID_EXPORT`，不会覆盖旧视频。可从回执的 `result.directory` 读取视频目录。另存文件时用 `--out DIR` 替换 `--reuse`。

如需将档位保存为新版本，可用 `eirru edit street --base-revision 1 --request-id style-02 --appearance pose`。

<details>
<summary>重放旧版场景</summary>

## 兼容以前的工作流

```sh
"$BIN" render examples/doorway.json --appearance minimal --out "$REVIEW/silhouette.png"
"$BIN" render examples/doorway.json --out "$REVIEW/clay.png"
"$BIN" animate examples/motion-study.json --detail pose --frames-only --out "$REVIEW/pose-frames"
```


- 新项目和 0.3 格式场景默认用导演白模。`render` 和 `animate` 直接重放 0.1、0.2 格式场景时沿用白模。`edit` 和 `patch` 继承当前档位，`restore` 恢复目标版本的档位。
- 场景中的 `output.pass` 保持 `clay`，用 `--appearance` 切换外观。已有项目的档位记在 `receipt.json`，独立导出记在 `reference.json` 和各档的 `manifest.json`。
- 骨架、极简剪影、简化体块和动作白模的俯视图保留采样时刻的肢体动作。导演白模的俯视图显示球头和圆柱。旧白模俯视图继续使用原来的中立姿态，以复现历史输出。

</details>
