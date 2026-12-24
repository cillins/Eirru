# Eirru · 脚底逆运动学与接地检查

脚底逆运动学从 V0.5 起默认启用。本页的样片和[验收记录](#v05-验收记录)保留当时的四档对比。用 2.0.0 的 `reference --all` 重新导出时会得到六档，检查脚步可选极简剪影或动作白模。

**给视频模型的原速片源**有 [上坡、两次转弯再下坡](../artifacts/v0.5/turn/reference.mp4)、[连续翻坡](../artifacts/v0.5/hill/minimal/reference.mp4) 和 [垫上转身](../artifacts/v0.5/pivot/reference.mp4)。三段均为极简剪影、1280 × 720、24 帧/秒，无文字、分屏、支撑点或地面刻度。

[同机位对比片](../artifacts/v0.5/comparison.mp4) 供人工审片。左侧为 V0.4.1，右侧为 V0.5。前 5 秒是环绕行走与转向，接着是垫上转身，最后 4 秒半速放大了脚部。

## 用固定机位看脚有没有滑

先看[带刻度的转弯视频](../artifacts/v0.5/footing/minimal/reference.mp4)或[四档同帧对比图](../artifacts/v0.5/footing/comparison.png)。需要逐帧检查时，在源码仓库根目录运行以下命令。导出视频需要可用的图形设备、FFmpeg 和 ffprobe。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
REVIEW=$(mktemp -d ./out/foot-review.XXXXXX)
"$BIN" reference examples/footing-turn.json --video --all --portable --out "$REVIEW/turn"
"$BIN" reference examples/footing-hill.json --video --all --portable --out "$REVIEW/hill"
```

在浏览器打开 `$REVIEW/turn/compare.html`，按 `2` 切到极简剪影，选「接地检查」。地面刻度沿水平方向每隔 0.5 米一条。橙点代表人物右脚的支撑点，蓝点代表左脚。抬起的脚不画点。随着脚跟落地、脚掌放平和前掌蹬离，承重点会在鞋底转移。判断滑动时，观察同一承重点在同一段支撑期间是否偏离地面位置。

![坡面上的双脚交接，一只脚以脚跟着地，另一只脚以前掌蹬离](../artifacts/v0.5/inspection.png)

- 点「定位转弯」停在第 76 帧，再点一次到第 141 帧。按左右方向键逐帧检查。第 46 帧是上坡时的双脚交接，第 111 帧横穿坡面，第 184 帧正在下坡。帧号从 0 开始。
- 按 `1` 至 `4` 切换骨架、极简剪影、简化体块和白模。点「半速」可把预览放慢到 0.5 倍，下载的 MP4 维持原速。检查点只在页面显示。刻度属于审片场景，给生成模型请用上方无刻度片源。
- `$REVIEW/hill/compare.html` 对应[连续翻坡](../artifacts/v0.5/hill/comparison.png)，使用跟拍机位。机位移动时，锁在地面的点会随透视改变屏幕位置。检查点按相机投影显示，可能透过遮挡物可见。
- 新导出的页面内嵌六档视频，可离线单独打开。导演白模不显示脚底支撑点，检查步态时请切换到有四肢的档位。重新导出不会修改已有视频或项目历史。

## 自己生成一条

在源码仓库根目录执行。只运行 `validate` 无需图形设备。修改坡度的命令使用 `jq`。

```sh
BIN="${EIRRU_BIN:-./target/release/eirru}"
mkdir -p out
RUN=$(mktemp -d ./out/footing.XXXXXX)
"$BIN" build --intent examples/language/footing-turn.intent.json --appearance minimal --out "$RUN/bend" --video
jq '.sequence.slope.grade = 0.15' "$RUN/bend/rev-000001/intent.json" > "$RUN/grade.json"
"$BIN" edit "$RUN/bend" --intent "$RUN/grade.json" --base-revision 1 --lock camera --video
"$BIN" validate examples/footing-turn.json --all-frames --json
"$BIN" animate examples/footing-hill.json --appearance minimal --out "$RUN/hill"
```

也可手动编辑意图副本。使用 `studio` 空场地和一名行人，在 `sequence.slope.grade` 填写有符号的坡度比，如 `0.18` 表示上坡 18%。距离按水平投影计算，折返时表示单程。修改坡度保留原机位、平面路线与总时长。横穿镜头按实际坡长重新分配各段行走时间，转弯时刻可能略有变化。若高度变化较大，请检查画面边界。

| 镜头 | 调度说明 | `sequence.slope` |
| --- | --- | --- |
| 直行下坡 | 一名行人从右往左走下坡 3 米，坡度 12% | `{"grade":-0.12,"mode":"straight"}` |
| 翻过坡顶 | 一名行人先上坡再下坡，一共走过 6 米，坡度 20% | `{"grade":0.2,"mode":"crest"}` |
| [原路折返](../artifacts/v0.5/ramp/rev-000001/video/reference.mp4) | [上坡，转身后原路下坡](../examples/language/footing.intent.json) | `{"grade":0.18,"mode":"return"}` |
| [横穿后下坡](../artifacts/v0.5/traverse/rev-000001/video/reference.mp4) | [上坡，右转横穿坡面，再右转下坡](../examples/language/footing-turn.intent.json) | `{"grade":0.19,"mode":"return","across_m":1.4}` |

`across_m` 为人物相对自身朝向转 90° 后横穿的距离，右转为正，左转为负。`straight` 横穿后停下，`return` 再转一次同方向的直角，沿坡返回初始高度。坡面意图支持这两种直角路线和原路折返。其他走向可以用 [动画时间线](animation.zh-CN.md) 的 `walk`、`turn` 组合。

## 自定义坡面

在 `director.animation/0.2` 或 `director.animation/0.3` 顶层加入 `terrain`，使用 [翻坡示例](../examples/footing-hill.json) 或 [转弯示例](../examples/footing-turn.json) 查看完整输入。

```json
{
  "terrain": {
    "origin_xz": [0, 0],
    "direction_xz": [1, 0],
    "width_m": 4.4,
    "profile_m": [[-9, 0], [-3.8, 0], [-0.5, 0.66], [0.5, 0.66], [3.8, 0], [9, 0]]
  }
}
```

- `origin_xz` 是水平原点，默认 `[0,0]`。`direction_xz` 为坡长方向，默认 `[1,0]`，会归一化。`width_m` 是横向总宽。`profile_m` 的每对数字为沿坡长方向的水平距离和世界 Y 高度，单位均为米。需要 2–256 点，距离严格递增，分段坡度绝对值不超过 60%。可选 `markers_m` 控制地面刻度间隔，最小 0.05 米，全长最多 2048 个间隔。
- 人物初始 `feet` 和每段 `walk.to` 的 Y 值自动投到地面。人物中心距地形边界至少留出身高的 17%。超界返回 `OFF_TERRAIN`。匀速路程把每段实际坡长相加，起终点同高时仍会经过中间的坡顶。车辆依旧在水平面上行驶。
- 未设置地形时，保持原来的水平走位约定。脚底还会检查静态普通盒子的顶面，范围限定在脚点高度上下各 1.5% 身高以内，以适应地垫、门槛和斑马线。移动盒子、车辆和桌面不作为支撑面。设置了 `terrain` 时，以坡面为准。
- 当前地形沿宽度方向等高。未支持任意外部三角网格、自动跨台阶、跳跃或移动平台。复杂场地可先用分段坡面近似行走路径。

## 动作与逐帧数据

沿路程预先确定脚印。每侧落地时将承重点锁在世界坐标中，再按鞋底轮廓求坡面方向和高度。脚跟、脚掌和前掌会轮流承重。坡顶折线和地垫边缘用实际鞋底截面求支撑。共同调整骨盆后，按固定大腿和小腿长度解算双膝。转弯时视线先转，躯干跟随，双脚交替换重心。坡路使用前后约 0.46 秒的轨迹缓和伸膝与骨盆起伏，按时间直接求值，跳帧和倒序取样不依赖播放历史。

`poses.jsonl` 保存实际渲染关节，`trajectory.jsonl` 保留原走位控制、相机和时间轴。`walk_model` 为 `grounded-v2`。每行的 `actors[].sides[0]` 和 `[1]` 对应人物局部 −X 和 +X。`contact` 表示 `heel`、`sole`、`toe` 或 `air`。在同侧 `actors[].pose.feet[].ik` 可读到下列字段。

| 字段 | 含义 |
| --- | --- |
| `rotation_xyzw` | 相对人物的最终脚部旋转四元数，包含坡面倾角 |
| `normal` | 世界坐标中的支撑面单位法线，坡折处按鞋底跨度拟合 |
| `surface_m`、`anchor_m` | 地表支撑点与锁定点，单位米。摆动脚的锁定点为 `null` |
| `sole_point_m` | 鞋底相对踝关节的局部承重点。配合脚部旋转和人物朝向可重建世界位置 |
| `clearance_m`、`on_geometry` | 相对贴地姿态的向上净空，以及是否找到场景中的实际支撑面 |

`validate --all-frames --json` 的 `result.review.grounding` 和导出目录 `validation.json` 的 `grounding` 都按人物提供支撑帧数、双脚支撑帧数、连续锁定样本数、最大锁定漂移、支撑高度误差、脚跟与脚尖穿入量、腿部骨长误差。转动中的脚踝会移动，使用同一个鞋底承重点相对本次锁定首帧的位移来衡量漂移。


## V0.5 验收记录

2026-12-23 在 Apple Silicon、Metal、Rust 1.100.1 和 FFmpeg 9.0.2 上验证。[按名称去重的回归清单](../artifacts/v0.5/regression.json) 包含原有 108 项和新增 20 项，128 项通过，0 项失败。上一版交付包的 740 个归档文件保持一致。四个验收脚本和已有断言保持原样。V0.1 的六张 PNG 与归档逐字节相同。V0.5 归档的 24 段 H.264 视频共解码 4,560 帧，含各外观版本、旧版转身与对比片。

### 脚底是否踩实

[独立检查脚本](../scripts/verify-footing.py) 读取场景、关节和走位，按导出的脚部四元数、世界踝关节和人物朝向重建鞋底点，计算它相对地面的高度。支撑脚不变且鞋底承重点未转移时，跟踪锁定开始时选定的鞋底位置。脚尖蹬离时脚踝绕支撑点转动，允许脚踝前移。

[九条镜头](../artifacts/v0.5/footing-report.json) 共 1,584 帧，每帧至少有一只脚支撑，其中 300 帧双脚支撑。1,531 个连续锁定样本的最大漂移小于 0.001 mm，最大支撑点误差、脚跟与脚尖穿入量、腿段长度误差也都小于 0.001 mm。下表为独立脚本从导出数值计算的结果。引擎内部使用单精度，末位存在舍入差异。这些数字描述三维几何误差，画面还会受像素取整、遮挡和编码影响。未以外部视频生成模型的输出作评判。

| 样片 | 支撑帧 / 总帧 | 双支撑帧 | 最大锁定漂移（mm） |
| --- | ---: | ---: | ---: |
| [上坡、两次 90° 转弯、横坡和下坡](../artifacts/v0.5/turn/reference.mp4) | 240 / 240 | 38 | 0.000094 |
| [上坡、过顶、下坡](../artifacts/v0.5/hill/minimal/reference.mp4) | 192 / 192 | 30 | 0.000256 |
| [10 mm 垫面原地转身 180°](../artifacts/v0.5/pivot/reference.mp4) | 144 / 144 | 27 | 0.000111 |

同一垫面、机位和时间轴下，[上版](../artifacts/v0.5/previous/reference.mp4) 脚跟和脚尖最大穿入 10 mm，本版小于 0.001 mm。无刻度与有刻度的转弯样片共享逐字节相同的走位和关节文件。

[15 组坡度测试](../artifacts/v0.5/slope-tests.txt) 覆盖 12%、20%、35%、45%、60% 五种坡度和三条路线，共 2,880 帧。每帧检查双脚、腿长、支撑点和抬腿回收，24 帧/秒下相邻帧屈膝变化都小于 16°，骨盆相对人物根节点的单帧高度变化小于 24 mm。另有每秒 120 次的采样检查、左右转、连续两段直接转向、斜向坡折、改帧率及倒序取样。[网格测试](../crates/eirru-render/src/geometry/footing.rs) 使用四档实际鞋底三角形检查地垫边缘和坡折处的接触。

### 旧镜头的动作变化

对比相同机位和时长的完整镜头，每格从 V0.4.1 到 V0.5，数值为相邻帧的最大绝对变化。检查脚本会对这 12 个数逐一断言。四条镜头和垫面转身的 `scene.json`、`resolved.json`、`trajectory.jsonl` 均与对应旧版逐字节相同。

| 镜头 | 头顶竖直位移（mm） | 膝关节屈曲（°） | 上臂摆动（°） |
| --- | ---: | ---: | ---: |
| [环绕与转向](../artifacts/v0.5/orbit/reference.mp4) | 16.223 → 15.496 | 21.899 → 13.705 | 5.555 → 5.415 |
| [过街](../artifacts/v0.5/street/minimal/reference.mp4) | 20.751 → 19.487 | 17.095 → 14.066 | 5.704 → 5.555 |
| [侧拍](../artifacts/v0.5/profile/minimal/reference.mp4) | 14.815 → 13.634 | 12.967 → 12.714 | 5.062 → 4.943 |
| [穿门](../artifacts/v0.5/through/reference.mp4) | 5.957 → 5.787 | 9.638 → 9.535 | 2.392 → 2.328 |

### 复现

在项目根目录执行。独立检查脚本需要 Python 3.10 或以上，使用标准库读取归档数据，无需渲染或联网。

```sh
. ./scripts/env.sh
./scripts/accept.sh
./scripts/accept-animation.sh
./scripts/accept-language.sh
./scripts/accept-reference.sh
cargo test --locked --release -p eirru-core --test footing -- --nocapture
python3 scripts/verify-walk.py | cmp - artifacts/v0.4.1/walk-report.json
python3 scripts/verify-footing.py | cmp - artifacts/v0.5/footing-report.json
```

[静帧与工作区](../artifacts/v0.5/accept.txt) · [动画](../artifacts/v0.5/accept-animation.txt) · [中文搭景](../artifacts/v0.5/accept-language.txt) · [参考模式](../artifacts/v0.5/accept-reference.txt) · [浏览器支撑点、跳转与回放](../artifacts/v0.5/inspection-webkit.txt) · [目录预览](../artifacts/v0.5/viewer-checks.txt) · [转弯单文件](../artifacts/v0.5/footing-webkit.txt) · [翻坡单文件](../artifacts/v0.5/hill-webkit.txt)
