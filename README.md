# GridMaker

Rust 和 egui 编写的走格子地图编辑器，配套命令行场景编译、校验与回放工具。Windows 桌面环境已验证。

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
