---
name: audit-battle-grow-systems
overview: 审计 OKF 战斗/养成系统与三个参考系统的对齐程度，修正 8 项偏差（怒气 4 项 + 元素损伤 3 项 + 文档增强 1 项），确保文档对 AI 可读。
todos:
  - id: fix-rage-init
    content: 修正怒气初始值：技巧系统.md §五.1 表、枚举与常量.md §九「初始怒气」10→20，回合流程.md §二流程图前置说明补充初始怒=20
    status: completed
  - id: add-switch-penalty
    content: 新增换宠怒气惩罚：回合流程.md §五新增子节5.3（floor(当前怒×0.8)，力竭不惩罚），技巧系统.md §五.1表新增行
    status: completed
  - id: add-ultimate-skill
    content: 新增必杀技分类：技巧系统.md §一表新增必杀行、新增§五.2必杀技规则子节，枚举与常量.md §三新增技巧分类枚举+§九新增常量，回合流程.md §四表新增行
    status: completed
  - id: extend-fury-gain
    content: 扩展妙窍回怒：技巧系统.md §五.1表新增「对方妙窍回怒+10」行，回合流程.md §六结算顺序步骤18后补充
    status: completed
  - id: add-burst-damage
    content: 新增爆条爆发伤害：损伤状态.md §四新增4.4子节（渗蚀×0.12/眠靡×0.08/霜凝×0.10/烬焰×0.10/痹滞×0.06），枚举与常量.md §九新增常量表，效果管线.md补充时点触发说明
    status: completed
  - id: add-damage-resistance-reserved
    content: 损伤抵抗公式预留：损伤状态.md §四.1积累公式表新增抵抗因子行（默认R=0.0），枚举与常量.md §九新增常量，标注「供后期开发，当前不生效」
    status: completed
  - id: annotate-cooldown-model
    content: 标注冷却模型简化决策：损伤状态.md §四.2增加显式说明（同类型冷却 vs 明日方舟全类型冷却差异及简化理由），更新§四.1积累公式表说明
    status: completed
    dependencies:
      - add-burst-damage
  - id: append-log
    content: 追加 okf/log.md 变更记录，记录全部7项对齐修正
    status: completed
    dependencies:
      - fix-rage-init
      - add-switch-penalty
      - add-ultimate-skill
      - extend-fury-gain
      - add-burst-damage
      - add-damage-resistance-reserved
      - annotate-cooldown-model
---

## 审计目标

审计 OKF 知识库中战斗/养成系统文档与三个参考系统的对齐程度，修正发现的偏差：

1. **宝可梦模式**：完全复制回合制架构（能力值公式、属相克制、成长进化）——核心已对齐，本次仅做状态记录
2. **明日方舟元素损伤**：将异常状态改为积累条→爆条→冷却机制——发现 3 项偏差
3. **赛尔号2怒气机制**：将技能 PP 改为怒气制——发现 4 项偏差

## 爆条爆发伤害（用户最终指定值）

| 损伤类型 | 爆发伤害公式 |
| --- | --- |
| 渗蚀 | `floor(最大HP × 0.12)` 无来源真实伤害 |
| 眠靡 | `floor(最大HP × 0.08)` 无来源真实伤害 |
| 霜凝 | `floor(最大HP × 0.10)` 无来源真实伤害 |
| 烬焰 | `floor(最大HP × 0.10)` 无来源真实伤害 |
| 痹滞 | `floor(最大HP × 0.06)` 无来源真实伤害 |


爆发伤害在 debuff 施加前结算，可能直接触发力竭。

## 涉及文件与修改策略

| 文件 | 修改内容 |
| --- | --- |
| `okf/玩法设计/技巧系统.md` | 初始怒10→20、换宠惩罚行、必杀技分类§5.2、妙窍回怒行 |
| `okf/玩法设计/损伤状态.md` | 爆条伤害§4.4、抵抗因子预留、冷却模型标注 |
| `okf/战斗系统/回合流程.md` | 初始怒说明、换宠§5.3、必杀技限制、妙窍回怒步骤 |
| `okf/战斗系统/效果管线.md` | 爆条时点触发说明 |
| `okf/数据字典/枚举与常量.md` | 怒气常量、技巧分类枚举、爆发伤害常量、抵抗占位常量 |
| `okf/log.md` | 追加变更记录 |


所有修改忠实于现有文档的 Markdown 结构，在对应章节的现有表格中新增行，或在合适位置新增子节。不创建新文件，不破坏现有内容。