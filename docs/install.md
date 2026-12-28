# 在 Windows 上安装 Garona

在用户使用 Garona 的 Windows x64 电脑上执行。桌面端需要 Microsoft Edge WebView2 Runtime。使用当前用户权限。

## 1. 确认安装位置

用 `Get-Command garona-cli.exe -All -ErrorAction SilentlyContinue` 查找已有安装，同时检查正在运行的 `garona.exe` 路径和默认目录 `%LOCALAPPDATA%\Programs\Garona`。

- 首次安装使用默认目录。用户指定了目录时优先使用该目录。
- 已安装时用原目录中的 `garona-cli.exe --version` 核对版本。已是最新版就跳到第 3 步。若发现多份安装，先确认用户使用哪一份，避免连到另一份数据库。

## 2. 下载并安装正式版

从 [GitHub Releases API](https://api.github.com/repos/wuweiran/garona/releases/latest) 获取最新正式版。选取 `assets` 中的 `Garona-windows-x64.zip`，按其 `browser_download_url` 下载到临时目录。用 `Get-FileHash -Algorithm SHA256` 核对该附件的 `digest`（去掉 `sha256:` 前缀）。校验失败时停止安装。

用 `Expand-Archive` 解压到临时目录。将内层 `Garona` 文件夹的内容放入安装目录，确保 `garona.exe`、`garona-cli.exe` 和 `portable.flag` 位于同一级。

升级便携版时，先让用户从托盘退出 Garona，备份并保留原有 `data` 目录。不要覆盖用户文件或改变已有安装的数据存储模式。

## 3. 配置 PATH 和 Skill

- 将包含 `garona-cli.exe` 的目录加入用户级 `Path`，保留已有条目，按路径忽略大小写去重。用 `[Environment]::GetEnvironmentVariable('Path', 'User')` 读取用户值，追加后用 `[Environment]::SetEnvironmentVariable` 写回 `User`。不要将进程的整个 `$env:Path` 写回用户配置。
- 同步更新当前 PowerShell 会话的 `$env:Path`。如果 Agent 的后续终端尚未继承新值，先用完整路径调用。
- 执行 `garona-cli skill` 学习当前版本。若当前 Agent 支持本地 Skill 且已知用户级技能目录，将随包的 `skills\garona` 复制到该目录下，最终路径为 `<技能目录>\garona\SKILL.md`。保留已有的自定义内容。其他情况下直接使用 CLI。

## 4. 验证

确认 `Get-Command garona-cli.exe` 指向目标目录，`garona-cli --version` 返回预期版本，`garona-cli skill` 输出包含 `name: garona`。无需读取或创建待办。

告知用户安装路径、版本、PATH 和 Skill 配置结果，以及是否需重启终端或 Agent。
