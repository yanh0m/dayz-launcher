# 更新记录

## v0.1.0

### 界面重绘（gpui-kit）

- 整个图形界面（`crates/dayz-ui`）与窗口壳（`crates/dayz-launcher`）从 egui / eframe 迁移到 **gpui-kit 1.1（GPUI 0.3）**，CPU 渲染换成 GPU 渲染。
- 功能与中文文案保持不变：6 个标签页（开始游戏 / 服务器 / 模组 / 启动参数 / 新闻 / 设置）、加入前服务器模组弹窗（本地状态、需更新检测、下载/更新按钮）、后台任务线程与 toast、设置页全部字段（含服务器源、Web API 密钥、预取条数 10–200、SteamCMD 路径/账号/密码/令牌、界面缩放 0.80–1.60）。
- 界面字体改由 gpui-kit 系统主题字体渲染，移除 `dayz-ui/src/fonts.rs` 的自定义字体探测；`dayz-ui/src/joindialog.rs` 合并进 GPUI 视图层。
- 冒烟测试改为 gpui-kit 的 `#[gpui_kit::test]`（`crates/dayz-ui/tests/smoke.rs`，新增 `gpui-kit` 的 `test-support` 开发依赖），无显示器下真实建窗并绘制 6 个标签页与加入前弹窗。
- 依赖变化：移除 `egui`、`eframe`，新增 `gpui-kit = "1.1"`；`rust-version` 提到 1.85；`Cargo.lock` 同步更新。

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
