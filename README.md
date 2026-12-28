# Garona

Windows 上的个人待办工具。用桌面小窗口随手记事，在主窗口整理待办，也可以让本机 Agent 通过 CLI 读写同一份数据。

数据保存在本机，离线可用。当前处于设计阶段，尚无可运行版本。

## 设计文档

- [产品规则](docs/product.md) · 状态、日期、视图与子待办
- [桌面交互](docs/ui-design.md) · 主窗口、常驻小窗口与托盘
- [数据模型](docs/data-model.md) · 字段、关系与写入约束
- [架构](docs/architecture.md) · Rust、Tauri、SQLite 与便携部署
- [命令行](docs/cli.md) · JSON 读写与冲突处理
- [开发计划](docs/roadmap.md) · 实现顺序与验收标准
