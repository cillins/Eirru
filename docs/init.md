# Eirru 初始化指南

这是 Agent 初始化 Eirru 的统一入口。默认获取最新正式版。用户指定本地目录或当前源码时，使用指定版本，跳过下载。用户明确指定 1.x 时，先看[指定历史版本](#指定历史版本)。

只用原生 CLI 完成校验。**不要为初始化检查、下载或安装 Python，不运行旧包中的初始化脚本。** 无需安装技能、修改全局配置或安装 JSON 解析器。默认仅用 CPU，无需图形设备、FFmpeg 或 ffprobe。

仅请求初始化时，跳过建模提问，场景、路径和回执保留在本地。任一步失败都应停止并简述原因，不得把旧回执当成本次结果。

## 1. 选择版本并校验下载

1. 记录用户项目目录。确认操作系统和 CPU 架构。需要最新版时，读取 [GitHub 最新正式版清单](https://api.github.com/repos/cillins/Eirru/releases/latest)的 `tag_name` 和 `assets`，也可通过[最新发布页](https://github.com/cillins/Eirru/releases/latest)确认。下载时保留完整标签，仅比较版本号时去掉前导 `v`。已有经校验的同版完整目录可直接复用。
2. 在同一次发布中选择匹配平台的 ZIP 和对应的 `.zip.sha256`，同平台优先选文件名含 `-agent-` 的 ZIP。使用附件的 `browser_download_url` 下载两份文件。用系统工具计算 ZIP 的 SHA-256，与校验文件中该文件名对应的摘要比对。缺失或不一致时停止，不解压、不执行。
3. 校验通过后解压到新目录，保留已有工程。Mac 预编译程序使用临时签名，未经 Apple 公证。没有适配本机的构建时，取该发布标签对应的源码，按下方的源码步骤构建。不要用开发分支代替正式版。

## 2. 定位程序并确认能力

`ROOT` 是包含 `examples/agent/` 的 Eirru 根目录绝对路径。预编译包通常解压到 `eirru-model/` 或 `Eirru/`，将 `BIN` 设为 `$ROOT/bin/eirru`。Windows 使用 `eirru.exe`。以下为 POSIX Shell 示例，其他环境使用等价的路径和命令。

**仅在从源码构建时**，在所选源码根目录使用 Rust stable、Cargo 和平台链接器。首次构建需下载锁定的依赖。已有发布包时跳过此代码块。

```sh
set -e
. ./scripts/env.sh
cargo build --release --locked --bin eirru
ROOT=$(pwd -P)
BIN=$(cd "${CARGO_TARGET_DIR:-target}/release" && pwd -P)/eirru
```

自定义构建目录或交叉编译时，使用实际产物的绝对路径。回到**用户项目目录**，保留 `ROOT`、`BIN`，执行以下命令。

```sh
"$BIN" --json capabilities
```

每次 CLI 调用都须确认退出码为 0、`ok=true` 且 `version` 与所选版本一致。指定的 1.x 版本按[历史版本说明](#指定历史版本)选择检查方式。

对于 2.0.0 及以上版本和当前源码，确认 `result.modeling.cli.native=true`，根据 `result.initialization.native` 只执行下方一条路径。同一版本号的程序可能支持不同命令，不要只按版本号判断。

## 3. 在用户项目中校验 96 帧

### 支持原生初始化

仅当 `result.initialization.native=true` 时执行。命令失败时不要切换到兼容流程。

```sh
"$BIN" --json init --root "$ROOT"
```

确认 `result.frames=96`，`result.warnings` 和 `result.framing_warnings` 均为空数组。`result.receipt` 指向本次回执。保留 `result.root`、`result.bin`、`result.guide` 和 `result.scene`。只有明确要求预览时才加 `--preview`。

### 缺少原生初始化能力

已发布的 v2.0.0 和明确指定的 v1.3.0 走这条路径。使用同一版本随附的移门 JSON，忽略包内文档中的旧初始化步骤。

```sh
set -e
mkdir -p out
RUN=$(mktemp -d "$PWD/out/init.XXXXXX")
GUIDE="$ROOT/SKILL.md"
if [ ! -f "$GUIDE" ]; then GUIDE="$ROOT/skills/SKILL.md"; fi
test -f "$GUIDE"
"$BIN" --json model batch "$ROOT/examples/agent/sliding-doors.model.json" --out "$RUN/shot.json"
"$BIN" --json validate "$RUN/shot.json" --all-frames > "$RUN/validation.json"
printf 'root=%s\nbin=%s\nguide=%s\n' "$ROOT" "$BIN" "$GUIDE" > "$RUN/paths.txt"
```

读取 `validation.json`，确认 `ok=true`、版本匹配、`result.scene_id=sliding-doors`、`result.review.frame_count=96`，且 `result.review.warnings` 为空数组。v2.0.0 及以上版本还须确认 `result.review.framing_warnings` 为空数组。保留 `paths.txt` 和 `shot.json`。只有明确要求预览时才执行 `"$BIN" --json render "$RUN/shot.json" --frame 48 --out "$RUN/preview.png"`。

## 4. 完成

两条动画校验路径都在用户项目下新建 `out/init.*/`。仅请求初始化时，成功后只回复「Eirru 初始化成功」。用户还要求建模或查看示例时，继续完成相应任务。后续直接复用 `bin`，按需读取 `guide` 的建模部分，无需重复初始化。

## 指定历史版本

仅当用户要求复核某个 1.x 版本时使用。下载时在[发布列表](https://github.com/cillins/Eirru/releases)中选择指定标签，按第 1 节核对同一版本的 ZIP 和 SHA-256。已解压的官方包还可在其根目录运行 `shasum -a 256 -c SHA256SUMS` 复核包内清单。按第 2 节设置程序路径并检查版本，不运行包内的旧脚本。

- **v1.3.0** 支持原生建模。确认 `result.modeling.cli.native=true` 后，按[兼容流程](#缺少原生初始化能力)校验移门动画。本版尚无 `framing_warnings` 字段。
- **v1.0.0、v1.1.0、v1.2.0** 尚无原生 `model` 命令。跳过第 3 节，在用户项目目录使用随包庭院静帧复核 CLI。

```sh
"$BIN" --json validate "$ROOT/examples/agent/scene.json"
```

静帧回执应为 `ok=true`、版本匹配、`result.scene_id=courtyard`、`result.object_count=5`。这项检查不产生动画或预览。保留 `ROOT` 和 `BIN` 供后续使用。
