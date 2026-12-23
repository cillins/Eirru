# Eirru

用户要求初始化 Eirru 时，读取 [建模 Skill](skills/SKILL.md)，从仓库根目录运行 `python3 skills/init.py`。根据 JSON 回执确认 `ok`，查看并交付 `preview` 指向的图片。无图形设备时用 `--no-preview` 校验，并说明未渲染。

建模任务从 [建模 API](docs/agent-api.zh-CN.md) 和 [示例](examples/agent/) 开始。已有可用的 CLI 时可直接搭景，无需每次初始化。
