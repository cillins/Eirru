# 参与 Eirru 开发

欢迎提交文档修正、可复现的场景、问题报告和代码改动。只想用 Eirru 建模时，从 [README 的一句话初始化](README.md#复制一句话给你的-agent)开始。要修改引擎或运行验收，请使用源码仓库。

## 报告问题

在 [Issues](https://github.com/cillins/Eirru/issues) 中说明想得到的结果、实际结果和最短复现步骤。以下信息有助于定位问题。

- **环境**　操作系统、CPU 架构、`eirru --version` 的输出或源码提交号。渲染问题可附 `eirru --json doctor` 的结果。
- **输入**　实际执行的命令、最小 JSON 或 Python 示例，以及 `--json` 回执中的错误码和字段路径。使用多个场景时，附上编排引用的输入文件。
- **画面**　注明外观档位、镜头和帧号。镜号从 1 开始，帧号从 0 开始。切镜问题通常只需切点前后两帧，见[单帧预览](docs/compose.zh-CN.md#单帧预览转场)。

公开日志和示例前，请去掉本机用户路径、凭据和未获授权的素材。

## 在本地验证

从 `main` 创建工作分支，在仓库根目录执行命令。只改文档时，检查链接、锚点和改过的示例即可。修改 Rust 代码时，准备 Rust stable、Cargo、rustfmt、Clippy 和平台链接器。下面的检查无需图形设备。

```sh
. ./scripts/env.sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

要验证本地 CLI，可[从源码构建](README.md#从源码构建)，先初始化，再用车站示例检查切点和主体出画。以下命令不需要 Python、图形设备或视频编码器。

```sh
. ./scripts/env.sh
cargo build --release --locked --bins
BIN="${CARGO_TARGET_DIR:-target}/release/eirru"
"$BIN" --json capabilities
"$BIN" --json init --root "$PWD"
"$BIN" --json compose examples/agent/arrival.compose.json --dry-run
```

初始化应返回 `result.frames=96`、`result.preview=null`，`warnings` 和 `framing_warnings` 均为空数组。`cargo test --locked -p eirru-cli --test init` 会在无法找到外部程序和图形设备的环境中验证源码与发布包布局、重复初始化和失败处理。

车站示例默认硬切，预期 `result.scene_count=3`、`result.shot_count=6`、`result.frame_count=312`。第一个切点的建议预览帧是 71 和 72。列车横穿候车厅窗外时会有出画提醒，是否调整机位取决于镜头意图。

### 按改动选择检查

| 改动范围 | 建议运行 |
| --- | --- |
| 建模函数、Python SDK、CLI 批处理 | `python3 scripts/verify-modeling.py` 和 `python3 scripts/verify-model-cli.py` |
| 静帧渲染、遮挡、图形设备 | `./scripts/accept.sh` |
| JSON 布局、局部修改、项目版本 | `./scripts/accept-language.sh` |
| 动画、自动骨骼、镜头编排、转场 | `./scripts/accept-animation.sh` |
| 外观档位、提示词、离线审片 | `./scripts/accept-reference.sh` 和 `python3 scripts/verify-prompts.py` |
| 组合资产、剧本归档和重放 | `python3 scripts/verify-library.py` |

表中的 Python 验收脚本使用 Python 3.10+。Agent 初始化和 CLI 建模不依赖这些脚本。建模与剧本脚本默认读取 `target/release/eirru`，先完成上面的构建。渲染需要图形设备，视频验收还需要支持 libx264 的 FFmpeg 和 ffprobe。完整清单见 [README 的测试与开发](README.md#测试与开发)。

## 提交改动

- 修复问题时，尽量附上能复现问题的测试或精简场景。修改命令或数据格式时，同步相关的 [API 文档](docs/agent-api.zh-CN.md)、[Agent 建模说明](skills/SKILL.md)和[示例](examples/agent/)。面向用户的变化可记入 [CHANGELOG 的未发布部分](CHANGELOG.md#未发布)。
- 保留 `artifacts/` 中的历史样片和回归基准。新生成的预览、视频和审片页放在 `out/` 下。提交前用 `git diff --cached --check` 检查暂存内容，`python3 scripts/check-release.py` 可扫描仓库中的本机路径。检查压缩的 Blender 工程需要 Python 的 `compression.zstd` 模块或 `zstd` 命令。
- 向 `main` 提交 [Pull Request](https://github.com/cillins/Eirru/pulls)，说明改动原因、复现方式、已运行的检查和未验证的范围。涉及画面变化时，尽量用同一机位、同一帧的前后对比说明效果。
