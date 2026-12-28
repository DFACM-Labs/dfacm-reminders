# Codex 进度

解压后运行 `Codex-Progress-x64.exe`。本包可以独立运行，无需安装 DFACM 待办、PR Reader、Python 或 GitHub CLI。保留同目录的 WebView2Loader.dll，主界面需要 Microsoft Edge WebView2 运行时。

默认只有本机 Codex 任务进度。查看任务状态、最新消息和详情；查看页面时每 10 秒更新。默认从 `%USERPROFILE%/.codex` 读取，也识别 `CODEX_HOME`。找不到受支持的本机记录时显示提示，不会创建 Codex 数据库。

「已回复」表示这一轮结束，实际任务是否完成仍以结果为准。续接或拆分分组通过磁贴中任务的右键菜单设置，仅影响本工具的展示。

本工具的设置、位置和续接关系保存在 `%LOCALAPPDATA%/CodexProgress/`，与 DFACM、PR Reader 独立；不会写入或上传 Codex 会话。

右上角「联动」可主动开启其他产品页面，初始全部关闭。登录自启动默认关闭，可在磁贴右键菜单开启。默认打开详细主窗口；加 `--widget` 可只打开磁贴。关闭主窗口保留磁贴，完全退出使用磁贴右键菜单。
