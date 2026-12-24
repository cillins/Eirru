# 程序化资产与剧本

已有不同场景或要重新剪辑时，直接用 [`eirru compose`](compose.zh-CN.md) 编排镜头。一份 JSON 可引用多个动画或静帧。默认硬切，只有逐镜指定才会使用叠化或淡黑。

想先试戏，按 [Agent 建模 API](agent-api.zh-CN.md) 写代码搭景，直接出白模。想留住一版故事，用 `story save`。如果某个道具在下一部戏里还用得上，再单独用 `asset save`。这三步可以分开做。

在[源码仓库根目录](showcase.zh-CN.md#运行示例前)执行，后文会用到仓库中的 `examples/jiangnan/` 和 `scripts/replay-story.py`。可以复用初始化回执中的 `bin`，或先运行 `cargo build --release --locked --bins`。以下例子共用一个新建的练习目录。只有明确执行 `save` 才会向指定库写入内容。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
WORK=$(mktemp -d ./out/story.XXXXXX)
LIB="$WORK/library"
```

## 先留住一个想法

只有正文时也能保存。下面将一段 UTF-8 对白转成草稿，归档后按台词找回。

```sh
printf '第一场  雨巷\n\n甲：你也在等船吗？\n' > "$WORK/night.md"
"$BIN" story draft "$WORK/night.md" --id night --title 夜渡 --out "$WORK/night.json"
"$BIN" story inspect "$WORK/night.json"
"$BIN" story save "$WORK/night.json" --library "$LIB"
"$BIN" story list --query 等船 --library "$LIB"
"$BIN" story show night --version 1 --out "$WORK/edit" --library "$LIB"
```

修改 `edit/story.json`，把 `version` 改成 `2`，可继续写正文、添加人物、给分镜附上场景。保存新版时将编辑后的文件传给 `story save`。旧版保留原文与换行。检索范围包括 ID、标题、标签、正文、人物描述、镜头名和调度。

下面是可以单独保存的第二版剧本。

```json
{
  "schema": "eirru.story/1",
  "id": "night",
  "version": 2,
  "title": "夜渡",
  "text": "雨停了。甲问乙是否也在等船，乙望向桥洞。",
  "characters": {"a": "甲，提灯的旅人", "b": "乙，撑伞的船家"},
  "tags": ["江南", "夜戏"],
  "shots": [
    {"id": "01", "name": "等船", "direction": "固定远景。两人隔着石阶站定。"},
    {"id": "02", "name": "回望", "direction": "沿乙的视线缓慢推向桥洞。"}
  ]
}
```

镜头按 `shots` 数组顺序排列。镜头可以暂时只有文字。加上 `"scene": "scenes/02.json"` 后即可重放该镜，路径相对剧本文件，指向完整的 Eirru 场景或动画 JSON。归档时会校验场景并复制进版本目录。每镜可选 `appearance`，默认 `director`。填写 `prompt` 可保留定稿提示词，留空时请省略该字段，系统按场景和 `direction` 生成简短版。

## 从剧本重放镜头或整片

江南示例用代码生成 11 镜、船和剧本。`--layout` 只写工作文件，无需 GPU。下列命令只归档剧本，`asset list` 仍为空。

```sh
python3 examples/jiangnan/build.py --layout --out "$WORK/qiao"
"$BIN" story save "$WORK/qiao/story.json" --library "$LIB"
"$BIN" asset list --library "$LIB"
"$BIN" story replay qiao --version 1 --shot 06 --library "$LIB" --out "$WORK/frame"
"$BIN" story replay qiao --version 1 --shot 06 --video --library "$LIB" --out "$WORK/shot"
python3 scripts/replay-story.py qiao --version 1 --library "$LIB" --bin "$BIN" --out "$WORK/film"
```

- `frame/preview.png` 供快速看构图。动画取预览帧，静态场景直接出图。
- `shot/reference.mp4` 配 `shot/director.txt` 可直接交给视频模型。`director.txt` 保持归档时的文字。`prompt-short.txt`、`prompt.txt` 和 `prompt.json` 是本次根据场景与调度生成的另一组可编辑提示词。
- `film/reference.mp4` 是整片，`film/director.txt` 按镜头列出配套文字，`film/cuts.json` 记录各镜的起始帧、结束帧（不含）和文件路径。每镜的完整输出都在 `film/shot-编号/` 下。整片只接受都有动画、帧率和尺寸统一的分镜，使用 FFmpeg 拼接视频流，再用 ffprobe 校验时长与帧数。
- 生成场景和整片脚本用 Python 3.10+ 标准库。出图需要可用的图形适配器。视频另需 `ffmpeg` 和 `ffprobe` 在 PATH 中。

要续写或改拍时，用 `story show qiao --version 1 --out 新目录` 取副本，修改 `story.json` 和相应的场景文件后另存新版本。手工提示词应写在镜头的 `prompt` 字段，单改 `prompts/*.txt` 不会改变下一版的内容。

## 用函数搭出道具

`sdk/python/eirru.py` 提供生成器、实例和剧本辅助函数。以下例子从项目根目录运行，只在练习目录里写一份参数化牌楼。

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=sdk/python python3 - "$WORK/gate.json" <<'PY'
import sys
import eirru

@eirru.asset("gate", label="牌楼", tags=("古建", "入口"))
def gate(b, *, bays=2, span=3.0):
    for i in range(bays + 1):
        x = (i - bays / 2) * span
        b.box([x, 1.5, 0], [.28, 3, .28], profile="cylinder")
    b.box([0, 3.2, 0], [bays * span + .7, .4, .8])
    b.anchor("entrance", [-span / 2, 0, 0])

definition = gate(bays=4)
eirru.write(sys.argv[1], definition)
placed = eirru.instance(definition, "north_gate", anchor="entrance",
                        at=(2, 0, 3), yaw_deg=90, scale=0.8)
# 将 placed 加入 0.3 场景的 instances 数组即可。
PY
"$BIN" asset inspect "$WORK/gate.json"
```

- 资产 `eirru.asset/1` 保存名称、版本、标签、实际参数、局部部件及锚点。参数支持数字、布尔和字符串。生成器自行定义参数范围。改尺寸或结构时重新调用生成器，直接改 `parameters` 只会修改记录。
- 长度单位是米，Y 向上，局部 +Z 为正前方。`box` 支持标准盒及 `cylinder`、`sphere`、`narrow_top`、`narrow_base`、`leaf` 轮廓，可选 `yaw_deg` 和 `tone`。`b.extend` 可接入已有的局部盒体字典。
- `director.scene/0.3` 和 `director.animation/0.3` 顶层可加入 `instances`。每个实例嵌入一份资产，`id` 为该镜的独立调度名。`at` 指实例原点，`yaw_deg` 与 `scale` 设定初始朝向与等比缩放。传入 `anchor` 会反算原点，使指定锚点落在目标坐标，锚点方向用于查询。
- 时间轴的 `move` 和跟拍、环绕机位可以直接引用实例 ID。`move.to` 指定实例原点的终点，部件随整体平移，提示词按实例描述。
- 从 1.1.0 起，可用 [`timeline.transforms`](agent-api.zh-CN.md#关键帧与切镜) 控制整个实例的旋转、缩放和显隐。同一实例不能同时绑定 `move` 和变换轨道。需要让部件独立转动时，把它拆成子实例，用 `parent` 关联主体轨道，用 `pivot` 指定转轴。[升桥示例](../examples/agent/keyframes.py)中的栏杆随桥面抬升，还能绕自身转轴打开。
- 实例随场景冻结。保存新资产版本不会悄悄改变已归档的镜头。跨镜改造时可在生成器中换一次定义后重建各镜，或像 [双版本验收](../scripts/verify-library.py) 一样替换工作副本中各镜的 `instances[i].asset`，并同步手写提示词。

## 想复用时再单独保存

从第 6 镜提取船，保存到练习库，然后在第 7 镜加入一艘缩小的船。提取时保留局部尺寸和锚点，去掉该镜使用的平移、摆角、缩放和临时别名。

```sh
"$BIN" asset extract "$WORK/qiao/06.json" --instance boat --out "$WORK/boat.json"
"$BIN" asset save "$WORK/boat.json" --library "$LIB" \
  --source examples/jiangnan/sampan.py --source sdk/python/eirru.py
"$BIN" asset list --query 江南 --library "$LIB"
"$BIN" asset show sampan --version 1 --library "$LIB" --out "$WORK/boat"
"$BIN" asset place sampan --version 1 --library "$LIB" --scene "$WORK/qiao/07.json" \
  --instance ferry --label 远船 --anchor bow --at=-2.3,-2.46,0 \
  --yaw-deg 180 --scale 0.75 --out "$WORK/two.json"
"$BIN" validate "$WORK/two.json"
python3 "$WORK/boat/source/sampan.py" --open --length-m 4.5 --out "$WORK/skiff.json"
"$BIN" asset inspect "$WORK/skiff.json"
```

`--source` 只复制明确传入的 UTF-8 文件，按文件名存入 `source/`，可以多次指定，不能重名。重放、查看、检索都不会执行所附源码。示例最后一条 Python 命令由作者主动运行可信的生成器，得到独立的敞篷小舟。要保留源码到下一版，保存时再次指定需要的文件。

## 存放与边界

默认库在当前目录的 `eirru-library/`。`--library` 可指向另外的本地目录。新建、查看、渲染和提取工作文件都不会自动发布。可在命令前加 `--json` 获取统一回执。用 `eirru capabilities` 查看内置形状，用 `eirru asset list --query 关键词` 按 ID、名称或标签查找已入库的资产。

```text
eirru-library/
  assets/<id>/v1/    asset.json  manifest.json  source/
  stories/<id>/v1/   story.json  manifest.json  scenes/  prompts/  source/
```

ID 使用 1 至 80 个英文字母、数字、短横线或下划线。版本为正整数。未指定版本时读取数值最大的版本。同一类型、ID 和版本只能保存一次。指定新的输出路径，避免覆盖已有文件。备份时整体复制库目录或一个完整的版本目录，保留相对位置。加载会检查文件的 CRC32，便于发现损坏。库是本地文件，重要内容请自行备份。

每个剧本最多 128 镜，每个归档最多 512 个内容文件、合计 64 MiB，单文件不超过 8 MiB。每镜普通物体加全部资产部件上限为 4096。归档保存可重放的输入与提示词，渲染出的 MP4 单独存放。
