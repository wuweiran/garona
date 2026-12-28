# Garona

Windows 上的个人待办工具。用桌面小窗口随手记事，在主窗口整理待办，也可以让本机 Agent 通过 CLI 读写同一份数据。

数据保存在本机，离线可用。主窗口、常驻小窗口和 CLI 共用 SQLite 数据库。

## 下载

[Windows x64 便携版](https://github.com/wuweiran/garona/releases/latest/download/Garona-windows-x64.zip) · [更新记录](https://github.com/wuweiran/garona/releases)

解压到可写目录，运行 `garona.exe`。需要 Microsoft Edge WebView2 Runtime。升级前从托盘退出应用，备份并保留原来的 `data` 目录。

## 给 Agent 使用

把这句话发给能在本机执行命令的 Agent 即可。

> 请阅读 https://raw.githubusercontent.com/wuweiran/garona/main/SKILL.md ，用 Garona 查询我今天的待办。

便携版的 CLI 和桌面程序放在一起。如果命令不在 PATH 中，把 `garona-cli.exe` 的完整路径也告诉 Agent。

在内网或离线环境中，让 Agent 执行 `garona-cli skill`，直接读取当前版本内置的 [SKILL.md](SKILL.md)。该命令只输出使用说明，不访问待办数据库。便携包中的 `skills/garona` 目录也可直接复制到 Agent 的技能目录。

## Windows 桌面端

开发环境使用 Node.js 24、Rust 1.90、MSVC C++ 构建工具和 Windows SDK，运行时需要 WebView2。仓库根目录执行以下命令。

```powershell
npm ci --prefix ui
npm test --prefix ui
npm run build --prefix ui
cargo build --workspace --locked
.\target\debug\garona.exe
```

修改前端后重新构建 UI 和 Rust 程序。关闭主窗口后小窗口继续运行，右击托盘图标可恢复窗口或退出。

小窗口默认显示「今天」。在底部输入标题，按回车保存。点击标题编辑详情。主窗口支持按分组、标签或关键字筛选，手动排序模式下可拖动同级条目。

## 单独运行 CLI

CLI 只需要 Rust 和 C 编译器，SQLite 随程序编译。

```powershell
cargo test --locked
cargo build --locked
$cli = ".\target\debug\garona-cli.exe"
$item = & $cli todo add "确认上线时间" --json | ConvertFrom-Json
& $cli todo list --view today --json
& $cli todo complete $item.id --revision $item.revision --json
```

默认数据目录为 `%LOCALAPPDATA%\Garona`。用 `--data-dir <目录>` 指定独立数据目录，或在程序旁创建空文件 `portable.flag` 使用便携模式。

## 设计文档

- [产品规则](docs/product.md) · 状态、日期、视图与子待办
- [桌面交互](docs/ui-design.md) · 主窗口、常驻小窗口与托盘
- [数据模型](docs/data-model.md) · 字段、关系与写入约束
- [架构](docs/architecture.md) · Rust、Tauri、SQLite 与便携部署
- [命令行](docs/cli.md) · JSON 读写与冲突处理
- [开发计划](docs/roadmap.md) · 实现顺序与验收标准
