# 无主航道

《无主航道》是一个用 Rust 编写的本地单机命令行游戏原型。

项目当前的正式命名约定：

- 游戏名称：`无主航道`
- 英文标题：`Uncharted Lanes`
- 仓库名 / crate 名：`uncharted-lanes`

当前版本聚焦于“夹缝求生的自由航行”这一最小可玩闭环：

- 新游戏与存档
- 任务接取与完成
- 离线挂机与登录结算
- 飞船升级、招募与换船
- 主动挑战
- 势力声望与成长反馈
- 首单保护与上下文推荐

## 协作与结构

如果你要继续扩展这个项目，尤其是在多人并行修改的情况下，先看一眼 [ARCHITECTURE.md](ARCHITECTURE.md) 和 [WORLD.md](WORLD.md)。

里面说明了：

- 当前模块划分
- 各层职责边界
- 新功能应该落在哪个文件或模块
- 如何尽量减少多人同时改动时的合并摩擦
- 世界观基调、势力关系和命名原则

## 运行方式

需要本机安装 Rust。

```powershell
cargo run
```

如果你在 Windows 上遇到 `cargo run` 因 `rustup/cargo` 代理入口损坏而无法启动，可以改用仓库附带的 PowerShell 应急脚本：

```powershell
.\run.ps1
```

`restart` 命令现在会按平台选择重启方式：

- 开发环境下优先重新执行 `cargo run`
- Windows 使用 PowerShell
- Linux / macOS 使用 `sh`
- 打包后的独立二进制会直接重启自身

程序启动后会进入 REPL。输入：

- `guide` 查看推荐上手流程
- `help` 查看完整命令

## 构建与发布

本地构建 release 版：

```powershell
cargo build --release
```

仓库内已提供 GitHub Actions：

- `CI`：在 Windows、Ubuntu、macOS 上执行 `cargo test --locked`
- `Release`：当推送 `v*` 标签时，自动构建四个平台的 release 二进制，生成 `SHA256SUMS.txt`，并上传到 GitHub Releases

发布流程示例：

```powershell
git tag v0.1.0
git push origin v0.1.0
```

当前 release 产物会包含：

- Windows：`uncharted-lanes-vX.Y.Z-x86_64-pc-windows-msvc.zip`
- Linux：`uncharted-lanes-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz`
- macOS (Intel)：`uncharted-lanes-vX.Y.Z-x86_64-apple-darwin.tar.gz`
- macOS (Apple Silicon)：`uncharted-lanes-vX.Y.Z-aarch64-apple-darwin.tar.gz`
- 校验文件：`SHA256SUMS.txt`

## 推荐试玩路径

第一次试玩建议按这个顺序：

1. `guide`
2. `next`
3. `missions`
4. `accept <id>`
5. `next`
6. 等待任务自动结算
7. `status`
8. `train` 或 `upgrade`
9. `research propulsion`
10. `challenge pirate 1 2 1`
11. `challenge smuggle 2 1 2`
12. `plan trade`
13. `exit`

重新启动后，如果上次设置了挂机计划，会自动进行离线结算。

## 当前命令

```text
help / ?                  查看帮助
guide                     查看新手引导
next                      查看当前局面下推荐做什么
status                    查看当前状态
missions                  查看可接任务
crew                      查看船员详情
talk <名字|all>           与船员对话
recruits [refresh]        查看或刷新人才线索
visit <id|all>            拜访候选人才
recruit <id>              招募候选人才
contracts [refresh]       查看或刷新势力委托
research [方向]           查看或投入舰队研发
report week               查看最近 7 天经营周报
report faction            查看当前势力关系简报
loadout [type]            查看或切换出航配置
log                       查看已接取和已完成任务
accept <id>               接受任务
complete <id>             兼容旧存档；新任务会自动结算
plan <trade|patrol|salvage|training|oddjob|patch|refuel|resupply>
plan clear                停止后台工作
shop                      查看商店
repair                    维修飞船
upgrade                   升级飞船
train                     训练船员
buy <crew|ship|fuel|supplies> 购买项目
challenge pirate 1 2 1    清剿海盗挑战
challenge smuggle 2 1 2   黑市走私挑战
new                       重新开始新游戏并覆盖当前存档
save                      手动保存
restart                   保存并重启当前游戏进程
exit                      保存并退出
```

补充说明：

- 支持少量常见别名，例如 `q -> exit`、`mission -> missions`、`contract -> contracts`、`rep -> report`
- 如果命令拼错，程序会尽量给出最接近的命令建议
- 为避免数值卡死，资金/船体/燃料/补给都可通过低效率后台工种恢复：`plan oddjob` / `plan patch` / `plan refuel` / `plan resupply`
- 燃料和补给现在受储备上限限制；上限会随飞船档位和对应研发提升

## 存档说明

- 主存档文件：`savegame.json`
- 备份文件：`savegame.json.bak`
- 临时文件：`savegame.json.tmp`

当前存档策略：

- 正常保存时先写临时文件，再替换主存档
- 第二次及之后保存会保留一份 `.bak` 备份
- 如果主存档损坏，程序会自动尝试从备份恢复

## 当前试玩目标

当前版本已经覆盖下面这些可试玩内容：

- 至少 3 类任务
- 至少 3 个势力声望变化
- 1 条飞船升级线
- 2 个主动挑战玩法
- 基础挂机与离线结算
- 船员训练与技能成长
- 船员对话
- 候选人才拜访与招募
- 轻量势力委托
- 轻量舰队研发
- 最近 7 天经营周报
- 势力关系简报
- 轻量燃料与补给管理
- 轻量出航配置决策

## 当前边界

当前版本还不是完整游戏，以下内容尚未实现：

- 复杂战斗系统
- 多舰队系统
- 图形界面或 TUI
- 联网、多人、服务器
- 大量剧情与地图扩展

## 验证

运行测试：

```powershell
cargo test
```

当前测试覆盖：

- 命令核心逻辑
- 任务板成长
- 挂机计划取消
- 主动挑战最佳路径
- 任务与事件文本变化
- 存档备份与损坏恢复
