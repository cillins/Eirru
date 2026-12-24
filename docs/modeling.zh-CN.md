# Eirru 白模建模指南

给视频模型的白模主要交代空间、轮廓和动作。把用户最在意的一件事翻译成画面，再决定哪些几何值得建。比如「桥上有人等船，小艇穿桥驶近」需要一个通透的拱洞、一艘船、一条穿过洞口的航线和一个能同时看见人、船、桥的机位。瓦片、衣服、木纹可留给提示词。

## 按画面选手法

| 想让观众看懂什么 | 先怎么搭 | 可借用的代码 |
| --- | --- | --- |
| 街巷纵深、人物尺度 | 先放人，再定门高、路宽和建筑体量。沿路重复门廊，给人留出走位空间 | [柱廊](../examples/agent/colonnade.py)的 `portal`。有弯道时配合下文的 `array_along` |
| 过桥、绕弯、沿坡延伸 | 把中心线写一次，桥面、扶手和立柱共用它。拱洞用两条拱肋围出，留空船道 | [步桥](../examples/agent/footbridge.py)的 `bridge` |
| 一眼看出中式屋檐 | 用檐口、转折、屋脊三个不同宽度的水平截面。近景再补脊线和挑檐 | 同文件的 `shelter` |
| 船首抬起、车身收窄 | 沿长度取最宽处、转折处和两端的截面。用局部偏移抬高船头，保持驾驶舱水平 | [小艇](../examples/agent/skiff.py)的 `skiff` |
| 两个角色交错或追车 | 先定路线、相遇地点和相对速度。仅当手要脱把、乘员要回头时，再给对应主体补关节 | [自动骨骼](../examples/agent/autorig.py)与[切镜](../examples/agent/keyframes.py) |

## 把尺寸和构图放在一起考虑

- **用熟悉的物体定比例。** 步桥示例把身高 1.75 米的人放在桥顶，扶手约高出桥面 1 米。把人移到门边、车旁或近岸，能直观看出场景的尺度。用户给了尺寸时沿用用户的数值。
- **把开口和间距也当成造型。** 桥的净空按水面到拱底的距离计算，船高按水面到篷顶计算。留出间隙才容易看出「穿过」。门洞、巷道、追车避让同理。转弯时给外侧车头和内侧后轮都留空间。
- **让前中后景各做一件事。** 小艇从后景进入桥洞，驶入前景。桥上的人交代尺度，远处水榭交代岸线。镜头贴近水面时，给最近处的船底留边。桥栏如果挡住人物头部，先调整机位高度或横向位置。
- **只细化改变画面的结构。** 远处一座亭子用屋顶和四根柱子就能成立。靠近后，近处可补门廊的厚度、车窗的凹陷、船舷的挑出。用 `core` 保住故事必需的轮廓和遮挡，`action` 留给动作部件，`decor` 留给完整白模的装饰。远处细杆密到连成一片时，减少数量常比加粗更清楚。
- **按运动范围安排镜头。** 车从侧面横穿时在行驶方向留空间，跟拍从斜后方留出前车的位置。物体朝镜头冲来时先构图最近的一刻，再看起点和转折。需要被挡住再露出的角色，保留遮挡的时长。文字描述只解释剧情，动作要落在路径、关键帧或骨骼控制上。

## 直接改一份能出图的场景

![小艇穿桥的第 119 帧。船已出洞，桥上人物和右岸水榭仍在画面里。](../examples/agent/skiff.png)

在所选 Eirru 根目录运行。`BIN` 可直接用初始化回执里的 `bin`。扫掠和放样需要 Eirru 1.2.0 或更高版本，请使用配套的 CLI 和 Python SDK，确认 `capabilities` 有 `result.modeling`。

```sh
BIN=./bin/eirru
if [ ! -x "$BIN" ]; then BIN=./target/release/eirru; fi
"$BIN" --json capabilities
mkdir -p out
RUN=$(mktemp -d ./out/bridge.XXXXXX)
cp examples/agent/footbridge.py examples/agent/skiff.py "$RUN/"
PYTHONPATH=sdk/python python3 -B "$RUN/footbridge.py" "$RUN/bridge.json"
"$BIN" --json render "$RUN/bridge.json" --appearance director --out "$RUN/bridge.png"
PYTHONPATH=sdk/python python3 -B "$RUN/skiff.py" "$RUN/boat.json"
"$BIN" --json validate "$RUN/boat.json" --all-frames > "$RUN/check.json"
"$BIN" --json render "$RUN/boat.json" --frame 119 --appearance director --out "$RUN/near.png"
```

