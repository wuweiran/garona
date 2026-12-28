# Garona

Windows 上的个人待办工具。用桌面小窗口随手记事，在主窗口整理待办，也可以让本机 Agent 通过 CLI 读写同一份数据。

数据保存在本机，离线可用。目前可通过 CLI 管理待办，桌面窗口尚未实现。

## 本地运行

使用 Rust 1.90 和 C 编译器。Windows 可安装 MSVC 构建工具及 Windows SDK。SQLite 随程序编译。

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
