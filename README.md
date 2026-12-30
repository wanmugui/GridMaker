# GridMaker

Rust 和 egui 编写的走格子地图编辑器，配套命令行场景编译、校验与回放工具。Windows 桌面环境已验证；Linux 上构建桌面版还需 ALSA 开发包（如 `libasound2-dev`）。

## 发布独立游戏

制作端需要 Python 3.10+（含 Tk，Windows 使用 `python`，Linux 使用 `python3`）。从下方步骤构建后，将 `MakerDesktop/target/release/GridMaker.exe` 复制到仓库根目录，与 `pack.py` 放在一起。运行这份编辑器，打开工程，点击「打包游戏」，选择输出目录。请为每次发布选择空目录。

玩家将 ZIP **完整解压到独立目录**，运行其中的游戏程序，不需要 Python 或编辑器。程序根据同目录的 `Game.json` 进入游戏模式，请勿将它放在编辑器旁。F5 重开，F6 快存，F7 读档，F8 回溯。发布包与制作端平台相同，不会跨平台转换 EXE。公开源码的基础模式不包含本地私有图集、音乐或剧情。请仅发布有权分发的素材。

## 启动

安装 Rust stable 和 Visual Studio C++ 构建工具后，在仓库根目录运行以下 PowerShell 命令。

```powershell
cd MakerDesktop
cargo test --release --locked
cargo run --release --locked -- example.json
```

打开右侧「任务」可编辑角色、公共事件、目标和结局。「事件」页的选项可配置可选条件、属性战斗、关系变化、地形和跳转。F5 切换试玩，方向键或 WASD 移动，数字键选择，空格交互。F6 写入单个本地快速存档，F7 读取同一工程的存档，F8 回溯最近 24 次操作。读档会重置回溯历史。

## 最小可玩示例

[山口的信号](MakerDesktop/example.json) 有两条路线。先邀请领航员或选择独行，再通过守卫试炼，最后走向出口。跳过战斗会被拦截。

```powershell
cargo run --release --bin gridscene -- check example.json
cargo run --release --bin gridscene -- play example.json R,1,R,R,1,R
cargo run --release --bin gridscene -- play example.json R,2,R,R,SAVE,1,LOAD,1,R
```

第一条路线的 ending_id 为 together，第二条为 alone。trace 记录每一步的坐标、事件、选项、数值变化和声音。使用 BACK 回溯，SAVE 和 LOAD 在本次命令内保存与恢复。

## 版本与素材

源码仓库提供基础格、示例和简化渲染。图片、声音、模型、导出索引、大型场景及本地备份不随仓库发布。构建脚本在本机素材齐备时自动启用完整资源包。可设置环境变量 GRIDMAKER_PORTABLE=1 强制基础模式。素材版二进制会嵌入本地资源，发布前请检查授权。

[编辑器使用说明](MakerDesktop/README.md) · [示例场景](MakerDesktop/example.json) · [任务运行时](MakerDesktop/src/quest.rs)

## 网页版打包

同一份引擎也能打成**单个离线 HTML**：引擎仍是这个 wasm（egui 试玩内核），关卡、图片、音频、字体全部内联，双击即可试玩，零外部请求。

```bash
# 前置：cargo install wasm-bindgen-cli（版本与 Cargo.lock 中的 wasm-bindgen 一致）
bash web/build_engine.sh            # 从本仓库源码构建 web/maker.js 与 web/maker_bg.wasm
python3 web/pack_web.py MakerDesktop/example.json out/example.html
```

- 图片按需裁到实际帧区、缩放并压成 WebP；音频压成 ogg（缺 `ffmpeg` 时原样内联）。
- 素材从 `--assets` 指定的根目录读取（其中应有 `HollowTV/`、`Audio/` 与 `library.json`）；缺图时打包照常完成，只列出缺失的键。
- 存档走浏览器 IndexedDB 共 24 个槽位（F6/F7 打开记录列表）；F5 重开、F8 回溯与桌面版一致。
- **容量压缩**：中文字体会按引擎源码 + 关卡数据 + 内嵌素材索引（library/starter 的界面文案）里实际出现的字符做子集（19 MB → 0.5 MB 左右，需 `fontTools`）；
  `--max-mb 25` 会以 `--scale/--quality` 为首档，之后按 (缩放, 质量) 档位自动降档重打，直到单文件落进预算。