只搭桥时可单独复制 `footbridge.py`。把 `scene` 的 `span` 和 `rise` 改成 13 和 1.7 可拉宽桥跨、抬起拱顶。做船时把两个脚本放在一起。`skiff.py` 复用步桥，换成低机位。在第 65 帧附近船身经过桥洞，第 119 帧最靠近摄影机。需要成片时执行 `"$BIN" --json animate "$RUN/boat.json" --appearance director --out "$RUN/movie"`。保存新版本时换一个输出路径。

## 五种操作怎么组合

以下片段放进自己的 `@eirru.asset` 生成器或场景脚本。坐标按米，Y 向上。先 `import eirru`。这里的 `b` 由资产装饰器传入，单独试形状也可以用 `b = eirru.Builder()`。用 `eirru.instance` 把生成的资产放到场景的 `instances`，完整字段见[建模 API](agent-api.zh-CN.md#用-python-批量建模)。

### 形状沿路径不变，用扫掠

```python
path = [(-3, 0, 0), (0, 0.6, 0), (3, 0, 0)]
b.sweep((2.4, 0.18), path, id="deck")
rail = [(x, y + 1.08, 1.1) for x, y, z in path]
b.sweep(0.085, rail, id="handrail")
```

数字表示圆管直径，二元组表示矩形全宽、全高。`up` 默认取世界上方，决定第一段截面的上向，后续沿折线传递。转角共用截面。需要圆弧时先采样弧上的点，急弯内侧折叠时增大转弯半径或缩小截面。折线须开放，避免相邻重复点和原路折返。直连两点也可直接用 `b.rod`。

### 形状沿轴变化，用放样

```python
b.loft([(3, 5.1, 4.6), (3.27, 3.8, 3), (4.16, 2.6, 0.14)], id="roof")
b.loft([(-2, 1.1, 0.6), (0, 1.6, 0.8), (2, 0.12, 0.28, 0, 0.35)],
       axis="z", profile="ellipse", id="hull")
```

每行写 `(轴向位置, 横向全尺寸, 纵向全尺寸)`，可追加一对截面中心偏移。`axis="y"` 时按 X、Z 排列，`"z"` 时按 X、Y，`"x"` 时按 Y、Z。位置递增，尺寸为正。屋脊或船尖留一点厚度。截面默认矩形，椭圆用 `profile="ellipse"`。

扫掠和放样各生成一个封口部件，支持 `id`、`tone`、`tint`、`detail`。圆截面默认 16 边，`sides` 可设 3 到 64。每个部件支持 2 到 512 个截面，总计至多 8192 个截面点。曲面用于造型，遮挡预警采用保守的包围盒。需要人物沿曲面走动时，按同一条高程线生成动画 `terrain`，静态曲面不会自动变成脚底支撑面。

### 重复和对称，只写一侧

```python
# 接着上面的 rail。桥面在中间，仅镜像扶手与立柱。
for pose in eirru.array_along(rail, count=7):
    x, y, z = pose["at"]
    b.box([x, y - 0.5, z], [0.09, 1, 0.09])
b.extend(eirru.mirror(b.parts[1:], axis="z"))
```

`count` 让首尾对齐，`spacing` 按固定米数跨过折点排列，两者选一个。首尾重合视为闭环，起点只放一次。返回值包含 `at` 和 `yaw_deg`，局部 +Z 朝行进方向，折点采用下一段的水平朝向。需要整组独立移动时可直接写 `eirru.instance(lamp, f"light_{i}", **pose)`。朝侧面摆摊位可用 `yaw_offset=90`。镜像返回副本，`about` 指定镜面所在的坐标。重复镜像时更换 `prefix` 避免重名。

### 放在桥面、台面或水面上

```python
actor = eirru.place_on(crossing, actor, part="deck")
pavilion = eirru.place_on(bank, eirru.instance(shelter(), "hall", at=[8, 0, -2]))
boat = eirru.place_on(water, eirru.instance(skiff(), "boat"), gap=-0.28)
```

`crossing` 是整个桥的实例。用 `part="deck"` 选中桥面，沿竖直线取实际曲面最高交点。即使上方另有顶棚，人物也会站在桥面上。修改步桥脚本里 `actor` 的 `feet` 为 `[3, 0, 0]`，人会从拱顶移到右坡，高度随桥面自动变化。超出所选部件时会提示调整位置。

`bank` 和 `water` 是水平盒体。也可传固定高度、`terrain` 字典或 `height(x, z)` 函数。目标可以是实例、局部部件、盒子、人偶或车。返回副本，保留原来的水平位置和朝向。`gap` 为正留空，为负模拟吃水。按原点所在的一个位置采样，物体保持直立。跨坡长物体用沿线扫掠，车轮和脚步接触由相应运动系统处理。
