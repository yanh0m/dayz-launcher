# 更新记录

## v0.1.0

### 自绘标题栏：窗口按钮 + 去掉系统窗口装饰

- **顶栏右侧新增三个窗口按钮**（`crates/dayz-ui/src/view.rs`）：最小化「—」、最大化 / 还原「□ / ❐」（按 `window.is_maximized()` 切换图标）、关闭「✕」（悬停变红）；分别调用 `Window::minimize_window()`、`Window::zoom_window()`、`Window::remove_window()`。`top_bar()` 因此改为接收 `window: &Window`，`render()` 的调用同步改为 `self.top_bar(window, cx)`。
- **顶栏兼作标题栏**：品牌块与页签右侧的空白条加了 `window_control_area(WindowControlArea::Drag)`，Windows 上由 gpui 的 `WM_NCHITTEST` 返回 `HTCAPTION` 完成拖动；同一区域另挂 `on_mouse_down` → `Window::start_window_move()`，供 Linux / macOS 交给合成器拖动（Windows 上该调用是空实现，不冲突）。
- **去掉系统窗口装饰**（`crates/dayz-launcher/src/main.rs`）：`TitlebarOptions { appears_transparent: true, .. }` 隐藏 Windows / macOS 的系统标题栏，`WindowOptions { window_decorations: Some(WindowDecorations::Client), app_owns_titlebar_drag: true, .. }` 让 X11 / Wayland 也走客户端装饰并声明标题栏拖动由应用负责。
- 文档：`docs/known-issues.md` 把「PCL2 原生结构重绘后缺少窗口按钮」一条改为「自绘标题栏未在真机验证」，记录 Linux 尚未补边缘缩放与阴影。
- 未做真机验证：沙盒是无显示器的 Linux 容器且磁盘不足以编译 gpui 依赖树，本轮只做静态检查，交互与观感以 CI / Windows 实机为准。

### 修复：恢复 CI 的 clippy 门禁

- `crates/dayz-ui/src/view.rs` 的 `join_overlay()` 中删掉未使用的 `installs_found` 绑定（`unused_variables`）和 `footer` 上多余的 `mut`（`unused_mut`）——两者在 `-D warnings` 下都是硬错误，导致 CI 的 Clippy 步骤以 exit 101 失败；行为不变。
- 说明：本轮没有新增功能，只修 lint；CI 的 build / tests / 界面检查此前已通过。

### 界面按设计稿 v2 补齐（模组页 / 加入弹窗 / 更多页）

- **模组页做实**（`panels::mods`）：新增统计条（已安装模组 / 需要更新 / 本地占用）；工具条改为「检查更新」「全部更新（N）」「重新扫描」「全部启用 / 全部禁用」，其中「检查更新」向创意工坊补齐已安装模组的元数据（`DayzApp::check_mod_updates`），「全部更新」把落后于工坊的模组交给本机 Steam 客户端重新下载（`DayzApp::update_outdated_mods` → 既有 `download_server_mods`）；表格改为 **模组 | 工坊 ID | 状态 | 大小** 并列，状态列用三色文字（已安装 / 需更新 / 已停用 / 本地模组），去掉了旧的「来源」列（`text::mod_source` 一并删除）。
- **加入前模组确认弹窗**：底部改为设计稿 v2 的单主按钮——还有缺失或过期模组时显示「更新模组（N）」（一次补齐 `to_download + to_update`），模组齐全后自动变成「进入游戏」；新增「更新完成后即可进入游戏」等状态提示。
- **「更多」页追加「日志与帮助」**：打开日志目录（`%LOCALAPPDATA%\DayZ`，缺省回退到 DayZ 目录下的 `profiles`）、服务器列表诊断（显示当前条数与是否正在刷新 + 「重试」触发 `refresh_servers`）、关于（版本号 `CARGO_PKG_VERSION`）与「检查更新」提示；新闻为空时也不再吞掉这一块。
- **文档**：README 的界面布局/加入前弹窗说明同步更新；`docs/known-issues.md` 里的模组页缺口收敛为「逐行取消订阅 / 状态筛选 chip / 主题切换」。
- **验证**：沙箱无法编译 `dayz-ui`（`gpui` 依赖树超出沙箱磁盘），改动仅经 `rustfmt` 语法解析，编译与无头渲染测试由 GitHub Actions CI 执行。

### 界面重绘：PCL2 原生结构（第二版设计稿）

- **顶栏导航从 6 页签改为 PCL2 原生结构 5 页签**：启动 / 服务器 / 模组 / 设置 / 更多；原「启动参数」并入设置页（`panels::parameters_body`），原「新闻」改为「更多」页（Steam 新闻 + 帮助与日志：Steam 连接提示、配置文件路径、日志目录 `%LOCALAPPDATA%\DayZ`）。
- **左侧 304px 玩家栏**：`SidebarSeg::{Player, Config}` 两段切换——玩家卡片（头像首字母、昵称 + 「编辑」就地编辑：输入框 + 「保存」/「取消」，空昵称给出 toast 并回滚）、「启动游戏」大按钮（副行 `DayZ · 启动方式 · N 个模组`）、「启动配置」「模组 N」入口、信息行（游戏路径、磁盘占用、模组启用数、上次服务器可点击直连）、底部「● 启动就绪」与「保存设置」；配置分段显示默认配置、玩家昵称与模组启用数。
- **右侧画布**：启动页改为「快捷主页 / 纯净背景」双模式（`home_pure`）；快捷主页 = 快速加入服务器（地址 + 密码 + 连接）、最近进入的服务器（复制 / 进入服务器）、收藏的服务器（进入 / 移除，空态「去收藏」）；未检测到 DayZ 时给出引导卡片；纯净模式只保留居中的 DZ 标记与提示。
- **底部状态栏**：模组校验完成数、设置保存状态与时间、服务器浏览器进度、就绪指示与版本号；toast 改为底部居中。
- **配色**：整套切到浅色 PCL2 调色板（`C_BG #EAF2FD`、`C_PANEL #FFFFFF`、`C_ACCENT #2C7BE5` 等），`ThemeMode::Light`；服务器详情 / 加入前弹窗里的日志与错误色改为浅色下可读的 `C_MUTED` / `C_ERR`。
- **测试**：修复 `crates/dayz-ui/tests/smoke.rs` 的两处 clippy（`field_reassign_with_default`、`redundant_closure`），并新增 `pcl2_shell_renders_sidebar_and_home_states`（5 个页签、左栏「配置」分段、纯净主页、昵称编辑态），smoke 测试 3 → 4 项。
- **已知缺口**：顶栏未实现设计稿里的最小化/最大化/关闭三个窗口按钮（依赖窗口装饰）；模组页「操作」列仍是「打开目录 / 工坊页面」，逐行「取消订阅 / 更新 / 安装」与状态筛选、「全部更新」尚未实现（取消订阅需要给 `SteamUgc` 增加 `unsubscribe_item`）。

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
