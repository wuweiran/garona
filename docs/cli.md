# 命令行设计

`garona-cli.exe` 面向本机脚本和 Agent。命令和字段用英文，JSON 使用 UTF-8。以下为首版接口约定。

## 记录和跟进

```powershell
garona-cli todo add "跟进扩容申请" --json
garona-cli todo list --view today --json
garona-cli todo get $id --json
garona-cli todo update $id --revision 1 --status waiting --status-note "已提交，等审批" --json
garona-cli todo complete $id --revision 2 --json
```

示例中的 `$id` 取自创建结果。实际写入使用最近读取的 revision。复杂正文和批量字段修改可通过 `--stdin` 传入单个 JSON 对象。

```json
{
  "title": "准备周会材料",
  "description": "- [ ] 核对数据\\n- [ ] 补充结论",
  "tags": ["周会"],
  "due": "2026-06-05"
}
```

## 操作范围

| 命令 | 行为 |
| --- | --- |
| todo add / get / update / delete | 创建、读取、部分更新、永久删除 |
| todo list | 可组合视图、关键词、分组、父项、标签、状态和优先级条件 |
| todo complete / cancel / reopen | 切换到已完成、已取消或待处理 |
| todo move | 调整分组、父项或同级顺序 |
| group list / add / update / move / delete | 管理分组与顺序 |
| tag list / add / rename / delete | 管理标签，待办上的标签由 todo update 修改 |

结束仍有未结束子项的父项需显式传入 `--confirm-open-children`。删除父项默认保留子项，`--delete-children` 才会一并删除。

## 返回约定

成功退出码为 0。`--json` 模式下，标准输出只写结果对象或列表数组。错误写入标准错误，格式为含 code 和 message 的 JSON 对象。

| 退出码 | code | 含义 |
| --- | --- | --- |
| 2 | INVALID_INPUT | 参数或字段不合法 |
| 3 | NOT_FOUND | 记录不存在 |
| 4 | CONFLICT | 数据已变更，重新读取后再决定如何处理 |
| 5 | STORAGE_ERROR | 存储操作失败 |

已有待办和分组的修改、移动、删除均需提供预期版本。冲突时不自动重试覆盖。
