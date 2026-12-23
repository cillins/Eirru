# Eirru 更新记录

## [1.0.0](https://github.com/cillins/Eirru/releases/tag/v1.0.0) · 2026-12-24

Eirru 首个正式版。沿用 0.9.0 的建模、动画和渲染能力，新增可直接下载的发行包、校验文件和版本说明。

### 安装与交付

- Apple Silicon Mac 可直接使用 [Agent 便携包](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-agent-macos-arm64.zip) 或 [完整包](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-macos-arm64.zip)。两者均包含编译好的 CLI、Python 模块、建模 Skill、入门示例和 API 文档。完整包另含源码、全部示例、历史样片和验收脚本。
- [便携包校验文件](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-agent-macos-arm64.zip.sha256) 和 [完整包校验文件](https://github.com/cillins/Eirru/releases/download/v1.0.0/Eirru-1.0.0-macos-arm64.zip.sha256) 与对应的 ZIP 一起发布。包内的 `SHA256SUMS` 可逐项核对解压后的文件。
- 其他平台可下载 [1.0.0 源码](https://github.com/cillins/Eirru/archive/refs/tags/v1.0.0.zip) 构建。仓库首页的一句话指令指向本次发布说明。
- `eirru`、`director`、CLI 的 JSON 回执和初始化脚本统一报告 `1.0.0`。

### 从 0.9.0 升级

- 现有场景和剧本无需转换。布局、静帧和动画仍使用 `director.intent/0.3`、`director.scene/0.3` 和 `director.animation/0.3`，资产与剧本沿用 `eirru.asset/1` 和 `eirru.story/1`。
- 便携包在 `eirru-model/` 中运行 `python3 init.py`，完整包和源码在项目根目录运行 `python3 skills/init.py`。初始化会新建输出目录，保留已有试镜。
- 历史样片和验收记录保留生成时的版本号，便于复现。

## [0.9.0](https://github.com/cillins/Eirru/commit/c9ce5e40df1b64c9cfc83928477ba61c082d679e) · 2026-12-24

首次公开源码，包含以下能力。

- 用 Python 或 JSON 搭建场景，通过 CLI 校验机位、渲染静帧和导出动画。Agent 可读取仓库内的 Skill，也可调用本地 MCP。
- 用自然语言或结构化意图布局，局部修改场景，保留历史版本。
- 编排人物和相机运动，支持脚底逆运动学、转弯与坡面接地。默认导演白模使用球头和柱身，可切换六种外观。
- 生成视频参考片、配套提示词和离线审片页，支持程序化资产、剧本归档和多镜头重放。
