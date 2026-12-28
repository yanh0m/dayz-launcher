# DayZ Launcher（Rust 原生实现）

一个用 **Rust** 编写的 DayZ 启动器，目标是与官方 DayZ Launcher 的功能对齐：扫描 Steam 库找到游戏、浏览并筛选服务器、查看服务器详情与模组、配置启动参数、一键连接服务器。

界面用 **[GPUI](https://github.com/zed-industries/zed) + [gpui-kit](https://github.com/longbridge/gpui-kit)** 重绘（GPU 渲染），不是 Electron，也不是内嵌网页——单个原生二进制。

**界面全中文**：标签页、按钮、表头、状态栏、提示与错误信息均为中文；中文由 gpui-kit 系统主题字体渲染（使用时自动回退到系统 CJK 字体）。

## 下载（Windows）

Windows 64 位版由 GitHub Actions 自动构建，发布在 [Releases](https://github.com/yanh0m/dayz-launcher/releases/latest)：下载 `dayz-launcher-windows-x64.zip` 解压即用——`dayz-launcher.exe` 是图形界面，`dayz.exe` 是同功能的命令行版。手动构建见 [§3 构建](#3-构建)。

| 开始游戏 | 服务器 |
| --- | --- |
| ![开始游戏](docs/screenshots/play.png) | ![服务器](docs/screenshots/servers.png) |
| **模组** | **启动参数** |
| ![模组](docs/screenshots/mods.png) | ![启动参数](docs/screenshots/parameters.png) |
| **新闻** | **设置** |
| ![新闻](docs/screenshots/news.png) | ![设置](docs/screenshots/settings.png) |

![加入服务器确认弹窗](docs/screenshots/join_dialog.png)

> 「加入服务器」确认弹窗：启动前先列出该服务器所需的创意工坊模组及本地状态（已安装 / 已停用 / 缺失）。

> 以上截图取自 egui 版本的 Linux 沙箱实机运行（Xvfb + llvmpipe 软件渲染，伪造的 Steam 目录树），新闻页是真实拉取的 Steam 新闻；界面已用 gpui-kit 重绘，布局与截图略有差异（沙箱无显示器，TODO 重拍）。截图里 `steam.sh`、`/tmp/fakesteam` 这种路径是沙箱环境所致，Windows 上会是 `steam.exe`。

## 1. 功能对齐情况

| 官方启动器功能 | 本项目 | 说明 |
| --- | --- | --- |
| 自动定位 Steam 与 DayZ 安装 | ✅ | Windows 注册表 `HKCU\Software\Valve\Steam`、`libraryfolders.vdf` 全库扫描、`appmanifest_221100.acf` 解析（buildid、体积、更新时间） |
| 正式版 / 实验版切换 | ✅ | `221100`（DayZ）/ `1024020`（DayZ Experimental） |
| 服务器浏览器 | ✅ | 主源 Steam Web API `IGameServersService/GetServerList/v1`（`community.steam-api.com`，`filter=\appid\221100`）拿目录；无 key 可选 **DayZ SA Launcher 社区 API**（`ServerSource::Dzsa`，一次返回全量服务器 + 模组列表，无需密钥）或旧 UDP 主服务器 |
| 服务器过滤 | ✅ | 名称/地图、人数下限、仅非空、仅非密码、仅官方 hive、仅第一人称、仅 BattlEye、去重、只看收藏/历史 |
| 排序 | ✅ | 人数、名字、地图、ping、模组数量，升降序 |
| 收藏与最近加入 | ✅ | 持久化到配置文件 |
| 服务器详情 | ✅ | 名称、IP:端口、地图、任务、版本、人数/上限、ping、密码、BattlEye、1PP/3PP、hive 类型、分片 ID、队列、剩余时间（ETM）、关键词原文 |
| 模组识别 | ✅ | 优先用社区 API 的 `mods[].steamWorkshopId`（无需 A2S）；社区 API 未收录该地址时回退 `A2S_RULES` 的 DayZ 二进制 blob 解码。结果只与本地 Steam 创意工坊目录 `workshop/content/221100/<id>` 比对（模组列表仅显示创意工坊来源的模组，`!Workshop` 副本与 `@mod` 目录不进入列表） |
| 模组加载顺序 | ✅ | 上移/下移、全启用/全禁用，顺序写入 `-mod=` 参数 |
| 模组缺失提示 | ✅ | 详情页逐条标记「已装」/「停用」/「缺失」，并给出工坊链接 |
| 加入前模组确认弹窗 | ✅ | 任何「加入服务器」入口（地址栏连接、最近进入/收藏链接、服务器详情「加入服务器」按钮）都会先弹出确认窗：展示所需模组、本地状态（已安装/已停用/缺失/需更新）、大小、工坊 ID 与工坊链接；可「下载缺失模组」「更新模组」（通过 Steamworks SDK 交给本机 Steam 客户端订阅并下载）「重新扫描模组」「刷新工坊信息」；自带版本检测：把本地副本的时间戳（`appworkshop_221100.acf` 的 `timeupdated`，缺失时退回目录 mtime）与创意工坊 `time_updated` 比对，新版本标「需更新」并在摘要行显示「可更新 N」，模组未齐时禁用「加入服务器」并提示还缺什么；服务器未公布模组列表时提示无法核对；需要密码的服务器在弹窗内输入密码 |
| 一键启动并进入服务器 | ✅ | 「开始游戏」按所选方式启动；所有「加入服务器」入口固定直接运行 `DayZ_BE.exe` / `DayZ_x64.exe` 并附加 `-connect=`/`-port=`/`-mod=`，不经过会打开官方启动器并丢掉连接参数的 `steam.exe -applaunch 221100` |
| 启动参数 | ✅ | `-nosplash -noPause -window -dologs -adminlog -netlog -freezecheck -newErrorsAreWarnings -scriptDebug -filePatching -nologs -profiles= -bepath= -cpuCount= -maxMem= -maxVRAM= -battleye`，外加自由文本 |
| 新闻 | ✅ | ISteamNews v2（`community.steam-api.com`，appid 221100） |
| 配置持久化 | ✅ | JSON，写入失败也降级为内存配置并提示 |
| 模组工坊信息 | ✅ | `ISteamRemoteStorage/GetPublishedFileDetails/v1`（无需 key）批量补全名称、大小、更新时间、预览图与工坊链接，结果带内存缓存 |
| 模组版本（更新）检测 | ✅ | 打开「加入服务器」弹窗时，把服务器所需模组的本地时间戳（优先 `steamapps/workshop/appworkshop_221100.acf` 里的 `timeupdated`，读不到时用模组目录 mtime）与工坊 API 的 `time_updated` 比较，较新的条目在弹窗里标为「需更新」，摘要行显示「可更新 N」，详情页同步显示「可更新」并出现「更新 N 个模组」按钮；「更新模组（N）」与「下载缺失模组」走同一 Steamworks 订阅/下载通道，完成后自动重扫。CLI：`dayz mods --server <addr>` 状态列显示 `Outdated`，`--json` 多一个 `outdated` 字段，`--download` 同时覆盖缺失与过期模组 |
| 模组自动下载（补齐） | ✅ | `dayz mods --server <addr> --download` 或详情页「下载/补齐 N 个模组」：通过 **Steamworks SDK**（`bevy_steamworks` / `steamworks`）链接本机已登录的 Steam 客户端，对未订阅的模组调用 `ISteamUGC::SubscribeItem` 订阅，再 `DownloadItem` 触发下载到 `steamapps/workshop/content/221100/<id>`；轮询 `DownloadItemResult` 与 `GetItemState` / `GetItemDownloadInfo` 报告进度，最长等待 45 分钟，完成自动重扫。需要本机 Steam 客户端在线且账号拥有 DayZ；不再需要 SteamCMD，也不需要填写账号密码 |
| 「订阅」通过本机 Steam | ✅ | `ISteamUGC::SubscribeItem` 经 Steamworks SDK 在本机 Steam 客户端内生效：订阅后 Steam 会像玩家手动点「订阅」一样下载并保持更新，取消订阅仍在 Steam 客户端操作。前提是本机已运行并登录 Steam，且账号拥有 DayZ（工坊物品属于付费游戏内容） |
| 账号登录 | ➖ | DayZ 启动器本身没有账号体系，身份由 Steam 客户端承担 |

## 2. 项目结构

```
dayz-launcher/
├── crates/
│   ├── dayz-core/      协议与业务逻辑（无 UI 依赖，可单独复用）
│   │   ├── vdf.rs      Valve KeyValues 解析（libraryfolders.vdf / appmanifest）
│   │   ├── steam.rs    Steam 安装探测、库扫描、appmanifest 解析
│   │   ├── a2s.rs      Source A2S_INFO / A2S_RULES（含 challenge 与多包重组）
│   │   ├── rules.rs    DayZ rules blob 解码（模组列表）
│   │   ├── webapi.rs   Steam Web API GetServerList/v1 客户端与解析
│   │   ├── dzsa.rs     DayZ SA Launcher 社区 API（服务器目录 + 模组列表，免密钥）
│   │   ├── directory.rs 目录组装：Web API / 社区 API / 主服务器源、A2S 合并、批量刷新
│   │   ├── master.rs   Steam 主服务器目录分页（回退源）
│   │   ├── query.rs    并发批量查询、端口探测
│   │   ├── server.rs   ServerInfo / DayzTags / 过滤 / 排序
│   │   ├── mods.rs     本地模组库、启用状态与顺序、与服务器需求比对
│   │   ├── launch.rs   启动命令行构造与 spawn
│   │   ├── workshop.rs Steam 工坊链接
│   │   ├── news.rs     Steam 新闻
│   │   ├── config.rs   配置模型与持久化
│   │   └── util.rs     路径、Windows 参数转义
│   ├── dayz-ui/        全部界面（基于 gpui-kit 1.1 / GPUI 0.3，可无头测试）
│   ├── dayz-launcher/  GPUI 窗口壳（main.rs，打开窗口并挂载 DayzApp）
│   └── dayz-cli/       命令行版，覆盖全部功能，便于脚本化与排错
├── Cargo.toml          workspace
└── README.md
```

UI 与窗口壳分离是刻意设计：`dayz-ui` 只依赖 gpui-kit 的 `App`/`Window`/`Context`，用 `gpui-kit` 的 `test-support` 特性（`#[gpui_kit::test]`）在没有显示器、没有 GPU 的 CI 里做渲染冒烟测试。

## 3. 构建

### Windows（目标平台）

```powershell
# 需要 Rust 1.78+ 与 MSVC Build Tools
rustup default stable

cargo build --release -p dayz-launcher
# 产物：target\release\dayz-launcher.exe（单文件，无运行库依赖）
```

### Linux / macOS（开发与测试）

```bash
cargo test                       # 协议层单测 + 回环 UDP 集成测试 + 无头 UI 渲染测试
cargo run -p dayz-launcher       # 需要 X11/Wayland 与 OpenGL
cargo run -p dayz-cli -- detect  # 命令行版
```

依赖体积较大（gpui-kit → gpui → wgpu/wayland/x11），磁盘紧张时把产物目录挪到别处：

```bash
CARGO_TARGET_DIR=/tmp/dayz-build cargo build --release -p dayz-launcher
```

> 仓库里的 `.cargo/config.toml` 把 crates.io 指向了 `rsproxy.cn` 镜像（国内拉依赖快很多）。如果你在海外或该镜像不可用，删掉这个文件即可走官方源。

## 4. 命令行版 `dayz`

GUI 能做到的事，命令行都能做到，便于验证与脚本化：

```bash
dayz detect                                   # Steam 库、DayZ 安装、buildid
dayz servers                                  # 直接列目录（Web API，含名称/地图/人数）
dayz servers --query --limit 30 --search chern # 再对命中项做 A2S 查询
dayz servers --key <KEY> --limit 50           # 显式指定 Web API key
dayz servers --source dzsa                    # 社区 API：无需 key，自带模组列表
dayz servers --source master --query          # 退回旧 UDP 主服务器
dayz servers --query --json                   # 机器可读输出
dayz server 203.0.113.7:2302                  # 单服详情：先查社区 API，找不到再打 A2S
dayz server 203.0.113.7:2302 --a2s            # 只用 A2S，跳过社区 API
dayz mods                                     # 已安装的创意工坊模组（含大小、来源、启用态）
dayz mods --paths                             # 只输出启用模组的路径（可直接拼命令）
dayz launch 203.0.113.7:2302 --dry-run        # 打印完整命令行，不启动
dayz launch --direct --password hunter2       # 直连方式启动
dayz news                                     # 最新新闻标题
dayz config                                   # 当前配置（JSON）
```

`--dry-run` 是排错利器：它把你将执行的完整命令行原样打印出来，包含 `-mod=` 拼接结果与引号处理。

## 5. 启动方式与参数映射

**Steam 方式（默认，仅用于「开始游戏」）**——由 Steam 负责 DRM、BattlEye 与工坊内容挂载：

```
"C:\Program Files (x86)\Steam\steam.exe" -applaunch 221100 \
    -mod="…\workshop\content\221100\1559212036;…\workshop\content\221100\1564026768" \
    -name=Survivor -nosplash -noPause
```

注意：`steam.exe -applaunch 221100` 会交给 DayZ 的官方启动器处理，官方启动器会忽略 `-connect` 等连接参数，只显示自己的窗口 —— 所以 Steam 方式不用于加入服务器。

**加入服务器（始终直连）**——无论参数页选的是哪种方式，所有「加入服务器」入口都会直接启动游戏程序，不经过 Steam 或官方启动器；安装目录存在 `DayZ_BE.exe` 时优先用它（BattlEye shim），否则用 `DayZ_x64.exe`：

```
"C:\…\steamapps\common\DayZ\DayZ_BE.exe" \
    -mod=…\workshop\content\221100\1559212036;… \
    -name=Survivor -connect=203.0.113.7 -port=2302 -password=hunter2 -nosplash -noPause
```

**不再提供 `steam://connect/<ip:port>` 按钮**：Steam 客户端自 2023 年 9 月更新起，经 `steam://connect/` 链接（以及 Steam 自带的服务器浏览器）连接 DayZ 服务器时会报「Unable to connect to the server, the application ID specified by the server is invalid.」——Bohemia 反馈单 T180671 已确认，至今未修（`steam://run/221100/+connect` 只启动启动器，不会直连）。本项目所有「加入服务器」入口都走 `-connect=`/`-port=` 参数，不受影响；地址栏仍接受 `steam://connect/ip:port` 输入并自动剥掉前缀。

参数构造集中在 `dayz-core/src/launch.rs`，每个 flag 都有单元测试；Windows 引号规则按 `CommandLineToArgvW` 的反斜杠语义实现（模组路径常含 `!`、`@`、空格、中文）。

## 6. 配置文件

| 平台 | 路径 |
| --- | --- |
| Windows | `%APPDATA%\DayZLauncher\config.json` |
| macOS | `~/Library/Application Support/DayZLauncher/config.json` |
| Linux | `$XDG_CONFIG_HOME/dayz-launcher/config.json` |
| 任意 | `DAYZ_LAUNCHER_HOME=<dir>` 覆盖 |

```json
{
  "version": 1,
  "player_name": "Survivor",
  "steam_root": null,
  "dayz_root": "C:\\Program Files (x86)\\Steam\\steamapps\\common\\DayZ",
  "app_id": 221100,
  "launch_method": "Steam",
  "flags": { "nosplash": true, "windowed": false, "max_mem": 8192, "extra": "" },
  "mods": { "entries": [ { "key": "1559212036", "id": 1559212036, "name": "CF", "enabled": true, "order": 0 } ] },
  "favorites": [ { "host": "203.0.113.7", "port": 2302 } ],
  "history": [ { "addr": { "host": "…", "port": 2302 }, "name": "…", "last_played": 1765670400, "joins": 3 } ],
  "filter": { "…": "…" },
  "sort": "Players",
  "query_timeout_ms": 1500,
  "query_workers": 32,
  "server_source": "Dzsa",
  "web_api_key": "",
  "web_api_limit": 100
}
```

配置文件损坏不会导致启动失败：解析错误会退化为默认值，并在界面顶部显示警告。

## 7. 实现要点

### 7.1 服务器列表从哪来

一共有三个可选的源，界面「设置 → 服务器源」与 CLI `--source` 都能切换：

| 源 | 需要 key | 自带名称/人数 | 自带模组列表 |
| --- | --- | --- | --- |
| `WebApi`（Steam Web API） | 是 | 是 | 否（要 A2S_RULES） |
| `Dzsa`（DayZ SA Launcher 社区 API） | 否 | 是 | **是** |
| `Master`（旧 UDP 目录） | 否 | 否 | 否 |
| `Auto` | 有 key 用 WebApi，否则 Master | — | — |

#### Steam Web API（需要 key）

`GET https://community.steam-api.com/IGameServersService/GetServerList/v1/`（HTTPS，不需要额外的客户端）：

```
GET https://community.steam-api.com/IGameServersService/GetServerList/v1/
    ?key=<STEAM_WEB_API_KEY>&filter=\appid\221100&limit=100

-> {"response":{"servers":[{"addr":"1.2.3.4:27016","gameport":2302,"name":"...",
     "map":"chernarusplus","players":45,"max_players":60,"gametype":"...",
     "gamedir":"dayz","secure":true,"dedicated":true,"version":"1.28...",
     "steamid":"...","region":255,"os":"w"}]}}
```

字段语义：`addr` 是 **查询端口**（A2S 用），`gameport` 才是玩家连接用的端口，启动器把这两者分开保存；`filter` 用反斜杠形式（`\appid\221100`，URL 编码为 `%5Cappid%5C221100`）。`limit` 可配置，范围为 10…200 台（默认 100）；配置里的值会在加载和保存时被钳制到这个范围。

拿到条目后立刻就能显示名称、地图、人数——不必先打 UDP。随后再对选中的行并发发 `A2S_INFO`（`0xFF FF FF FF 54 "Source Engine Query" 0x00`）补全 ping、关键词与 rules 里的模组列表；A2S 结果覆盖 Web API 的字段，但空值不覆盖（Web API 已经给了地图时，不会被空应答清掉）。

**API key 从哪来**：免费，登录后在 <https://steamcommunity.com/dev/apikey> 申请（域名随便填，比如 `localhost`）。填在 `Settings → Server browser → Steam Web API key`，或设环境变量 `STEAM_WEB_API_KEY`（配置文件优先）。界面上那个 `Test` 按钮会用 `limit=100` 真请求一次，告诉你这个 key 能看到多少台 DayZ 服务器。

**没有 key 时**：`server_source = "WebApi"` 会明确报错并给出申请链接，不会静默返回空列表。不想申请 key 就用 `Dzsa`（默认，见下节）或 `Master`。

#### DayZ SA Launcher 社区 API（默认，无需 key）

`dzsa.rs`：

```
GET https://dayzsalauncher.com/api/v1/launcher/servers/dayz

-> {"status":0,"result":[{"name":"...","endpoint":{"ip":"1.2.3.4","port":27296},
     "gamePort":27295,"map":"chernarusplus","players":45,"maxPlayers":60,
     "password":false,"vac":true,"battlEye":true,"firstPersonOnly":true,
     "version":"1.30...","verdict":"verified","shard":"public",
     "time":"12:00","timeAcceleration":1,
     "mods":[{"name":"CF","steamWorkshopId":1559212036}, ...]}]}
```

一次返回十几 MB（实测约 9500 台服务器、18 万个模组条目），所以：

- 请求在后台线程里做，GUI 期间照常可用；超时 45 秒、失败重试 2 次，返回 HTML 错误页会被识别成可读错误而不是 JSON 解析失败。
- `endpoint` 是查询地址，`gamePort` 才是玩家连接端口，与 Web API 的 `addr`/`gameport` 语义一致；`DzsaDirectory` 按 `ip:gamePort` 去重（首个胜出）并同时按 `endpoint.port` 建索引，因为详情页拿到的地址既可能是游戏端口也可能是查询端口。
- `verdict == "verified"` 记为已验证；`shard`、`time`、`timeAcceleration`、`1pp`、`battleye` 由 `keywords()` 合成 DayZ 风格的 keyword 串，所以详情页的标签与 Web API 源共用同一套渲染逻辑。
- 模组列表直接来自 `mods[]`，**不再依赖 A2S**；只有社区 API 没有收录这个地址、且服务器也不回 `A2S_RULES` 时，模组列表才标记为「未公布」。

> 这是 **第三方社区项目**（dayzsalauncher.com），不是 Bohemia 官方接口，也没有 SLA 保证；官方启动器另有自己的后端。因此它被实现为一个可切换的源而不是唯一来源，出问题时切到 `WebApi` 或 `Master` 即可。

#### 旧 UDP 主服务器

旧目录的协议是：

```
请求  0x31 | region(0xFF=全部) | 上次最后一条 ip:port | "\appid\221100" | 0x00
响应  0x66 | { ip(4) port(2, BE) } ... | 0.0.0.0:0
```

按最后一条地址翻页，直到收到终止项或达到上限。Master 源只有地址、没有名称和人数，所以必须逐个 `A2S_INFO` 才能填出列表——这正是 Web API 源更快的原因。

### 7.2 查询端口不是游戏端口（仅 A2S 回退路径）

DayZ 的 A2S 查询端口默认是 `游戏端口 + 24714`（如 2302 → 27016），也可以被 `-steamQueryPort` 改掉。启动器按 `[游戏端口, 游戏端口+1, 游戏端口+24714]` 顺序探测，并用成功响应的端口回填，避免后续查询反复猜测。

### 7.3 模组列表（回退路径）：藏在 A2S_RULES 里

DayZ 把模组列表塞进 rules 应答的一个二进制字段：2 字节小端键排序后拼接，值里用 `0x01 0x02` 转义 `0x00`、`0x01 0x03` 转义 `0xFF`、`0x01 0x01` 转义 `0x01`。解密后是 `modId\0modId\0…`（u64 十进制）。`rules.rs` 负责这一步，`mods.rs` 负责与本地工坊目录对账。

因为 rules 应答常常超过单个 UDP 包，`a2s.rs` 实现了 Source 的分片重组（`0xFFFFFFFE` 头 + 分片号/总数 + 2 字节包 ID），并做了乱序、重复包的处理。

### 7.4 模组列表：社区 API 或 A2S_RULES + 工坊元数据 + Steamworks 订阅

一条模组只有工坊 id 时界面很难用，所以拆成三步：

1. **要哪些**：优先取社区 API 的 `mods[].steamWorkshopId`；社区 API 未收录时，退到 `A2S_RULES` 里 DayZ 的二进制 blob（见上节）。两者都没有才标记为「未公布」，不做猜测。
2. **是什么**：对 id 集合去重后 POST 到 `ISteamRemoteStorage/GetPublishedFileDetails/v1`（**不需要 Web API key**）：

   ```
   POST https://community.steam-api.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/
   Content-Type: application/x-www-form-urlencoded

   itemcount=2&publishedfileids[0]=1559212036&publishedfileids[1]=77
   ```

   返回 `title` / `file_size` / `time_updated` / `preview_url` / `result`（`1` 正常，`9` 表示已删除或私有）。单次最多 100 个 id，`workshop.rs` 自动分批；该接口偶发返回空 body，客户端因此带 3 次退避重试。结果存入 `WorkshopCache`，同一 id 跨服务器只查一次；Steam 没有返回的 id 也会被标记为已查询，避免每帧重复请求。
3. **怎么装**：见下节。`modlist.rs` 把三步合成 `ServerModList`（`Installed` / `Disabled` / `Missing` + 名称/大小/更新时间/本地路径），详情面板和 `dayz mods --server` 共用同一份逻辑。

### 7.5 模组订阅与下载：Steamworks SDK 连接本机 Steam 客户端

早期版本用 SteamCMD 命令行下载模组：要匿名或填写账号密码，常拿到 `ERROR! Download item <id> failed (Failure).`，而且下载完 Steam 客户端并不认为玩家「已订阅」。现在改为 **Steamworks SDK**：`dayz-core/src/steamugc.rs` 用 `bevy-steamworks`（`SteamworksPlugin::init_app(221100)` + `bevy_app::App` 驱动回调）拿到一个 `steamworks::Client`，通过 IPC 链接本机正在运行的 Steam 客户端（`SteamAPI_Init` 只连客户端，不启动游戏）：

| 动作 | 调用 | 说明 |
| --- | --- | --- |
| 登录身份 | `client.user().steam_id()` | 账号 ID 显示在设置页 |
| 订阅 | `client.ugc().subscribe_item(id, cb)` | 未订阅的模组自动订阅，等价于在 Steam 里点「订阅」 |
| 下载 | `client.ugc().download_item(id, true)` | 高优先级下载，落到 `steamapps/workshop/content/221100/<id>` |
| 状态 | `item_state()` / `item_download_info()` / `item_install_info()` | 映射为 `Installed` / `Downloading` / `Queued` / `NotSubscribed` |

- 需要本机 Steam 客户端已启动并登录，且账号拥有 DayZ（工坊物品属于付费游戏内容，未拥有的账号订阅会被 Steam 拒绝）；不需要安装 SteamCMD，也不需要在启动器里填账号密码。
- 初始化失败（Steam 未运行、SDK 版本不匹配等）会翻译成中文提示（`describe_init_error`）；设置页「检测 Steam 连接」可一键确认，连上后显示「已连接本机 Steam 客户端」与账号、订阅数。
- 下载流程（`SteamUgc::ensure`）：未订阅 → `subscribe_item`；已订阅但未开始 → `download_item`；`Downloading` → 等；`DownloadItemResult` 返回错误时再 `download_item` 重试一次，仍被拒则在弹窗日志里写明原因。每 200 ms `app.update()` 泵一次回调，界面显示「Steam 正在下载模组…（已就绪 M / N）」，最长等待 45 分钟（`DOWNLOAD_TIMEOUT`）。
- 失败兜底：弹窗里仍保留每个模组的「工坊」按钮，可在 Steam 客户端手动订阅。
- 构建产物：`steamworks-sys` 会把 `libsteam_api.so`（Linux）或 `steam_api64.dll`（Windows）复制到 `OUT_DIR` 并链接；Windows 运行时需要 `steam_api64.dll` 与 `dayz-launcher.exe` 同目录（发布 zip 与 CI artifact 都已包含）。

UI 侧：详情页「所需模组」逐条显示状态 + 大小 + 更新时间 + 工坊按钮；顶部按钮「下载/补齐 N 个模组」触发下载，完成后自动重扫并刷新。设置页「模组订阅与下载（Steam）」提供「检测 Steam 连接」、是否显示工坊信息、是否自动补齐（默认关闭，避免未授权写盘）。
### 7.6 中文字体从哪来

gpui-kit 把中文交给系统主题字体渲染（Windows 微软雅黑、macOS 苹方、Linux 上由 fontconfig 匹配的 Noto CJK / 文泉驿），因此 `dayz-ui` 不再需要自带的 `fonts.rs` 探测逻辑，仓库里也不放字体文件。旧版本的自定义字体探测已随迁移一并移除。

### 7.7 已知的官方缺陷

DayZ 1.30 起 `no3rd` 这个 keyword 的语义发生了反转（DZG-1327）。启动器不猜测，详情页原样展示 keyword，并在命中 `no3rd` 时给出提示文案。

**Steam 的 `steam://connect/` 链接失效**：自 2023 年 9 月的 Steam 客户端更新起，用 `steam://connect/<ip>:<port>`（或 Steam 自带的服务器浏览器「连接」）连 DayZ 服务器会报「Unable to connect to the server, the application ID specified by the server is invalid.」，Bohemia 反馈单 <https://feedback.bistudio.com/T180671> 有记录，至今未修；`steam://run/221100/+connect <ip>:<port>` 也只是启动启动器，不直连。

- 起因在服务器侧：很多 DayZ 服的 `A2S_INFO` 没有上报正确的 app id（常见是 `0`），Steam 的链接分发逻辑便判定「app id 无效」。
- 本项目因此**不提供**「Steam 连接」按钮，也**不推荐**任何 `steam://connect` 路径；所有「加入服务器」入口都直接运行 `DayZ_BE.exe`（优先）或 `DayZ_x64.exe` 并附上 `-connect=<host> -port=<port>`，既不经过 Steam 的链接分发，也不经过会忽略连接参数的 `steam.exe -applaunch 221100`。
- 诊断信息：`ServerInfo` 保留了 UDP 查询得到的 `reported_app_id` / `reported_game_id`（`Web API` / 社区 API 行没有这两个字段，为 `None`）。详情页在服务器上报的 app id 既不是 `221100` 也不是 `1024020` 时显示「上报的 App ID：未上报（A2S 为 0）」或「异常」，并提示改用「加入服务器」按钮。
- 地址栏仍然接受 `steam://connect/ip:port` 这种输入（`util::parse_host_port` 会剥掉前缀），只是启动器不再自己发这个 URL。

## 8. 测试与验证

```
cargo test -p dayz-core             # 88 passed
cargo test -p dayz-ui --test smoke  # 3 passed（gpui-kit 无头渲染 6 个 tab + 加入前弹窗）
```

- **协议层**：`a2s.rs` / `rules.rs` / `query.rs` / `master.rs` 的编解码全部有字节级单测；`webapi.rs` 的 `GetServerList` JSON 解析、去重、URL 编码、HTML 错误页识别与 HTTP 状态码文案，以及 `directory.rs` 的多源选择与 A2S 合并策略，也都有单测；`query.rs` 里起了一个真实的回环 UDP 假服务器，走完 `challenge → info`、`challenge → rules → 模组列表` 全流程。`dzsa.rs` 用真实响应的结构做样本，覆盖服务器与模组解析、`ip:gamePort` 去重、按查询端口反查、vanilla 服务器（空模组但已确知）、未知地址、`status != 0` 与 HTML 错误页。
- **文件解析**：`vdf.rs` / `steam.rs` / `mods.rs` 用临时目录搭出完整的 Steam 树（`libraryfolders.vdf`、`appmanifest_221100.acf`、`workshop/content/221100/<id>/meta.cpp`）验证探测与模组识别。
- **启动命令**：`launch.rs` 覆盖每种 flag、模组拼接、密码与直连、Windows 引号转义。
- **Steamworks 订阅/下载**：`steamugc.rs` 单测（`condition_covers_all_state_combinations`、`condition_labels_are_stable`、`ensure_report_helpers`、`formats_byte_sizes`、`timeout_and_paths`、`init_errors_are_explained_in_chinese`）覆盖：`ItemCondition::from_state` 对 `SUBSCRIBED`/`INSTALLED`/`NEEDS_UPDATE`/`DOWNLOADING`/`DOWNLOAD_PENDING` 组合的判定与中文标签、`EnsureReport` 计数（`total()`/`is_ok()`）、字节格式化、45 分钟超时判定、工坊内容目录推导，以及 Steam 初始化错误（客户端未运行 / 版本不匹配 / 未知）的中文说明。
- **模组更新判定**：`modlist.rs` 单测覆盖「本地较旧 → 需更新 / 时间戳相同 → 最新 / 本地时间戳未知 → 不误报」；`mods.rs` 单测覆盖 `appworkshop_221100.acf` 解析与「清单时间戳优先于目录 mtime」。
- **界面**：`crates/dayz-ui/tests/smoke.rs` 用 gpui-kit 的 `#[gpui_kit::test]` 在无显示器环境下真实构建窗口视图并绘制全部页面（6 个 tab、空/有列表、加入前模组弹窗），保证 UI 代码不会 panic。
- **服务器 app id 诊断**：`server.rs` 的单测覆盖 `reported_app_id_ok()` 对 `221100` / `1024020` / `0`（未上报）与异常值的判定，供详情页的「上报的 App ID」行使用。
- **端到端**：`dayz-cli` 在伪造的 Steam 树上实测 `detect` / `mods` / `launch --dry-run`，输出与预期命令行一致。
- **真机 GUI 冒烟（egui 时期）**：`cargo build -p dayz-launcher` 链接出可执行文件后，在 Xvfb + Mesa llvmpipe 下真实启动，用 XTest 依次点开 6 个标签页，进程存活无 panic，截图见上。**gpui-kit 版本在无显示器的沙箱里只做了编译与无头绘制测试（`cargo test -p dayz-ui`），未做真实 GPU 渲染截图。**状态栏显示 `DayZ 版本：16442330　模组 1 个 · 共 46 B`，与伪造的 `appmanifest` 一致；六页中文文案渲染正常，字体来自 `/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc`（设置页可见）。无 key 状态点「获取服务器列表」，状态栏右侧给出中文的可操作提示，而不是空白页。
- **模组元数据与下载**：`workshop.rs` 的 `GetPublishedFileDetails` 解析、去重分批、缓存命中/未命中与空请求短路；`modlist.rs` 的状态合并（已装/停用/缺失）、名称回退链（API 标题 → rules 名 → 本地名）、`-mod=` 只取已启用；`steamugc.rs` 的状态映射与初始化错误中文提示（见上一条）。真实网络已验证该接口：`1559212036` 返回 `result=1`、`title="CF"`、`file_size=538560`、`time_updated=1791897978`；不存在的 id 返回 `result=9` 且无标题，与解析逻辑一致。
- **Steamworks 运行时未实跑**：开发沙箱没有 Steam 客户端（也没有显示环境），`SteamUgc::init` / `subscribe_item` / `download_item` 的运行时行为没有在真机验证；链接本机 Steam 客户端所需的 `libsteam_api.so`（Linux）与 `steam_api64.dll`（Windows，随发布 zip 一起分发）在 CI 构建中真实链接通过。真机请先在设置页点「检测 Steam 连接」确认。
- **真实网络**：DZSA 社区 API 实测可用（见 §7.1、§9 第 3 条）；`ureq` 的 `Response::into_string()` 有 10 MB 上限而目录约 15 MB，所以 `dzsa.rs` 用 `into_reader()` 流式读完再解析，并对「读完 body 前超时」同样重试；`ISteamNews` 接口实测可用，GUI 的 News 页与 `dayz news` 都拿到了 2026-12 的真实新闻条目（最新一条为 2026-12-03 的 “Brace for the Cold Sale!”，共 7 条），下面的 News 截图就是这一页；沙箱出站网络时好时坏，请求失败时启动器会在状态栏给出可读的网络错误而不是空白页。`IGameServersService/GetServerList/v1` 也真实联通：无 key 时给出「未配置 key + 申请链接」的可操作提示；用假 key 时 Steam 真的回了 `HTTP 403 Forbidden`，启动器把它翻译成「检查这个 key」，而不是抛栈或空白页。本沙箱内 `hl2master.steampowered.com` 不解析、UDP 出站被阻断，所以主服务器与 A2S 只做了协议层与回环测试。

## 9. 已知限制

1. **未在 Windows 上实机验证**。开发环境是无显示器的 Linux 沙箱：注册表读取、`steam.exe -applaunch`、`DayZ_BE.exe` 路径、Steam 客户端的模组挂载行为均按官方文档与公开协议实现，未做真机回归。连 `cargo check --target x86_64-pc-windows-msvc` 都做不了（`ring` 的 C 代码需要 MSVC 的 `lib.exe`，沙箱里没有），所以 `#[cfg(windows)]` 那几段（`reg query` 读 Steam 路径、`CREATE_NO_WINDOW` 启动标志）只经过人工审阅。首次在 Windows 上运行时请先看 `Parameters` 页的 `Command line preview` 确认参数。
2. **没有有效的 key，`GetServerList` 的成功路径未在真机验证**。开发沙箱里 `community.steam-api.com`（HTTPS）可达，无 key 与错 key 两条失败分支都已实测（后者是 Steam 返回的真实 403），但手上没有有效 key，所以「一串真实条目被解析成列表」这一步目前只有单元测试样本覆盖。你填上自己的 key 后点一次 `Test` 就能确认。走 `Dzsa` 源则不需要 key。
3. **A2S 与主服务器仍未与真实服务器联调**：沙箱 UDP 出站被阻断、`hl2master.steampowered.com` 不解析，这两部分只有协议单测与回环 UDP 测试。这也是把 `Dzsa` 设为默认源的原因：服务器详情与模组列表都走 HTTPS，不再依赖 UDP。DZSA 的在线请求已在本沙箱实测：`dayz servers` 返回 9572 台服务器并自带模组数（0.3 s 级别响应约 10–15 s），`dayz server <addr>` 与 `dayz mods --server <addr>` 在社区 API 命中时完全不发 UDP 就能列出 18 个模组与工坊元数据。
4. **「订阅」依赖本机 Steam 客户端**：`ISteamUGC::SubscribeItem` 只能通过 Steamworks SDK 在运行中的 Steam 客户端内生效，因此启动器必须与已登录的 Steam 同机运行，且账号需拥有 DayZ；工坊物品属于付费游戏内容，未拥有的账号会被 Steam 拒绝。订阅后 Steam 会把模组下载到 `steamapps/workshop/content/221100/<id>` 并保持更新，取消订阅需在 Steam 客户端操作。没有 Steam 客户端时启动器只做本地比对与工坊页跳转，不会伪造订阅。
5. **Steamworks 订阅/下载未在真机验证**：开发沙箱没有 Steam 客户端（也无显示环境），`SteamUgc::init`、`subscribe_item`、`download_item` 与 `DownloadItemResult` 回调只做了编译与单元测试。Windows 发布 zip 已包含 `steam_api64.dll`（缺失时启动器无法启动，优先检查它是否与 `dayz-launcher.exe` 同目录）。**加入服务器改为直连 `DayZ_BE.exe` / `DayZ_x64.exe` 同样未在真实 Windows 上验证**，但不再经过官方启动器这一点是由 `steam.exe -applaunch` 的已知行为决定的。
6. 只有当社区 API 未收录该服务器、且它不回 `A2S_RULES` 时，启动器才无法得知所需模组；此时不猜测、不自动下载。
7. **不做服务器端功能**（开服、RCON 管理），也不修改游戏文件与 BattlEye。
8. 服务器列表按需渲染：表格用 gpui 的 `v_virtual_list` 只绘制可见行，因此不再有「最多显示 1500 条」的硬截断，只有 GPU 与滚动流畅度的自然上限。

## 10. 许可证

MIT，见 [LICENSE](LICENSE)。

---

## English summary

A native DayZ launcher written in Rust with [gpui-kit](https://github.com/longbridge/gpui-kit) (GPUI 0.3) — no Electron, no webview. It scans Steam libraries for DayZ, pulls the server list from `IGameServersService/GetServerList/v1` on the Steam Web API (`community.steam-api.com`) or, without any key, from the community DayZ SA Launcher API (`https://dayzsalauncher.com/api/v1/launcher/servers/dayz`, which also carries each server's mod list so no A2S round-trip is needed); A2S_INFO/A2S_RULES remain as the fallback for addresses the community API does not know, reconciles it with locally installed Workshop items, and launches the game with the right `-mod=`, `-connect=`, `-name=` and graphics/logging flags: a plain "Play" goes through `steam -applaunch 221100` unless you pick direct launch, while **joining a server always runs `DayZ_BE.exe`/`DayZ_x64.exe` directly**, because Steam hands `-applaunch` to the official launcher, which drops `-connect`/`-port`. Mismatched mods are listed in a dialog before joining, with local install state, update detection and a one-click download/update button.

```bash
cargo test                     # 99 core tests + headless UI smoke tests
cargo run -p dayz-launcher     # GUI
cargo run -p dayz-cli -- detect
```

Mods are handled in three steps: the community API's `mods[].steamWorkshopId` (or, as a fallback, the server's `A2S_RULES` blob) says *which* Workshop ids are required, `ISteamRemoteStorage/GetPublishedFileDetails` (no API key needed) adds title, size, update time and a preview, and missing or outdated items are subscribed and downloaded through the **Steamworks SDK** (`bevy-steamworks` / `steamworks`): the launcher links against the locally running Steam client, calls `ISteamUGC::SubscribeItem` for items you are not subscribed to yet, then `DownloadItem` and polls `DownloadItemResult` / `GetItemState` into `steamapps/workshop/content/221100/<id>` — the same place the Steam client puts subscribed mods, so DayZ loads them normally. A GUI button and `dayz mods --server <addr> --download` both drive it, and the mod state is re-scanned afterwards. SteamCMD and stored Steam credentials are gone.

Subscription is real (not forged): Steamworks' `ISteamUGC::SubscribeItem` works from any SDK client linked to the local Steam client, so after subscribing Steam treats the item exactly like a manual subscription and keeps it updated. Requirements: Steam is running and logged in on the same machine, the account owns DayZ, and on Windows `steam_api64.dll` sits next to `dayz-launcher.exe` (shipped in the release zip). Where an item still cannot be fetched, the dialog's Workshop button opens the item page for a manual subscription.

Known gaps: never run on Windows in this environment (registry lookup, `-applaunch`, BattlEye paths are implemented from documentation but untested on a real machine); no successful `GetServerList` call was possible here because no API key was available (the failure paths were verified against the live endpoint); and the Steamworks path could not be exercised in the sandbox (no Steam client here), so `SteamUgc::init`, `subscribe_item`, `download_item` and the `DownloadItemResult` callback are compile-checked and unit tested (state mapping, report counts, timeout, Chinese init-error messages) but a real subscription/download is unverified on a real machine. Direct launch when joining a server is likewise untested on real Windows, though the `-applaunch` behaviour it avoids is documented.
