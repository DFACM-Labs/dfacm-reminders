# Patchlyra 桌面版

Patchlyra 原名 PR Reader。[下载 v0.8.1](https://github.com/DFACM-Labs/dfacm-reminders/releases/download/v0.8.1/Patchlyra-v0.8.1-win-x64.zip)，引擎源码见 [11suixing11/patchlyra](https://github.com/11suixing11/patchlyra)。解压后运行 `Patchlyra-x64.exe`。本包可以独立运行，无需安装 DFACM 待办。保留同目录的 WebView2Loader.dll 与 patchlyra.pyz，主界面需要 Microsoft Edge WebView2 运行时。

首次连接需要 Python 3.11+ 和 GitHub CLI。先在终端运行 `gh auth login`；程序会从 PATH 查找 python.exe、gh.exe。如果程序提示找不到工具，可在本目录打开 PowerShell，运行 `./连接本机.ps1` 保存本机工具路径，然后重启。

默认只有 GitHub 协作清单。点击 PR 查看建议操作、依据、检查、同组 PR 和原链接；「增量复审」对照上次阅读或 GitHub 评审以来的代码与讨论。完整看过后点击「已读到这个提交」，会在核对当前提交后保存本机阅读位置，不向 GitHub 提交评审。没有起点时先展示现有讨论与检查。

普通刷新和增量复审不调用模型。公开 PR 的可选 AI 提炼仍在磁贴详情的右键菜单，逐次确认后使用本机配置的 Codex CLI，可能产生费用；读取 GitHub 和增量复审不需要 Codex。

配置、处理标记和阅读位置继续位于 `%LOCALAPPDATA%/PRReader/Desktop/`。原注册表、自启项与单实例标识保持兼容，与 DFACM 待办、Codex 进度独立。换电脑后重新登录 gh、重新连接本机工具；不要分发 patchlyra.runtime.json、pr-reader.runtime.json 或个人数据目录。

新壳优先读取 patchlyra.pyz 和 patchlyra.runtime.json，也接受旧名组件与配置；包内 pr-reader.pyz 用于兼容已有的桌面壳。公开旧版 v0.8.0 仍叫 PR Reader。升级时先在磁贴右键菜单完全退出旧程序，再启动新 EXE；两者共用单实例标识。更换 EXE 路径后，请在新程序中重新开启一次自启，使已有自启项指向新路径；确认成功后再删除旧 EXE。

右上角「联动」可主动开启 DFACM 或 Codex 页面；未启用时不显示、不读取。登录自启动默认关闭，可在磁贴右键菜单开启。默认打开详细主窗口；加 `--widget` 可只打开磁贴。关闭主窗口保留磁贴，完全退出使用磁贴右键菜单。
