# 桥上逢君 · 江南水镇

甲穿过月洞门，乙从长亭走来，两人在石拱桥相遇，看乌篷船从桥下驶出，再结伴下桥。全片 45 秒，11 个镜头，1280 × 720，24 fps，无声。这套导演白模示例已用 Eirru 2.0.0 重建并通过逐帧检查。

## 重建场景与影片

在[源码仓库根目录](../../docs/showcase.zh-CN.md#运行示例前)运行，保留 `examples/jiangnan/`、`sdk/python/` 和 `scripts/` 的相对位置。可把 `EIRRU_BIN` 设为初始化回执中的 `result.skill.bin`，无需重新编译。需要 Python 3.10 或更高版本、图形设备、FFmpeg 和 ffprobe。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
SRC=examples/jiangnan
mkdir -p out
RUN=$(mktemp -d ./out/qiao.XXXXXX)
python3 "$SRC/build.py" --bin "$BIN" --out "$RUN/take"
python3 "$SRC/check.py" "$RUN/take" --bin "$BIN"
python3 "$SRC/overview.py" "$RUN/take" --bin "$BIN"
```

输出目录 `take` 由脚本新建。`build.py` 生成 `Qiao.mp4`、逐镜素材、`cuts.json`、`story.txt`、`story.json`、`sampan.json` 和 `time.json`。`check.py` 写出 `verified.json`。`overview.py` 单独为第 7 镜的第 27 帧（全片 24.125 秒）设置一个岸边机位，输出 2560 × 1440 总览图，保留原影片的俯拍镜头。

## 尝试只改一个机位

修改 `story.py` 中“舟穿石拱”的 `eye`（相机位置）、`aim`（目标点）或 `fov`（垂直视场角）后，沿用上面的变量。以下命令重写场景描述，仅渲染第 6 镜的 3 秒视频。运行时请给 `layout` 和 `water` 留出新的路径。

```sh
python3 "$SRC/build.py" --layout --out "$RUN/layout"
"$BIN" reference "$RUN/layout/06.json" --appearance director --video --out "$RUN/water"
```

仅运行 `--layout` 无需 GPU 和渲染程序。把 `--layout` 换成 `--preview` 并指定 `--bin "$BIN"` 可出 11 张中间帧。以上步骤均不会向资产库或剧本库写入记录。

## 替换船型和保存剧本

`sampan.py` 调用 [Python 辅助库](../../sdk/python/eirru.py)。`boat()` 生成 6.8 米的乌篷船，`boat(length_m=4.5, canopy=False)` 生成敞篷小舟。两者都可以放在同一个 `boat` 实例位置，沿用同一份调度。可在 `build.py` 中修改生成器的实参，并同步 `story.py` 中的船型描述。

```sh
python3 "$SRC/sampan.py" --open --length-m 4.5 --out "$RUN/skiff.json"
"$BIN" asset inspect "$RUN/skiff.json"
"$BIN" story save "$RUN/layout/story.json" --library "$RUN/library"
python3 scripts/replay-story.py qiao --version 1 --bin "$BIN" --library "$RUN/library" --out "$RUN/replay"
```

上面的命令先试做新船，然后重放原版。要批量替换已经拍好的各镜并存成另一版，见 [两版实拍验收](../../scripts/verify-library.py)。[剧本和资产使用说明](../../docs/library.zh-CN.md) 也介绍如何仅保存文字，或日后再从某镜提取船。

## 建模和调度

- `landscape.py` 用米为单位，Y 向上。河道沿 Z 轴，石桥沿 X 轴。桥面和人物落点共用一条高度曲线，桥底由分层石块留出拱洞。
- `architecture.py` 和 `ornament.py` 生成街屋、翘檐、月洞门、塔、长亭、灯笼与柳树。场景从空对象列表搭起，不依赖外部模型。
- `sampan.py` 生成的 156 个部件组成一个实例，共用一条匀速航线和一条运动提示。船在全片第 21.35 秒经过桥心。
- `story.py` 编排每一镜的人物、运镜和中文提示词。`build.py` 把同一布景和接续的走位写入各镜头的独立 JSON，调用 Eirru 导出导演白模，由 FFmpeg 直接拼接视频流。
- `check.py` 解码母片与各段，逐帧核对画面及时间戳。它检查切镜的终点和起点、两人落点与桥面高度、船身相对位置、布景间距、船篷与桥底的净空。间距使用几何包围盒近似，首镜的两人和第 3 镜的甲按设计在画外。

本例由 Python 脚本编排，Agent 可直接修改脚本并重新导出场景。`time.json` 中 `setup_s` 已包含 `build_props_s`，`until_mp4_s` 包含搭景、导出和拼接。再次运行的计时不含最初的构思、编写脚本与试镜。

## 用作视频生成参考

各镜对应文件为 `shot-XX/reference.mp4` 和 `shot-XX/director.txt`。建议从第 6、7 镜开始测试低机位到俯拍的切换。橙红代表甲，紫色代表乙。球头柱身传递站位和节奏，青衫、襦裙、表情、完整步态及水面细节交由视频模型补足。
