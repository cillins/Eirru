# Eirru

初始化只使用原生 CLI，不检查、下载或安装 Python，不运行旧版初始化脚本。用户要求最新正式版时，按 [README 的初始化指南](README.md#agent-初始化指南)选择并校验对应版本。先查 `eirru --json capabilities`。仅当 `result.initialization.native=true` 时调用 `eirru --json init --root "$ROOT"`。已发布的 v2.0.0 按指南用 `model batch` 和 `validate --all-frames` 校验移门示例。

初始化当前源码仓库时，在根目录执行 `. ./scripts/env.sh` 和 `cargo build --release --locked --bin eirru`，再运行 `"${CARGO_TARGET_DIR:-target}/release/eirru" --json init --root "$PWD"`。默认仅用 CPU，只有明确要求预览才加 `--preview`。

仅请求初始化时，跳过建模提问。在本地确认退出码为 0、回执 `ok` 为 `true`、版本符合要求且 96 帧均无告警后，只回复「Eirru 初始化成功」。场景、路径和回执留在本地。失败时简述原因。若用户同时要求建模或查看示例，继续完成指定任务。

建模任务先读[建模说明](skills/SKILL.md)，按用户想看清的内容选择白模精度。只有不同选择会影响搭景且用户尚未说明时，才结合场景问一次。已有可用的 CLI 时无需重新初始化。查 `eirru --json capabilities`，支持原生建模时优先用 `model` 单步试形、`model batch` 生成整场。按需查[CLI 用法与局部修改](docs/cli-modeling.zh-CN.md)、[建模 API](docs/agent-api.zh-CN.md) 和[示例](examples/agent/)。

需要多场景成片、重排源镜头或转场时查 `result.composition.native`，支持时按[编排指南](docs/compose.zh-CN.md)用 `compose --dry-run` 确认切点。视频生成参考默认硬切，省略 `transition`，只有用户明确要求才逐镜开启叠化或淡黑。已有特效的编排需要硬切版时，加 `--cuts-only`。预览单帧用 `compose PLAN --frame N --out IMAGE.png`，N 为从 0 开始的成片帧号。
