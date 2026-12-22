# Gplay

Windows 64 位便携式视觉小说启动器。用海报墙、列表或沉浸视图管理本地游戏，查看番组计划或 VNDB（视觉小说数据库）的评分和简介，并记录每次运行时长。

从旧版升级时，请先从托盘退出，备份原目录，再用新版程序替换旧版的 `Gplay.exe`。保留原来的 `Data` 文件夹即可继续使用已有资料。

![首次打开的游戏库](docs/游戏库.png)

## 开始使用

1. 在[版本下载页](https://github.com/2534179170-design/Gplay/releases)下载便携压缩包，完整解压到有写入权限的文件夹，运行 `Gplay.exe`。
2. 选择「单个导入」指定游戏启动程序，或选择「扫描文件夹」批量导入。请只选择存放可信游戏的目录。扫描不会运行程序，也不会移动游戏。
3. 进入游戏详情，点击「开始游戏」。关闭主窗口后，程序会在系统托盘继续计时。单击托盘图标恢复窗口，右键选择「退出 Gplay」彻底退出。

需要微软 WebView2（窗口显示组件），通常已随系统安装。若缺少，请使用[微软官方运行组件](https://developer.microsoft.com/zh-cn/microsoft-edge/webview2/)。便携版未使用商业证书签名。建议从本仓库的版本页获取程序并核对校验值。

详细操作与迁移步骤见[使用说明](使用说明.md)。另有[开发计划](Gplay-开发计划.md)和[测试记录](测试记录.md)。

![切换主题外观](docs/主题外观.png)

![纯白主题](docs/纯白主题.png)

## 功能

- 沉浸视图支持底部横向选游戏、左右方向键切换和直接启动。点击排序旁的视图按钮可切回海报或列表。
- 详情页和沉浸视图支持独立的高清背景。可从「管理游戏」选择本地图片，原海报保持不变。内置 [Anime4K](https://github.com/bloc97/Anime4K) 在本机修复和放大小尺寸背景，最高可放大八倍，效果受原图和显卡能力影响。

- 扫描并排除常见设置、安装和卸载工具。多个候选程序时可手动选择。重复导入按程序路径去重。
- 导入时先查番组计划，未能明确关联时补查 [VNDB 作品资料](https://api.vndb.org/kana)。可用中文名、日文名或英文名检索。手动匹配默认同时检索两站，不限类型和分级，也可单独选择来源，比较封面、发行日期、评分和原名。评分统一换算为十分制，不混合两站评分。
- 支持按状态、收藏、自定义分类筛选，以及按最近游玩、添加时间、标题、时长或评分排序。
- 左下角的「主题」提供纯白主题、十套深色配色和自定义背景色。即时预览，保存后随游戏库一起迁移。
- 区分启动程序和计时程序。托盘常驻时可识别从外部启动的已入库游戏。若打开 Gplay 时游戏正在运行，可补记本次已玩时间。
- 游戏库、封面和个人设置保存在程序旁的 `Data` 文件夹。七天到期后自动刷新，手动刷新失败时保留上次成功的资料。

## 从源码构建

使用 64 位 Windows、微软 C++ 桌面开发工具和 Windows 开发工具包、Rust 稳定版（微软编译工具链）、Node.js 24 与 npm（前端构建工具）。开发环境需要 WebView2。项目使用 Tauri 2（桌面窗口框架）、Vue 3（界面框架）和 SQLite（本地数据库）。

在项目根目录用 PowerShell 运行以下命令。

```powershell
npm ci
npm run desktop
```

输出为 `src-tauri/target/release/Gplay.exe`。图标源文件为 `public/mascot.png`，更改后执行 `npm run icons`。窗口依赖本机接口，单开网页无法代替桌面版。

### 运行测试

先完成上面的构建，再运行常规测试、在线资料测试、五分钟计时测试和真实桌面窗口测试。最后一项需先从托盘彻底退出已打开的 Gplay。测试使用隔离目录和临时编译的程序，不需要用户的游戏。

```powershell
cargo test --release --manifest-path src-tauri/Cargo.toml
cargo test --release --manifest-path src-tauri/Cargo.toml -- --ignored --skip five_minutes
cargo test --release --manifest-path src-tauri/Cargo.toml five_minutes -- --ignored --nocapture
node scripts/smoke.mjs
```

网络测试会访问[番组计划](https://github.com/bangumi/api)和 [VNDB](https://api.vndb.org/kana)。如果复制本项目自行分发，请按[应用标识要求](https://github.com/bangumi/api/blob/master/docs-raw/user%20agent.md)更新开发者标识。仓库不含游戏本体、第三方作品封面或个人游戏库。
