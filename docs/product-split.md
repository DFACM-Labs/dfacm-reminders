# 独立桌面产品验收记录

> 后续更名：0.8.1 起 PR Reader 使用 Patchlyra 品牌；原数据、配置和单实例标识兼容。下文的 v0.8.0 发行与验收保留当时的名称和结果。新入口见 [Patchlyra 桌面版](products/Patchlyra.md)。

2026-12-29，桌面版本 0.8.0。三个程序均可单独分发和使用，也可同时运行。下载见 [v0.8.0 Release](https://github.com/DFACM-Labs/dfacm-reminders/releases/tag/v0.8.0)。

## 产品边界

| 产品 | 默认功能 | 本机数据目录 | 登录自启动 |
| --- | --- | --- | --- |
| DFACM 待办 | 待办、赛事、账号同步 | `%LOCALAPPDATA%/DFACM/Reminders/`，沿用旧清单和绑定 | 沿用原选择，新用户默认开启 |
| PR Reader | GitHub 协作、PR 详情、增量复审 | `%LOCALAPPDATA%/PRReader/Desktop/` | 默认关闭 |
| Codex 进度 | 本机任务状态、进度与续接分组 | `%LOCALAPPDATA%/CodexProgress/` | 默认关闭 |

三个入口共享 `desktop_core` 的磁贴、通知和主题实现，各有名称、图标、窗口类、进程锁及启动项。Reader、Codex 默认显示详细主窗口；DFACM 默认显示桌面磁贴。

其他模块初始关闭，在「联动」中开启后才显示和读取。后端也校验模块权限，拒绝未启用模块的导航和写操作。关闭联动会返回本产品默认页面，停止后续读取，并保留本机设置；已有读取或同步尚未结束时，界面会提示稍后关闭。

## 产物

在项目根目录运行 `./scripts/package-desktop.ps1`。本次输出位于 `target/desktop-distributions/v0.8.0/`：

- `DFACM-Reminders-v0.8.0-win-x64.zip`
- `PR-Reader-v0.8.0-win-x64.zip`
- `Codex-Progress-v0.8.0-win-x64.zip`
- `SHA256SUMS.txt`

ZIP 使用明确文件白名单，不携带账号、数据库或构建机 runtime.json。只有 Reader 包含 `pr-reader.pyz`、连接本机脚本及引擎许可证。源码构建需配合 [PR Reader 引擎](https://github.com/11suixing11/github-maintainer-agent)，其 CLI 版本为 0.5.0。

## 使用前提

- Windows x64；主界面需要 Microsoft Edge WebView2 运行时，保留包内 `WebView2Loader.dll`。
- DFACM 本机待办不需要 Python、GitHub CLI 或 Codex。同步须由本人配对账号。
- PR Reader 读取 GitHub 需要 Python 3.11+ 和已登录的 GitHub CLI。优先从目标电脑 PATH 查找，或运行包内 `连接本机.ps1` 生成仅供本机使用的路径配置。普通刷新及增量复审不调用模型。
- Codex 进度读取本机 Codex 记录，不依赖 Python 或 GitHub CLI。它只保存本工具的设置与分组关系，不改写 Codex 会话。
- 升级已有 DFACM 时先从旧磁贴右键退出，再运行新版，继续沿用原数据。关闭主窗口会保留磁贴运行；完全退出请使用磁贴右键菜单。

## 已通过的验证

| 验证 | 结果与范围 |
| --- | --- |
| PR Reader Python 测试 | `python -m pytest -q`：251 passed，含两项可移植组件打包测试 |
| Rust 单元测试 | `cargo test --locked --offline`：55 passed、8 ignored；需要桌面或外部环境的项目另行执行 |
| Rust 静态检查 | `cargo clippy --locked --offline --all-targets -- -D warnings` 通过 |
| 正式构建及打包 | release 三入口构建、资源写入与三个 ZIP 打包通过；PE 显示各自产品名和 0.8.0 版本 |
| 三产品界面 | `python tests/product_preview.py`：DFACM、Reader、Codex 全通过；含默认隔离、后端权限、启用和撤销联动、510 窄窗、增量复审及本机阅读位置 |
| ZIP 真实启动 | `python tests/distribution_smoke.py`：三个 ZIP 单独解压启动、共存、单实例唤起和磁贴重开主界面通过 |
| 既有待办回归 | `python tests/workspace_preview.py`：增删改、日历、GitHub、Codex、多档宽度、磁贴共享数据及关闭重开通过 |
| 真实公开复审 | `review::tests::public_bridge_replay` 通过 Rust→zipapp→gh 只读核对 Drawnix #449，未写阅读位置、未调用模型 |
| 修改检查 | 两仓库 `git diff --check` 通过 |

界面证据在 `target/product-preview/`；真实发行程序截图及 ZIP 校验信息在 `target/distribution-smoke/`；既有主界面回归证据在 `target/workspace-preview/`。联动及增量复审对话框的最后一轮主题修正后，已重新构建、打包并通过两套产品与分发测试。

界面及 ZIP 默认启动测试使用 `--preview --main`、演示数据和隔离的 LOCALAPPDATA；ZIP 测试从 PATH 移除了 Python/gh，验证独立程序启动。真实 Reader 功能仍需上述本机工具。未据此宣称已验证用户真实账号同步、真实 AI 调用或没有 Python/gh 时读取 GitHub。
