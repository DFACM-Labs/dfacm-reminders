# DFACM 待办 · Reminders

Windows 11 x64 桌面磁贴与主界面 · v0.8.1 · Rust / Win32 / WebView2

## 独立产品与可选联动

共享桌面组件生成三个独立程序，可分别安装，也可同时运行。

[下载 v0.8.1 独立桌面包](https://github.com/DFACM-Labs/dfacm-reminders/releases/tag/v0.8.1)。GitHub 工具现名 Patchlyra，升级沿用原数据和自启标识；历史 v0.8.0 保留 PR Reader 名称，见 [Patchlyra 说明](docs/products/Patchlyra.md)。

| 程序 | 默认内容 | 使用说明 |
| --- | --- | --- |
| DFACM-Reminders-x64.exe | 待办、赛事和 DFACM 同步 | [DFACM 待办](docs/products/DFACM.md) |
| Patchlyra-x64.exe | GitHub 协作、增量复审 | [Patchlyra](docs/products/Patchlyra.md) |
| Codex-Progress-x64.exe | 本机 Codex 任务进度 | [Codex 进度](docs/products/Codex-Progress.md) |

每个程序有独立的数据目录、进程身份和自启动设置。其他产品的页面初始隐藏，主界面右上角「联动」主动开启后才读取；关闭后停止后续读取并保留设置。DFACM 的旧清单、账号和启动项沿用原位置，原版固定展示的 GitHub/Codex 页面改为默认关闭。

`cargo build --locked --release --bins` 构建三个产品及旧 Reader 兼容入口，`cargo run --locked --release --example package` 写入各自的图标和版本资源。运行 `./scripts/package-desktop.ps1` 生成三个独立 ZIP；Patchlyra 引擎源码默认从相邻的 github-maintainer-agent 项目读取，也可通过 `-PatchlyraSource` 指定（兼容旧参数 `-PrReaderSource`）。打包只包含明确列出的公开程序文件，不含本机配置和账号数据。

![待办主界面，使用演示数据](docs/workspace.png)

## 第一次使用

解压后请把 `DFACM-Reminders-x64.exe` 和 `WebView2Loader.dll` 保存在同一目录。源码用户可按下方的[构建和验证](#构建和验证)生成这两个文件。主界面需要 Microsoft Edge WebView2 运行时。

**打开主界面**　单击待办磁贴标题旁的双箭头，或在磁贴任一页面右键选择“打开主界面”。重复启动程序会唤起同一个窗口。在快捷方式的目标后面加 ` --main` 可直接进入主界面。点击窗口右上角关闭按钮后，磁贴、账号同步和提醒仍会运行。要完全退出，请在磁贴右键菜单选择“退出 DFACM 待办”。

**桌面磁贴**　首次普通启动和登录自启只显示磁贴。按 **Win + D** 回到桌面即可查看。小号卡片默认在主屏右上角，普通应用可以盖住它。首次清单为空，截图使用隔离演示数据。

![小号待办及展开入口](docs/workspace-widget.png)

**开机自启动**　正式版首次运行会为当前用户开启登录自启动。右键卡片，取消勾选“开机自启动”即可关闭，之后手动运行会保留此选择。删除程序前，建议先关闭自启动。调试版和演示模式不会设置启动项。

## 主界面

- **我的待办**　按 Ctrl + N 新建，点击站内比赛待办的标题直接打开比赛，普通待办点击标题编辑；右侧编辑按钮可修改任何待办。点击左侧圆圈勾选或恢复。编辑框可选择本地日期、时间或快捷提醒，Enter 保存，Esc 取消。删除后可在清单底部撤销。主界面和磁贴共用一份清单。
- **月历与搜索**　点有圆点的日期查看那天的提醒，再点一次取消筛选。选中未来日期后新建待办会预填当天 09:00，可更改或选择“不提醒”。可按完成状态、是否有提醒及到期情况筛选，也能按提醒时间排序。Ctrl + F 搜索当前页。
- **赛事日历**　可按开赛或报名截止筛选，点击“加提醒”导入待办。右上角工作台和“官网日历”通过系统默认浏览器打开。
- **GitHub（可选联动）**　按要处理的事分组，显示建议操作、依据、下一步和检查情况。可搜索 PR 编号、切换同组 PR、设置单条的稍后提醒或处理标记。公开 PR 的 AI 提炼仍从磁贴右键菜单单独确认。
- **Codex（可选联动）**　查看本机任务、状态、活动时间和最新进度。在磁贴或主界面查看时每 10 秒刷新，两边都离开该页后停止。GitHub 和 Codex 的内容不随待办同步。
- **外观和同步**　点击导航栏的太阳或月亮选择浅色、深色或跟随系统，磁贴同步切换。账号绑定、导入本机清单与解绑沿用磁贴右键菜单。绑定后主界面清单底部可查看同步状态和立即同步。

[赛事日历](docs/workspace-calendar.png) · [GitHub 分组详情](docs/workspace-github.png) · [Codex 深色模式](docs/workspace-codex.png)

## 磁贴操作

GitHub 和 Codex 操作仅在主界面「联动」中启用对应模块后显示。

| 想做什么 | 在卡片上操作 |
| --- | --- |
| 新增待办 | 点左下角加号，输入内容，按 Enter 或点上箭头。Esc 取消 |
| 勾选或恢复 | 单击任务左侧圆圈。已完成项移到末尾，右上角显示未完成总数 |
| 打开比赛或编辑标题 | 单击站内比赛待办的文字直接打开对应比赛，已完成项也可打开；普通待办点击文字编辑 |
| 编辑、删除、设置提醒 | 右键任务行。编辑待办时点击别处会保存非空内容 |
| 撤销删除 | 右键选“撤销上次删除”。本次运行可恢复最近一次删除或清除的内容 |
| 查看长标题和完整时间 | 鼠标停在带提醒的任务、长标题或赛事上 |
| 调整外观 | 右键选择小号、大号、跟随系统、浅色、深色或实时毛玻璃 |
| 移动和翻看 | 拖动标题区域，靠近屏幕边缘会吸附。滚轮上下浏览。小号显示 3 条待办，大号 6 条 |
| 打开赛程 | 单击右下角“DFACM 赛事”。点赛事行即可加入待办，点左下角返回 |
| 跟进 GitHub PR | 点标题栏的 GitHub，点一行看详情，右键可标为已处理，左下角返回 |
| 查看 Codex 进度 | 点底部 Codex 或右键选择“Codex 任务进度（仅本机）”，滚轮翻看，悬停或单击会话查看详情 |
| 绑定账号 | 右键打开 DFACM 工作台，生成配对码后回到右键菜单选择“绑定 DFACM 账号” |
| 查看同步状态 | 右键查看 UID、电脑编号和同步状态，或选择“立即同步” |
| 退出 | 右键选择“退出 DFACM 待办” |

## GitHub 协作（可选联动，仅本机）

![带 GitHub 角标的磁贴首页示例](docs/github-home.png)

先在主界面「联动」中启用 GitHub，再点磁贴顶部的 **GitHub**，或者右键选“GitHub 协作（仅本机）”。角标统计仍需处理的任务组数。普通待办总数、Codex 进度和赛事入口保持独立。小号显示 2 行，大号显示 5 行，滚轮可翻看。

- **同类任务合并显示**。点进一组，用右上角的左右箭头或滚轮切换 PR。每条独立设置提醒和已处理标记。全部确认后该组才从角标消失。点“近期归档”可回看最近参与的 10 条已合并或已关闭的 PR。
- **本人确认** 提醒作者核对未勾选的个人复核声明。**等上游** 仅跟踪，不计入角标。即使同一 PR 的 CI 在等上游，作者仍能看到需要自己处理的事项。点“修复 #编号”打开上游提案，点“看检查”回到原 PR。
- **点一条 PR** 查看下一步。列表优先显示建议操作，大号详情补充依据、操作建议和检查结果。小号可悬停查看完整建议、原标题和意见摘录。右下角根据任务打开改动、检查或原讨论，右键可随时打开原 PR。
- **依赖更新** 会先核对目标分支。若 npm 清单和锁文件已删除且存在合并冲突，先判断是否还维护旧版。相同基准下确认包含关系的更新可合并显示，点“对照 #编号”查看另一条 PR。资料不全时仅提示人工核对，不会自动关闭或合并。
- **右键选“本机标为已处理”** 后，相同事件不再计数。新的评审要求会重新计入。
- **30 分钟后提醒** 只对待处理项生效。再次点击可取消。到期时 Windows 通知仅显示数量。标为已处理或刷新确认该事件已结束后，提醒取消。退出、断网期间未能核对的提醒在下次成功读取后检查。
- **刷新** 默认每 5 分钟一次，右键可暂停或恢复，也可手动刷新。快照超过 1 分钟时打开面板会尝试更新。刷新失败时首页显示感叹号，保留本次运行的上次快照。每类开放 PR 最多读取 30 条，超出时标注“部分”。评论和检查仅取有限条目，请以 GitHub 为准。

![分组查看需要本人确认的任务和上游进度](docs/github-groups.png)

![旧版依赖评审建议](docs/github-review.png)

**隐私与费用**　组件通过本机 GitHub CLI 读取当前 github.com 账号可见的 PR，可能包含私有仓库。切换账号并刷新成功后，旧账号的本机标记与提醒会清除。PR 正文和标题不会写入待办或上传 DFACM。`github-local.json` 与 `tasks.json` 同目录，只记录自动刷新偏好、账号和 PR 标识、事件指纹与提醒时间。

自动刷新不调用模型。组件会按需在内存中比对依赖文件和工作流，并对公开仓库的少量失败日志识别 Playwright 环境和 npm 锁文件问题。原始日志不写入本地记录。仍开放的公开 PR 可右键选“用 AI 提炼公开评审意见…”。逐次确认后将标题、部分已发布评论和评审、相关文件路径与失败检查名称发给本机配置的 Codex 服务，可能产生费用。提炼结果只在内存中显示。磁贴不会代你评论、审批或合并。

**安装组件**　需 Python 3.11 以上和已登录的 GitHub CLI，可选配 Codex CLI。若两个项目在相邻目录，先按下文构建磁贴，再从磁贴项目执行以下命令。安装到其他目录时把目标改为实际 EXE 所在目录。

~~~powershell
python ../github-maintainer-agent/scripts/build_reminders.py target/release
~~~

把生成的 `patchlyra.pyz`、`patchlyra.runtime.json` 与 EXE 放在一起，重启磁贴。运行配置使用本机工具的绝对路径，换电脑后请重新生成。未安装或读取失败时可检查 `gh auth status`。演示可单独运行 `target/release/DFACM-Reminders-x64.exe --preview --github`，示例数据不访问 GitHub。

## Codex 任务进度（可选联动，仅本机）

先在主界面「联动」中启用 Codex，再点击磁贴底部的 **Codex**，也可在程序未运行时用 --codex 参数启动。打开时每 10 秒刷新，可点右下角手动刷新，两个窗口都离开 Codex 页后停止轮询。小号显示 2 行，大号 5 行。下次正常启动仍显示待办。

每行对应一项任务，最多展示最近 24 项有未归档主会话的任务。显示会话名或请求摘要、最近一轮的状态、最新进度消息或答复摘要及会话活动时间。进行中排在前面。超过 15 分钟没有活动的进行中会话标为“久未更新”。“已回复”只表示这一轮结束，不能保证项目全部完成。面板不估算百分比。

**续接同一任务**　新会话以“继续”“接着上次”等开场时，磁贴会结合项目目录、候选数量和邻近归档时间判断。仅发截图的会话须有同目录且在开场前后 45 秒内唯一归档的候选。匹配后显示“续 · 原任务”，以最新未归档会话提供进度。右键较新的任务选“续接到已有任务”可以指定旧任务，选“拆为独立任务”可纠正误合并。这只改变磁贴分组，手动关联仅在 tasks.json 旁的 codex-links.json 保存会话编号。不会在 Codex 里新建、删除、归档或修改会话。

磁贴通过系统内置的 WinSQLite3 只读访问 CODEX_HOME（默认 %USERPROFILE%/.codex）中的 state_5.sqlite 和 thread_history_1.sqlite。依赖当前桌面版的本地数据结构，升级后如不兼容会提示重试。未安装 Codex 也能正常用待办。不会把会话写入待办、上传 DFACM 或操作 Codex。摘要可能包含私人信息，共享屏幕前请返回待办页。

## 账号同步

默认使用本机清单。账号功能依赖主站启用 [HydroOJ 待办插件](server/README.md)。如果工作台还没有“我的待办”，本机功能仍可正常使用。

1. 右键磁贴，选择“打开 DFACM 工作台…”。在浏览器登录自己的账号，找到“我的待办 → 绑定电脑与管理设备 → 生成配对码”。
2. 复制 24 位配对码，右键磁贴选择“绑定 DFACM 账号”，粘贴后按 Enter。配对码 5 分钟内有效，只能用一次。请勿分享或使用他人发来的配对码。桌面端不需要主站密码。
3. 绑定后磁贴切换到账号清单。**本机原有待办会单独保留，不会自动上传**。核对 UID 后，如需复制到该账号，右键选择“导入本机待办”并确认。导入包括已完成项，同一任务 ID 和同一赛事提醒会跳过。本机清单在绑定期间暂停提醒。
4. 在第二台电脑上用同一账号生成新的配对码。工作台可新增、勾选、改标题和提醒、删除待办。桌面端修改约 1 秒后尝试上传，空闲时每 30 分钟自动拉取一次。网页有刷新按钮。离线时可在桌面继续编辑，重新联网或下次启动后重试。
5. 右键“解除绑定”可恢复本机清单。云端内容保留，未上传的修改只在重新绑定同一 UID 后恢复。程序会尝试撤销设备授权。若当时离线或设备遗失，可在工作台按电脑编号撤销。设备下次联网校验时会退出该账号，不能远程擦除已下载数据。设备授权有效期为 90 天，每个账号最多 20 台电脑。

**站内比赛报名**　在比赛页报名成功，工作台会自动添加一条「参加比赛：比赛名称」，无需另点日历星标。同一场只添加一次。已绑定同一账号的电脑每 30 分钟自动拉取，也可右键磁贴选择「立即同步」。将鼠标停在待办上可查看开赛时间。

默认在开赛前 15 分钟提醒。报名时距开赛不足 15 分钟，会在桌面收到待办后尽快提醒。若临近开赛，建议报名后立即同步，以免错过提醒。报名时已开赛则只添加待办。功能启用前的报名记录不会自动补录。

同步内容包括标题、完成状态、UTC 提醒时间、赛事标识和时间。每台电脑分别记录通知是否已发出，窗口位置、主题和自启动偏好仅保存在本机。工作台只管理时间，通知由运行中的桌面端发出。账号清单上限为 1000 项，序列化后最多 768 KiB。

两台设备同时修改时，桌面端按任务 ID 对比上次成功同步的版本，合并不同字段。同一标题改成两种内容时保留两条。双方修改同一提醒时间时采用正在合并的桌面端时间。删除与编辑冲突时保留编辑，未修改的已删除项会消失。网页遇到旧版本时先刷新列表并提示核对重试。

## 定时提醒

右键一项未完成的任务，选择“10 分钟后提醒”或“设置提醒时间…”。时间使用电脑的本地时区，24 小时制。

- 输入 `9:08` 或 `18:30`，程序采用下一次到达这个时间的时刻。中文全角冒号也能用。
- 输入 `2027-01-05 09:30` 这样的未来日期和时间可以指定某一天。按 Enter 确认，按 Esc 取消。无效时间按 Enter 时会得到提示。
- 右侧时钟显示提醒时间。到点变红，已完成项不发送通知。右键可以取消提醒，或重新设置时间。
- 需保持程序运行。退出期间错过的提醒会在下次启动时补发，睡眠期间错过的提醒在唤醒后检查。同一轮到期的任务合并通知。Windows 的勿扰模式、系统通知设置可能隐藏横幅。程序以系统接受请求为准记录已发送状态，不判断用户是否阅读。

![大号深色实机效果](docs/imported.png)

## DFACM 赛事日历

![桌面赛事实机效果](docs/calendar.png)

仅在打开日历或手动刷新时，通过 HTTPS 读取 [DFACM 公开日历](https://dfacm.xyz/calendar/data)。日历请求不附带待办和设备授权。最近成功读取的赛程保存在进程内，5 分钟内再次打开可复用，退出后清除。网络失败时可点“重试”或返回本地清单。小号显示 2 行赛事，大号显示 5 行，可滚动。

| 日历内容 | 添加时的默认提醒 |
| --- | --- |
| 开赛时间确定的未来赛事，排除日期未知、全天和估算开赛时间 | 开赛前 15 分钟 |
| 公开日历标为开放报名且明确给出未来截止时间 | 报名截止前 1 小时 |

已进入提前提醒时间段的赛事会在事件发生时提醒。报名截止与开赛可分别加入。同一赛事的同一种提醒只会加入一次，已完成的任务也参与去重。右键可查看原始事件时间并单独更改提醒。已导入的任务按添加时的赛程保存，后续日历更新不会自动改动。重要赛程请以主办方公告为准。

## 本机数据与升级

数据文件在 `%LOCALAPPDATA%\DFACM\Reminders\tasks.json`，包含任务、UTC 时间戳、是否已发送提醒、已导入赛事的标识和时间、位置及外观设置。v0.1.0 的普通任务可直接读取。升级时先退出旧版，建议复制 JSON 留作备份，再双击新版。旧版保存时可能丢弃新增字段。输入框最多 120 个 UTF-16 代码单元。

每次修改先写入同目录临时文件并刷盘，再用 `MoveFileExW` 替换旧文件。读取失败会保留原件并提示，保存失败时卡片会显示警告。删除程序会保留数据。此版本未签名。演示模式 `--demo` 只在内存中使用样例任务。

首次绑定后文件格式升级到 v2，旧版无法直接打开。请保留升级前备份。任务正文和同步快照以明文保存在本机，账号内容通过 HTTPS 传输并存储在主站数据库，设备令牌由 Windows DPAPI 保护。请勿分享数据文件。换电脑请使用新的配对码。

## 实现

- `src/workspace.rs` 处理主界面操作和当前页数据，`src/workspace/host.rs` 管理独立的 Win32 窗口及 WebView2 隐私会话。`src/workspace/` 内的页面、样式、脚本和 d&f 算法网校园主题插画随程序内嵌。主界面不加载外部网页。

- `src/lib.rs` 处理鼠标、窗口顺序、焦点、原生 EDIT 输入控件和缩放。`src/main.rs` 和 `src/bin/` 提供三个入口，`src/product.rs` 定义各自的身份和默认功能。无框分层工具窗口位于桌面图标之上，定时检查 Explorer 桌面层级。
- `src/glass.rs` 在单个窗口里用 Windows.UI.Composition 的 HostBackdropBrush 和圆角剪裁实时模糊背景。D3D11 把预乘透明位图传给独立前景，文字和图标保持清晰。这是 Windows 实时背景模糊，没有实现光学折射。
- `src/draw.rs` 用 GDI+ 绘制卡片、阴影、文字和勾选动画，尊重系统动画偏好。关闭玻璃效果、系统禁用透明或图形接口不可用时，回退到静态壁纸采样和半透明叠色。
- `src/model.rs` 管理任务和本地文件，`src/clock.rs` 负责时间转换，`src/notify.rs` 发送 Windows 通知，`src/tips.rs` 显示原生悬停提示。
- `src/calendar.rs` 在独立线程用 WinHTTP 请求公开赛事，禁用 Cookie、自动身份验证和重定向，限制响应大小。网络请求不阻塞本地编辑。
- `src/github.rs` 管理 PR、处理标记与本地提醒。`src/github/bridge.rs` 在后台调用 Patchlyra 并校验返回结果。
- `src/account.rs` 管理本机和账号清单、离线合并和后台同步。`src/device.rs` 管理设备授权保护。`src/http.rs` 只连接主站 HTTPS，账号请求和公开日历请求分别构造。
- `examples/package.rs` 用 Windows 资源 API 嵌入三个产品各自的图标、名称、版本和清单。第三方依赖许可见 [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt)。

桌面交互思路参考 [DeskWidgets](https://github.com/VaticUI/DeskWidgets) 和 [MacOS Widgets](https://windhawk.net/mods/macos-widgets)。本项目用 Rust 独立实现，基本待办功能无需 Windhawk、Python 或浏览器。

## 构建和验证

从源码目录在 Windows x64 PowerShell 执行，首轮需要下载锁定的依赖。实测工具链为 Rust 1.100.1，x86_64-pc-windows-gnu。

~~~powershell
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release --bins
cargo run --locked --release --example package
~~~

最后一条读取三个编译入口并输出 `target/release/DFACM-Reminders-x64.exe`、`Patchlyra-x64.exe` 和 `Codex-Progress-x64.exe`。GNU 构建还会将配套的 `WebView2Loader.dll` 复制到同一目录。请确保 MinGW-w64 的 `as.exe` 和 `dlltool.exe` 在 PATH 中。若已设置 `CARGO_TARGET_DIR`，请在最后两条命令都加 `--target-dir target`。

独立产品与分发包的验证分别运行 `python tests/product_preview.py` 和 `python tests/distribution_smoke.py`。本次拆分的产物、验证范围和使用前提见 [独立桌面产品验收记录](docs/product-split.md)。

主界面演示可运行 `target/release/DFACM-Reminders-x64.exe --preview --main`，使用内存清单、模拟赛程、PR 和 Codex 示例。集成测试执行 `python tests/workspace_preview.py`，需要 Python、Pillow、Cargo 和可用的 Windows 桌面。测试专用脚本仅编入 Rust 测试程序，自动检查编辑、筛选、切换分组、缩放和重开，截图在 `target/workspace-preview/`。

以下 GitHub 测试分别验证原生绘制、独立演示窗口的点击与返回、当前账号的只读数据。窗口测试需要 Python 和 Pillow，最后一项需要上方的本机组件，只打印数量。

~~~powershell
cargo test --locked codex_cards -- --ignored
python tests/github_preview.py
$env:DFACM_TEST_BRIDGE = (Resolve-Path -LiteralPath 'target/release').Path
cargo test --locked live_bridge -- --ignored --nocapture
~~~

账号集成测试需要 Node.js 22。浏览器测试还需 Python、Playwright 和 Chrome。联调在内存中模拟 MongoDB，使用独立测试账号，不会访问线上账号。

~~~powershell
Push-Location server
npm ci
npm test
Pop-Location
cargo test --locked desktop_server_round_trip -- --ignored
python tests/workbench_smoke.py
python tests/codex_fixture.py
~~~

以下为可选复测。桌面脚本需 Python 3 和 Pillow。退出已有卡片，在空闲的交互式桌面执行，它会临时显示桌面、移动鼠标、点击测试窗口并只截取卡片区域。测试使用独立临时 JSON。`--live` 会访问公开日历，`--notify` 会请求一条本地测试通知。可省略这两个参数做基础离线回归。实测实时毛玻璃需在 Windows 中启用透明效果。

~~~powershell
cargo test --locked live_calendar -- --ignored --nocapture
python tests/desktop_smoke.py target/release/DFACM-Reminders-x64.exe target/smoke --live --notify
~~~
