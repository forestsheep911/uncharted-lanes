# Architecture

这份文档描述当前代码结构、模块职责和协作边界。目标不是追求“完美分层”，而是让多人并行修改时尽量少撞文件、少出现跨层耦合、少产生难合并的改动。

## 目标

当前结构主要服务于 4 个协作目标：

1. UI 改动不应顺手改到游戏规则。
2. 文案改动不应顺手改到数值和平衡。
3. 内容扩展不应顺手改到底层数据结构和存档逻辑。
4. 存档和恢复策略应能独立演进，不拖上玩法系统一起改。

## 顶层结构

`src/` 目前分为 4 层：

- `app/`
  终端应用层。负责输入、主循环、UI 渲染、命令分发。
- `game/`
  游戏规则层。负责玩法系统、结算逻辑、内容生成、文本拼装。
- `model/`
  数据定义层。负责状态结构、枚举、序列化数据模型。
- `storage/`
  持久化层。负责存档读写、备份、恢复。

入口文件只有 [main.rs](C:/Users/fores/dev/games/mud-space-captain/src/main.rs)，它只负责启动应用。

## 依赖方向

推荐保持下面这个单向依赖关系：

`app -> game -> model`

`app -> storage -> model`

`game -> storage`
目前不要引入，避免玩法层直接管理落盘细节。

`model`
不依赖 `app`、`game`、`storage` 中的任何模块。

如果某个改动需要打破这个方向，先怀疑设计边界是否放错了。

## 模块职责

### `app/`

- [app/mod.rs](C:/Users/fores/dev/games/mud-space-captain/src/app/mod.rs)
  应用入口、终端生命周期、事件循环、会话日志。
- [app/commands.rs](C:/Users/fores/dev/games/mud-space-captain/src/app/commands.rs)
  命令解析和命令到游戏 API 的映射。
- [app/ui.rs](C:/Users/fores/dev/games/mud-space-captain/src/app/ui.rs)
  ratatui 视图和 HUD 渲染。

适合放在这里的改动：

- 新增命令别名
- 修改快捷键
- 调整布局、颜色、HUD 信息
- 调整输入交互方式

不适合放在这里的改动：

- 任务成功率公式
- 挂机结算规则
- 研究和升级成本

### `game/`

`game/` 是玩法层，但内部继续按职责细分。

- [game/bootstrap.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/bootstrap.rs)
  新游戏初始状态。
- [game/balance.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/balance.rs)
  平衡参数、收益公式、资源上限、研究折扣、成长建议。
- [game/content.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/content.rs)
  任务池、挑战场景、内容模板、内容生成。
- [game/text.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/text.rs)
  面向玩家的文本输出。
- [game/time.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/time.rs)
  虚拟时钟、tick、离线推进、时间格式。
- [game/missions.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/missions.rs)
  任务板刷新、接取、自动结算、任务推进。
- [game/plans.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/plans.rs)
  后台计划启动/停止、持续结算。
- [game/economy.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/economy.rs)
  商店、维修、训练、买船、资源购买。
- [game/progression.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/progression.rs)
  研发升级、势力委托刷新。
- [game/challenge.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/challenge.rs)
  主动挑战玩法。
- [game/crew.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/crew.rs)
  船员对话、候选人才、招募。
- [game/contracts.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/contracts.rs)
  势力委托内容和匹配逻辑。
- [game/report.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/report.rs)
  周报和势力简报。
- [game/history.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/history.rs)
  历史事件写入。
- [game/mod.rs](C:/Users/fores/dev/games/mud-space-captain/src/game/mod.rs)
  游戏层统一导出和模块组织。

经验规则：

- 改“数值”先看 `balance.rs`
- 改“新任务/新事件/新标题/新挑战场景”先看 `content.rs`
- 改“玩家看到的文案”先看 `text.rs`
- 改“任务生命周期”先看 `missions.rs`
- 改“挂机与离线收益”先看 `plans.rs` 或 `time.rs`

### `model/`

`model/` 只负责数据定义，不负责业务规则。

- [model/state.rs](C:/Users/fores/dev/games/mud-space-captain/src/model/state.rs)
  `GameState`、`Player`、`Ship`
- [model/mission.rs](C:/Users/fores/dev/games/mud-space-captain/src/model/mission.rs)
  任务类型和状态
- [model/crew.rs](C:/Users/fores/dev/games/mud-space-captain/src/model/crew.rs)
  船员和招募候选
- [model/faction.rs](C:/Users/fores/dev/games/mud-space-captain/src/model/faction.rs)
  势力、声望、委托
- [model/history.rs](C:/Users/fores/dev/games/mud-space-captain/src/model/history.rs)
  历史事件
- [model/progression.rs](C:/Users/fores/dev/games/mud-space-captain/src/model/progression.rs)
  研究、挂机计划、出航配置
- [model/mod.rs](C:/Users/fores/dev/games/mud-space-captain/src/model/mod.rs)
  统一导出

约束：

