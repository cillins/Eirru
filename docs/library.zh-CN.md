# 程序化资产与剧本

只有一句对白，也可以把它存成剧本，之后再补人物、分镜和场景。用 `story save` 保存一版故事。想把这一场的船用到下一场，再用 `asset save` 单独保存这件道具。

如果只是想把已有镜头剪在一起，可以直接[编排短片](compose.zh-CN.md)。

在[源码仓库根目录](showcase.zh-CN.md#运行示例前)运行下面的命令。所有示例共用一个练习目录。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
WORK=$(mktemp -d ./out/story.XXXXXX)
LIB="$WORK/library"
```

## 先留住一个想法

先保存「你也在等船吗？」这句对白，再用「等船」找回剧本。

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

《桥上逢君》有 11 个镜头。下面用 `--layout` 生成场景和剧本，只把剧本存入练习库。重放第 6 镜时，船的造型和运动都随场景一起读出。

这个示例用 Python 3.10+ 运行生成器和整片重放脚本。渲染需要图形设备，导出视频还需要 FFmpeg 和 ffprobe。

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

- 用 [`timeline.transforms`](agent-api.zh-CN.md#关键帧与切镜) 控制整个实例的旋转、缩放和显隐。同一实例不能同时绑定 `move` 和变换轨道。需要让部件独立转动时，把它拆成子实例，用 `parent` 关联主体轨道，用 `pivot` 指定转轴。[升桥示例](../examples/agent/keyframes.py)中的栏杆随桥面抬升，还能绕自身转轴打开。
- 每个镜头保存一份资产副本。更新库里的船不会改变已拍好的镜头。要在多个镜头里换船，修改生成器后重新生成各镜，或替换工作副本中的 `instances[i].asset`，同时更新手写提示词。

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

要把生成器一起保存，用 `--source` 指定 UTF-8 文件。可多次指定，文件名不能重复。文件保存在 `source/`。查看、检索和重放都不会执行附带的源码。保存下一版时，重新指定要保留的文件。

## 存放与边界

默认库在当前目录的 `eirru-library/`。用 `--library` 指定其他目录。只有执行 `save` 才会写入库。可用 `eirru asset list --query 关键词` 按 ID、名称或标签查找资产。

```text
eirru-library/
  assets/<id>/v1/    asset.json  manifest.json  source/
  stories/<id>/v1/   story.json  manifest.json  scenes/  prompts/  source/
```

ID 使用 1 至 80 个英文字母、数字、短横线或下划线。版本为正整数，默认读取最新版本。同一类型、ID 和版本只能保存一次。备份时复制整个库或完整版本目录，保留文件间的相对路径。

每个剧本最多 128 镜，每个归档最多 512 个内容文件、合计 64 MiB，单文件不超过 8 MiB。每镜普通物体加全部资产部件上限为 4096。归档保存可重放的输入与提示词，渲染出的 MP4 单独存放。
