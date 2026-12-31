# 已知问题与未验证项

本文件汇总当前版本仍然存在或尚未在真机上验证的问题，便于排查与后续跟进。

## 界面（gpui-kit 重绘后）

1. **未做真实 GPU 渲染验证**：开发沙箱是无显示器的 Linux 容器（无 GPU、无 X11/Wayland），gpui-kit 版本只通过了编译与无头绘制测试（`cargo test -p dayz-ui`），没有真机截图。
2. **README 截图仍是 egui 版本**：布局与当前 gpui-kit 界面略有差异，待有显示环境后重拍。
3. **中文字体依赖系统**：gpui-kit 用系统主题字体，Linux 上缺 CJK 字体时会显示方块；不再提供旧版 `DAYZ_LAUNCHER_FONT` 覆盖。
4. **界面缩放（0.80–1.60）** 的观感需在真实高分屏上确认。
   - **自绘标题栏未在真机验证**：已去掉系统窗口装饰（`TitlebarOptions::appears_transparent` + `WindowDecorations::Client`），顶栏右侧改由界面自绘最小化 / 最大化（还原）/ 关闭三个按钮，顶栏空白处拖动窗口。Windows 依赖 gpui 的 `window_control_area(WindowControlArea::Drag)` 走 `WM_NCHITTEST`；该交互、最大化时的按钮图标切换、边缘缩放均需在真实 Windows 桌面上确认。Linux 的 X11/Wayland 去掉了服务器端装饰，但尚未补边缘缩放（`start_window_resize`）与阴影。
   - **模组页仍缺的项**：已按设计稿 v2 加上统计条、工坊 ID / 状态列、「检查更新」与「全部更新（N）」；但逐行的「取消订阅 / 更新」、状态筛选 chip（全部 / 需更新 / 未安装）以及设置页的「主题（跟随系统 / 浅色 / 深色）」「打开时自动刷新」开关尚未实现——取消订阅需要先给 `SteamUgc` 增加 `unsubscribe_item`，主题需要把整套自绘浅色调色板参数化。加入前弹窗的「更新模组（N）→ 进入游戏」不受影响，可正常使用。
   - **PCL2 版界面未在真机截图**：调色板、44px 顶栏 / 304px 左栏/画布/状态栏的最终观感需在 Windows 上实际打开确认。

## 功能与环境

5. **未在 Windows 上实机验证**：注册表定位 Steam、`steam.exe -applaunch`、`DayZ_BE.exe` 直连路径均按文档实现。
6. **Steamworks 订阅/下载未在真机验证**：`steamugc.rs` 的状态映射、计数、超时与初始化错误文案有单测，Linux/Windows 链接在 CI 中通过；但开发沙箱没有 Steam 客户端，`SteamUgc::init`、`SubscribeItem`、`DownloadItem` 与 `DownloadItemResult` 回调没有真机实跑。
7. **订阅依赖本机 Steam 客户端**：`ISteamUGC::SubscribeItem` 需与已登录且拥有 DayZ 的 Steam 同机运行；没有 Steam 客户端时只做本地比对与工坊页跳转。Windows 运行时 `steam_api64.dll` 必须与 `dayz-launcher.exe` 同目录（发布 zip 已包含）。
8. **A2S 测速** 依赖 UDP，沙箱出站被阻断，仅协议单测与回环 UDP 测试；社区 API 返回的行在测速前延迟显示为未测量。
   - **服务器列表只有第三方社区 API 一个来源**（DayZ SA Launcher，dayzsalauncher.com）：它停服或未收录某台服务器时列表里就没有这台服务器（仍可按地址直连手动输入）；已移除 Steam Web API `GetServerList` 与旧 UDP 主服务器回退。
9. **Steam `steam://connect/` 链接失效**（官方缺陷，Bohemia T180671）：很多服务器上报的 app id 为 0；本项目因此只用 `-connect=` 直连，不提供 Steam 连接按钮。
10. **服务器未公布模组列表时** 无法核对模组，不猜测也不自动下载。
11. **CI 与本地环境不同**：沙箱无 clippy 组件，clippy 检查在 GitHub Actions 上进行。
12. **模组更新检测依赖创意工坊 API 的 `time_updated`**：接口不可达或本地时间戳未知时跳过判断，不会误报「需更新」。
13. **本清单随每次发布更新**，发现新问题请开 issue。
