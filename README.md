# DFACM 待办 · Reminders

Windows 11 x64 桌面小组件 · v0.2.1 · Rust / Win32

![小号待办实机效果](docs/scheduled.png)

## 第一次使用

请先按下方的[构建和验证](#构建和验证)步骤生成程序。将 `DFACM-Reminders-x64.exe` 放在固定目录，双击运行，按 **Win + D** 回到桌面。小号卡片默认出现在主屏右上角，跟随系统深浅色。首次清单为空，截图里的任务只用于演示。程序没有标题栏和任务栏按钮，重复启动不会多开。普通应用可以盖住卡片。

**开机自启动**　正式版首次运行会为当前用户开启登录自启动。右键卡片，取消勾选“开机自启动”即可关闭，之后手动运行会保留此选择。删除程序前，建议先关闭自启动。调试版和演示模式不会设置启动项。

| 想做什么 | 在卡片上操作 |
| --- | --- |
| 新增待办 | 点左下角加号，输入内容，按 Enter 或点上箭头。Esc 取消 |
| 勾选或恢复 | 单击任务行。已完成项移到末尾，右上角显示未完成总数 |
| 编辑、删除、设置提醒 | 右键任务行。编辑待办时点击别处会保存非空内容 |
| 撤销删除 | 右键选“撤销上次删除”。本次运行可恢复最近一次删除或清除的内容 |
| 查看长标题和完整时间 | 鼠标停在带提醒的任务、长标题或赛事上 |
| 调整外观 | 右键选择小号、大号、跟随系统、浅色、深色或实时毛玻璃 |
| 移动和翻看 | 拖动标题区域，靠近屏幕边缘会吸附。滚轮上下浏览。小号显示 3 条待办，大号 6 条 |
| 打开赛程 | 单击右下角“DFACM 赛事”。点赛事行即可加入待办，点左下角返回 |
| 退出 | 右键选择“退出 DFACM 待办” |

## 定时提醒

右键一项未完成的任务，选择“10 分钟后提醒”或“设置提醒时间…”。时间使用电脑的本地时区，24 小时制。

- 输入 `9:08` 或 `18:30`，程序采用下一次到达这个时间的时刻。中文全角冒号也能用。
- 输入 `2027-01-05 09:30` 这样的未来日期和时间可以指定某一天。按 Enter 确认，按 Esc 取消。无效时间按 Enter 时会得到提示。
- 右侧时钟显示提醒时间。到点变红，已完成项不发送通知。右键可以取消提醒，或重新设置时间。
- 需保持程序运行。退出期间错过的提醒会在下次启动时补发，睡眠期间错过的提醒在唤醒后检查。同一轮到期的任务合并通知。Windows 的勿扰模式、系统通知设置可能隐藏横幅。程序以系统接受请求为准记录已发送状态，不判断用户是否阅读。

![大号深色实机效果](docs/imported.png)

## DFACM 赛事日历

![桌面赛事实机效果](docs/calendar.png)

仅在打开日历或手动刷新时，通过 HTTPS 读取 [DFACM 公开日历](https://dfacm.xyz/calendar/data)。本地待办数据不会上传。最近成功读取的赛程保存在进程内，5 分钟内再次打开可复用，退出后清除。网络失败时可点“重试”或返回本地清单。小号显示 2 行赛事，大号显示 5 行，可滚动。

| 日历内容 | 添加时的默认提醒 |
| --- | --- |
| 开赛时间确定的未来赛事，排除日期未知、全天和估算开赛时间 | 开赛前 15 分钟 |
| 公开日历标为开放报名且明确给出未来截止时间 | 报名截止前 1 小时 |

已进入提前提醒时间段的赛事会在事件发生时提醒。报名截止与开赛可分别加入。同一赛事的同一种提醒只会加入一次，已完成的任务也参与去重。右键可查看原始事件时间并单独更改提醒。已导入的任务按添加时的赛程保存，后续日历更新不会自动改动。重要赛程请以主办方公告为准。

## 本机数据与升级

数据文件在 `%LOCALAPPDATA%\DFACM\Reminders\tasks.json`，包含任务、UTC 时间戳、是否已发送提醒、已导入赛事的标识和时间、位置及外观设置。v0.1.0 的普通任务可直接读取。升级时先退出旧版，建议复制 JSON 留作备份，再双击新版。旧版保存时可能丢弃新增字段。输入框最多 120 个 UTF-16 代码单元。

每次修改先写入同目录临时文件并刷盘，再用 `MoveFileExW` 替换旧文件。读取失败会保留原件并提示，保存失败时卡片会显示警告。退出后复制 JSON 可以迁移清单。删除程序会保留数据。此版本未签名，没有账号和云同步。演示模式 `--demo` 只在内存中使用样例任务。

## 实现

- `src/main.rs` 处理鼠标、窗口顺序、焦点、原生 EDIT 输入控件和缩放。无框分层工具窗口位于桌面图标之上，定时检查 Explorer 桌面层级。
- `src/glass.rs` 在单个窗口里用 Windows.UI.Composition 的 HostBackdropBrush 和圆角剪裁实时模糊背景。D3D11 把预乘透明位图传给独立前景，文字和图标保持清晰。这是 Windows 实时背景模糊，没有实现光学折射。
- `src/draw.rs` 用 GDI+ 绘制卡片、阴影、文字和勾选动画，尊重系统动画偏好。关闭玻璃效果、系统禁用透明或图形接口不可用时，回退到静态壁纸采样和半透明叠色。
- `src/model.rs` 管理任务和本地文件，`src/clock.rs` 负责时间转换，`src/notify.rs` 发送 Windows 通知，`src/tips.rs` 显示原生悬停提示。
- `src/calendar.rs` 在独立线程用 WinHTTP 请求公开赛事，禁用 Cookie、自动身份验证和重定向，限制响应大小。网络请求不阻塞本地编辑。
- `examples/package.rs` 用 Windows 资源 API 嵌入 DFACM 品牌图标、版本和清单。第三方依赖许可见 [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt)。

桌面交互思路参考 [DeskWidgets](https://github.com/VaticUI/DeskWidgets) 和 [MacOS Widgets](https://windhawk.net/mods/macos-widgets)。本项目用 Rust 独立实现，运行无需 Windhawk、Python 或浏览器。

## 构建和验证

从源码目录在 Windows x64 PowerShell 执行，首轮需要下载锁定的依赖。实测工具链为 Rust 1.100.1，x86_64-pc-windows-gnu。

~~~powershell
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
cargo run --locked --release --example package
~~~

最后一条读取 `target/release/dfacm-reminders.exe` 并输出 `target/release/DFACM-Reminders-x64.exe`。若已设置 `CARGO_TARGET_DIR`，请在最后两条命令都加 `--target-dir target`。

v0.2.1 已通过 18 项离线测试、1 项公开日历在线测试和 Clippy 严格检查。此前 v0.2.0 的桌面交互测试环境为 Windows 11 IoT Enterprise LTSC 24H2、系统版本 26100、150% 缩放、Wallpaper Engine 动态壁纸。测试通过给原生输入框送入中文验证保存，未逐个验证输入法选词。其他 Windows 版本、多显示器混合缩放和 Explorer 重启恢复仍待验证。

以下为可选复测。桌面脚本需 Python 3 和 Pillow。退出已有卡片，在空闲的交互式桌面执行，它会临时显示桌面、移动鼠标、点击测试窗口并只截取卡片区域。测试使用独立临时 JSON。`--live` 会访问公开日历，`--notify` 会请求一条本地测试通知。可省略这两个参数做基础离线回归。实测实时毛玻璃需在 Windows 中启用透明效果。

~~~powershell
cargo test --locked live_calendar -- --ignored --nocapture
python tests/desktop_smoke.py target/release/DFACM-Reminders-x64.exe target/smoke --live --notify
~~~
