# Eirru

所有初始化请求统一遵循 [Agent 初始化指南](docs/init.md)，包括版本选择、校验和成功回复。用户同时要求建模或查看示例时，初始化完成后继续该任务。

建模任务先读[建模说明](skills/SKILL.md)，按用户想看清的内容选择白模精度。只有不同选择会影响搭景且用户尚未说明时，才结合场景问一次。已有可用的 CLI 时无需重新初始化。查 `eirru --json capabilities`，支持原生建模时优先用 `model` 单步试形、`model batch` 生成整场。按需查[CLI 用法与局部修改](docs/cli-modeling.zh-CN.md)、[建模 API](docs/agent-api.zh-CN.md) 和[示例](examples/agent/)。

需要多场景成片、重排源镜头或转场时查 `result.composition.native`，支持时按[编排指南](docs/compose.zh-CN.md)用 `compose --dry-run` 确认切点。视频生成参考默认硬切，省略 `transition`，只有用户明确要求才逐镜开启叠化或淡黑。已有特效的编排需要硬切版时，加 `--cuts-only`。预览单帧用 `compose PLAN --frame N --out IMAGE.png`，N 为从 0 开始的成片帧号。