- `model/` 中不要写业务公式。
- `label()` 这种轻量显示辅助可以保留。
- 如果某个字段变化会影响存档兼容性，优先在 `model/` 处理默认值，再看 `storage/`。

### `storage/`

- [storage/paths.rs](C:/Users/fores/dev/games/mud-space-captain/src/storage/paths.rs)
  主存档、备份、临时文件路径规则。
- [storage/load.rs](C:/Users/fores/dev/games/mud-space-captain/src/storage/load.rs)
  主存档读取、备份回退、版本校验。
- [storage/save.rs](C:/Users/fores/dev/games/mud-space-captain/src/storage/save.rs)
  保存、替换、是否刷新备份。
- [storage/mod.rs](C:/Users/fores/dev/games/mud-space-captain/src/storage/mod.rs)
  统一导出和存档测试。

这里适合做的事：

- 调整备份策略
- 调整临时文件命名
- 增加更强的损坏检测
- 处理存档版本升级路径

这里不适合做的事：

- 任务结算逻辑
- 研究升级逻辑
- UI 上的“已保存”提示文案

## 推荐协作切分

如果多人并行开发，建议按下面方式切任务。

### 玩法设计 / 数值平衡

主要改：

- `game/balance.rs`
- `game/missions.rs`
- `game/plans.rs`
- `game/challenge.rs`

尽量不要顺手改：

- `app/ui.rs`
- `storage/*`

### 内容扩展

主要改：

- `game/content.rs`
- `game/contracts.rs`
- `game/crew.rs`

允许少量配套改：

- `game/text.rs`

### 文案 / 本地化 / 信息架构

主要改：

- `game/text.rs`
- `game/report.rs`
- `game/crew.rs`

约束：

- 尽量不要把数值埋进文案里硬编码。
- 优先复用 `balance.rs` / `time.rs` 里的现成计算结果。

### UI / 命令交互

主要改：

- `app/ui.rs`
- `app/commands.rs`
- `app/mod.rs`

约束：

- `commands.rs` 只做命令到领域 API 的映射。
- 不要在 `commands.rs` 新写一套业务判断，业务判断应回到 `game/`。

### 数据结构 / 存档兼容

主要改：

- `model/*`
- `storage/*`

配套检查：

- 是否需要 `#[serde(default)]`
- 是否影响旧存档加载
- 是否需要增加回归测试

## 新代码应该放哪里

### 新增一个玩法系统

优先在 `game/` 新建独立模块，而不是把逻辑塞回 `game/mod.rs`。

例子：

- 新的远征系统：`game/expeditions.rs`
- 新的黑市交易系统：`game/black_market.rs`

### 新增一种纯内容

优先加在 `content.rs` 或与其同级的新内容模块里。

例子：

- 新任务标题池
- 新挑战场景池
- 新招募候选模板

### 新增一种纯文本展示

优先放在 `text.rs` 或报表/crew 对应模块里，不要把文本拼接塞进 `commands.rs`。

### 新增状态字段

优先放在 `model/`，然后补：

1. `serde(default)` 或默认值
2. 新游戏初始化
3. 受影响的系统逻辑
4. 测试

## 反模式

以下做法会明显增加未来的合并摩擦。

- 在 `app/commands.rs` 里直接实现完整业务规则
- 在 `model/` 里写复杂结算逻辑
- 在 `storage/` 里偷偷修正玩法状态
- 在 `text.rs` 里硬编码业务公式
- 为了图省事把新功能继续塞进 `game/mod.rs`
- 一个改动同时跨 `app + game + model + storage` 四层，但没有明确理由

如果一个需求真的需要跨很多层，优先拆成多个提交：

1. 先改模型
2. 再改玩法
3. 最后改 UI / 命令 / 文案

## 提交流程建议

推荐一个功能按下面顺序推进：

1. 先改 `model/`，确定状态结构
2. 再改 `game/`，让规则跑通
3. 再改 `app/`，补命令和显示
4. 最后检查 `storage/` 兼容性

这样提交更容易 review，也更容易在冲突时手动重放。

## 测试要求

当前项目以 `cargo test` 为主。

建议遵守：

- 改任务逻辑，至少补一条 `game::tests`
- 改存档逻辑，至少补一条 `storage::tests`
- 改命令解析，优先补 `app::commands::tests`

如果改动只涉及文案或纯 UI，可以不强行补测试，但应避免破坏现有行为。

## 未来演进建议

如果后续规模继续扩大，下一步优先级大致如下：

1. 为 `game/` 增加更明确的 facade，减少子模块间互相调用。
2. 把“内容数据”进一步从代码中抽到数据文件。
3. 引入更明确的存档版本迁移路径，而不是只做版本号检查。
4. 为主要系统补更细粒度测试模块，而不是都放在 `game/mod.rs` 里。

## 简短结论

这套结构的核心原则只有一句话：

谁定义数据，谁不写玩法；谁做玩法，谁不管 UI；谁做持久化，谁不碰业务结算。

只要大体守住这条线，多人同时改时的合并摩擦就会比单大文件结构低很多。
