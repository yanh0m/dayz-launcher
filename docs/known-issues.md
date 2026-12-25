# 已知问题与未验证项

本文件汇总当前版本仍然存在或尚未在真机上验证的问题，便于排查与后续跟进。

## 界面（gpui-kit 重绘后）

1. **未做真实 GPU 渲染验证**：开发沙箱是无显示器的 Linux 容器（无 GPU、无 X11/Wayland），gpui-kit 版本只通过了编译与无头绘制测试（`cargo test -p dayz-ui`），没有真机截图。
2. **README 截图仍是 egui 版本**：布局与当前 gpui-kit 界面略有差异，待有显示环境后重拍。
3. **中文字体依赖系统**：gpui-kit 用系统主题字体，Linux 上缺 CJK 字体时会显示方块；不再提供旧版 `DAYZ_LAUNCHER_FONT` 覆盖。
4. **界面缩放（0.80–1.60）** 的观感需在真实高分屏上确认。

## 功能与环境

5. **未在 Windows 上实机验证**：注册表定位 Steam、`steam.exe -applaunch`、`DayZ_BE.exe` 直连路径均按文档实现。
6. **SteamCMD 真机下载未验证**：命令拼装、登录参数、脱敏、备份与输出解析有单测；Linux 沙箱缺 32 位 loader，无法实跑。
7. **「自动订阅」不是 Steam 订阅接口**：`SubscribePublishedFile` 需要发行商密钥，`SubscribeItem` 只能在游戏进程内调用，因此用官方 SteamCMD 下载到工坊缓存目录。
8. **A2S / 主服务器** 依赖 UDP，沙箱出站被阻断，仅协议单测与回环 UDP 测试。
9. **Steam `steam://connect/` 链接失效**（官方缺陷，Bohemia T180671）：很多服务器上报的 app id 为 0；本项目因此只用 `-connect=` 直连，不提供 Steam 连接按钮。
10. **服务器未公布模组列表时** 无法核对模组，不猜测也不自动下载。
11. **CI 与本地环境不同**：沙箱无 clippy 组件，clippy 检查在 GitHub Actions 上进行。
12. **模组更新检测依赖创意工坊 API 的 `time_updated`**：接口不可达或本地时间戳未知时跳过判断，不会误报「需更新」。
13. **本清单随每次发布更新**，发现新问题请开 issue。
