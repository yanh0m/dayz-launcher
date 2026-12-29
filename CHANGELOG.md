# 更新记录

## v0.1.0

### 服务器列表只保留 DayZ SA Launcher 社区 API

- **移除 Steam Web API 与旧 UDP 主服务器**：删除 `dayz-core/src/webapi.rs`（`IGameServersService/GetServerList/v1` 客户端、`ServerSource`、`ServerEntry`）和 `dayz-core/src/master.rs`，`directory::fetch_directory` 现在只接受一个 `&DzsaClient`，始终返回社区 API 的目录。
- **配置**：移除 `server_source` 与 `web_api_key`；`web_api_limit` 更名为 `prefetch_limit`（保留 serde 别名，旧配置可继续读取，取值仍钳制在 10–200）。它现在表示社区列表返回后用于 A2S 测速/刷新的服务器条数，默认 100，并真正接入浏览器刷新流程（此前浏览器固定用 400）。
- **界面**：设置页去掉「数据源」四选项切换与「Web API 密钥」输入框/测试/申请按钮，改为一行固定的「DayZ SA Launcher 社区 API」数据源说明；「预取条数」保留为 A2S 测速条数。服务器空列表提示、状态栏 toast 文案同步更新。
- **CLI**：`dayz servers` 移除 `--source`、`--web-api`、`--master`、`--key`，固定请求社区 API；帮助文本与日志同步更新。
- **测试/文档**：删除 Web API 与主服务器相关单测（`cargo test -p dayz-core` 现为 75 passed）；README 第 7.1 节、已知限制、项目结构与英文简介同步重写。

### 模组订阅与下载改走 Steamworks SDK（取代 SteamCMD）

- **移除 SteamCMD 方案**：删除 `dayz-core/src/steamcmd.rs`、配置项 `steamcmd_path` / `steamcmd_login` / `steamcmd_password`，以及设置页的 SteamCMD 路径、账号、密码、一次性令牌与「检测」按钮。不再需要安装 SteamCMD，也不再把 Steam 账号密码写进 `config.json`。
- **新增 `dayz-core/src/steamugc.rs`**：用 `bevy-steamworks 0.16`（`SteamworksPlugin::init_app(221100)`）与 `bevy-app 0.18` 取得 `steamworks::Client`，经 Steamworks SDK 链接本机正在运行的 Steam 客户端：
  - `SteamUgc::ensure(&ids)`：未订阅的模组调用 `ISteamUGC::SubscribeItem` 订阅，再 `DownloadItem(id, true)` 触发下载；已在下载的直接等待；被拒绝的条目返回在 `EnsureReport.refused` 里。
  - 注册 `DownloadItemResult` 回调（事件队列 `UgcEvent`），UI / CLI 每 200 ms `app.update()` 泵一次；失败项自动 `download_item` 重试一次；每 5 s 用 `GetItemDownloadInfo` 汇报进度；最长等待 45 分钟（`DOWNLOAD_TIMEOUT`）。
  - `ItemCondition::{Installed, Downloading, Queued, NotSubscribed}` 由 `item_state()` 映射，`InstallInfoLite` 提供安装目录与大小；初始化错误（Steam 未运行 / SDK 版本不匹配 / 未知）翻译成中文（`describe_init_error`）。
- **界面**：设置页原「模组下载（SteamCMD）」整段替换为「模组订阅与下载（Steam）」——「检测 Steam 连接」按钮、连接状态与账号/订阅数、工坊元数据开关、选中服务器时自动订阅并下载缺失模组（默认关闭）；下载中显示「Steam 正在下载模组…（已就绪 M / N）」；加入前模组弹窗的更新/下载按钮改走 Steam 通道，失败时日志给出中文原因，并保留「工坊」按钮作为手动订阅兜底。
- **CLI**：`dayz mods download <id...>` 与 `dayz mods --server <addr> --download` 改为调用 `SteamUgc`（订阅 → 下载 → 轮询事件与进度 → 打印安装目录与大小），失败返回非零退出码。
- **工作流与发布**：CI 的 Windows job 与 Release 打包会把 `steam_api64.dll` 一并上传/打进 zip（Windows 运行时该 DLL 必须与 `dayz-launcher.exe` 同目录）；CI 测试在 Windows 上把 DLL 复制到测试可执行文件目录，在 Linux 上用 `LD_LIBRARY_PATH` 指向 `libsteam_api.so`。

### 界面重绘（gpui-kit）

- 整个图形界面（`crates/dayz-ui`）与窗口壳（`crates/dayz-launcher`）从 egui / eframe 迁移到 **gpui-kit 1.1（GPUI 0.3）**，CPU 渲染换成 GPU 渲染。
- 功能与中文文案保持不变：6 个标签页（开始游戏 / 服务器 / 模组 / 启动参数 / 新闻 / 设置）、加入前服务器模组弹窗（本地状态、需更新检测、下载/更新按钮）、后台任务线程与 toast、设置页全部字段（含界面缩放 0.80–1.60；服务器源与 Web API 密钥字段随后已在文首的「只保留社区 API」改造中移除，预取条数保留为 A2S 测速条数）。
- 界面字体改由 gpui-kit 系统主题字体渲染，移除 `dayz-ui/src/fonts.rs` 的自定义字体探测；`dayz-ui/src/joindialog.rs` 合并进 GPUI 视图层。
- 冒烟测试改为 gpui-kit 的 `#[gpui_kit::test]`（`crates/dayz-ui/tests/smoke.rs`，新增 `gpui-kit` 的 `test-support` 开发依赖），无显示器下真实建窗并绘制 6 个标签页与加入前弹窗。
- 依赖变化：移除 `egui`、`eframe`，新增 `gpui-kit = "1.1"`；`rust-version` 提到 1.85；`Cargo.lock` 同步更新。

### 修复

- **SteamCMD 下载/更新模组失败**（`ERROR! Download item <id> failed (Failure).`）—— *此条已被文首的 Steamworks 方案取代，SteamCMD 相关代码与设置项已删除。*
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
