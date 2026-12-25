# B12 · 最后登机

两名旅客在候机厅会合，带着行李经过闸机，沿玻璃廊桥走向舱门。全片 45 秒、11 个连续衔接的镜头，1280 × 720，24 fps。无声，无字幕或检查标记。这个 V0.8 时期的导演白模示例已用 Eirru 2.0.0 重建并通过逐帧检查。

## 从空场景重建

在包含 `examples/airport-b12/` 的[源码仓库根目录](../../docs/showcase.zh-CN.md#运行示例前)运行。可把 `EIRRU_BIN` 设为初始化回执中的 `result.skill.bin`，无需重新编译。脚本使用 Python 3 标准库，渲染成片还需要图形设备、FFmpeg 和 ffprobe。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
SRC=examples/airport-b12
mkdir -p out
RUN=$(mktemp -d ./out/b12.XXXXXX)
python3 "$SRC/build.py" --bin "$BIN" --out "$RUN/take"
python3 "$SRC/check.py" "$RUN/take" --bin "$BIN"
python3 "$SRC/overview.py" "$RUN/take" --bin "$BIN"
```

`build.py` 需要一个尚未创建的输出路径。`--layout` 只写出镜头 JSON，可在无 GPU 环境独立运行。`--preview` 输出各镜头的中间帧。默认输出 `B12.mp4`、`cuts.json`、`story.txt`、`time.json` 和独立的镜头文件夹。`check.py` 对完整视频运行。`overview.py` 截取第 6 镜开头的场景，单独移除部分屋顶、墙面和远景，渲染一张 2560 × 1440 总览图。

## 结构和调度

- `terminal.py` 从空列表建立候机厅、座椅、机坪、塔台和客机。客机由截面及分段翼面近似，尺寸仅用于拍摄参考。
- `entrance.py` 创建 B12 标牌、柜台、隔离带、读卡器、廊桥和舱门。
- `story.py` 指定旅客初始位置、各镜头动作时刻、机位和中文提示词。坐标以米计，Y 轴向上，候机厅地面位于 Y = 0。
- `build.py` 用同一套布景生成 11 份新的动画 JSON。每个镜头接续上一镜的精确终点。Eirru 渲染导演白模并生成单镜提示词，FFmpeg 直接拼接 H.264 视频流。`director.txt` 是按本片剧本整理的单镜提示词。
- `check.py` 解码成片与每个原始镜头，逐帧核对内容和时间戳，并在切镜处检查位置、方向。行人用柱身半径，箱子用外接矩形，障碍物用水平包围盒。间距为 24 fps 采样下的近似值，用于看走位。

第 2、3 镜分别拍一位旅客。窗框、椅背和箱子会形成前景遮挡。箱子跟随甲的位移并保持固定偏移，扫码、手握拉杆、交谈等细节留给下游视频模型。当前场景由 Python 脚本编排，Agent 可直接调整场景参数和镜头。
