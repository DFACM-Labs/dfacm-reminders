# DFACM 账号待办插件

服务端插件版本为 0.3.0，已与 DFACM 待办 v0.7.0 联调。运行时依赖 HydroOJ 5、Node.js 和站点已有的 MongoDB。测试依赖只在开发机安装。插件通过工作台的页面钩子加入“我的待办”，保留训练区和星标赛事。需要现有的 WorkbenchPageHandler。

## 安装与回退

1. 先在测试站备份正在使用的 addon.json 和同名插件目录。将本目录的 index.ts、service.cjs、panel.html、panel.js、package.json 放入独立的 addons/dfacm-reminders 目录。保持原有插件及顺序，在 addon.json 数组末尾追加该目录的绝对路径。使用站点原本的进程管理方式重启 HydroOJ。
2. 确认 HTTPS 反向代理允许两个 POST 路由，传递 X-DFACM-Device 请求头。禁止记录该请求头、请求正文和响应正文，私有响应不做缓存。站点层的请求大小限制需能容纳 768 KiB 的任务数组和 JSON 外层字段。
3. 使用测试账号验证工作台登录、配对、编辑、同时写入、断网重连和撤销设备。确认工作台星标与训练区正常，匿名访问不能读取待办。桌面正式版固定访问 dfacm.xyz，测试站联调需另行构建对应主机的测试客户端。
4. 回退时还原原配置及原插件目录并重启 HydroOJ，保留 dfacmReminders 集合。客户端仍能在本地编辑，重新启用后会继续尝试同步。

## 数据和授权

- POST /reminders/web 仅供登录的个人账号使用。校验用户权限及绑定当前 UID 的会话 CSRF 令牌。支持 code、devices、revoke、sync 四种 action。
- POST /reminders/device 接收独立的 X-DFACM-Device 标头。pair 交换一次性配对码，sync 和 revoke 使用仅限待办的设备令牌。账号来自配对授权，每次同步都要核对用户权限、令牌摘要和有效期。
- 每个 UID 在 dfacmReminders 集合中对应一个文档。数据库只保存配对码和设备令牌的 SHA-256 摘要。配对码通过单次原子更新消耗。列表写入必须匹配 revision，版本不一致时返回当前快照，客户端合并后重试。
- 任务正文、提醒时间、赛事信息按普通主站数据保存，需随站点数据库进行访问控制和备份。删除待办会在下次成功写入时从当前快照移除。
- HydroOJ 站内比赛报名成功后，待办插件按比赛所在域和比赛 ID 为当前账号新增一项待办。此功能独立于日历星标，仅处理启用后的成功报名。写入失败会记录在 dfacm-reminders 日志，比赛报名仍然有效。

## 本地验证

在 server 目录执行 npm ci 和 npm test。测试用 esbuild 加载 TypeScript 入口，通过模拟 HydroOJ 环境验证路由，再用 mingo 运行 MongoDB 查询和更新表达式。桌面和浏览器联调命令见项目根目录 README.md。
