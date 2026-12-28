# 架构

Windows 桌面端和 CLI 是两个独立进程，共用 Rust 核心与同一份 SQLite 数据库。桌面端关闭时 CLI 仍可读写。

| 模块 | 职责 |
| --- | --- |
| garona-core | 待办规则、时间判断、查询、排序与版本校验 |
| garona-core::storage | rusqlite、事务、版本化 SQL 迁移 |
| garona-cli | clap 参数解析、JSON 输入输出与退出码 |
| desktop | Tauri 2 命令、窗口生命周期、托盘与变更通知 |
| ui | Svelte 5、TypeScript、原生 CSS，主窗口和小窗口共用列表与编辑器 |

Rust 模块用 Cargo Workspace 管理。首版将核心库和 CLI 放在同一个 Cargo 包中，桌面端可直接引用库。Vite 构建前端，静态资源随应用分发。Windows 通过 WebView2 渲染，前端用 Tauri 命令调用核心。发布版不启动 HTTP 服务。

## 数据与刷新

安装版使用 `%LOCALAPPDATA%\Garona`。便携版在两个可执行文件旁放置 `portable.flag`，数据写入同级的 `data\`。两个入口都从可执行文件位置判断模式。目录不可写时报告路径和错误。

业务数据存入 `garona.db`，窗口位置与大小由 Tauri window-state 插件保存，视图、主题和小窗口偏好存入 WebView2 localStorage。便携模式仅迁移业务数据。SQLite 使用 WAL，每个连接开启外键检查并设置有限的锁等待时间。

当前按个人待办规模设计。每次操作读取完整快照，待办与分组分别按行保存 JSON，标签名独立存储。写事务先获取锁再读取版本，只写入变更的行。

桌面端写入成功后通知两个窗口。CLI 写入由桌面端在同一条长连接上每两秒检查 SQLite 的 `PRAGMA data_version` 发现。窗口重新获得焦点时复查，跨日或从休眠恢复时重算日期视图。刷新列表时保留编辑中的草稿。

## 离线运行

字体、图标和脚本随包提供或取自系统。关闭 WebView2 联网功能中应用可控制的非必要项。应用不发起遥测、更新检查或外部资源请求。Markdown 禁用原始 HTML 和远程资源加载，预览仅显示链接和图片的文字。日志不记录待办正文。

发布 NSIS 安装包和便携 ZIP，均需 Windows WebView2 Runtime。便携版解压到可写目录即可使用。
