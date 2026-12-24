# 更新记录

## v0.1.0

### 修复

- **SteamCMD 下载/更新模组失败**（`ERROR! Download item <id> failed (Failure).`）
  - DayZ（App 221100）的工坊物品通常不接受匿名登录：设置页「模组下载（SteamCMD）」现在提供 SteamCMD 账号、密码与一次性 Steam 令牌验证码。
  - 密码保存在本机 `config.json`，但命令行预览、日志与「复制命令」都会脱敏为 `<密码>` / `<Steam 令牌>`；令牌只保留在内存中，每次下载结束自动清空。
  - 命名账号整批下载仍有失败项时，先备份 `steamapps/workshop/appworkshop_221100.acf`（`.acf.bak`），再对每个失败 id 单独运行一次 `+workshop_download_item 221100 <id> validate` 重试；匿名登录不再做无效重试。
  - 失败诊断（`explain_failure`）全部改为中文，涵盖匿名被拒、密码错误、Steam 令牌、限流、无订阅与普通 `failed (Failure)`。
  - 保底方案：在模组弹窗里点「工坊」按钮，用 Steam 客户端手动订阅（Steam 的订阅接口需要发行商密钥，第三方程序无法伪造）。

- **通过 Steam 加入服务器时打开官方启动器**
  - `steam.exe -applaunch 221100` 会交给 DayZ 官方启动器处理，它会忽略 `-connect` 等参数。
  - 所有「加入服务器」入口（含 CLI）现在直接运行 `DayZ_BE.exe`（存在时优先）或 `DayZ_x64.exe`，并附上 `-connect=` / `-port=` / `-mod=`；`LaunchPlan::build` 也加了同样的兜底（`server` 存在时强制直连）。
  - 普通「开始游戏」仍按设置里的启动方式执行。

### 文档

- README 同步更新：启动方式说明、SteamCMD 登录与重试说明、测试数量（`dayz-core` 共 99 项单测）。
