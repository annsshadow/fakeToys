# laiyipao miniapp：服务端字段上屏普查（t206）

- 日期：2026-12-17
- 范围：`laiyipao/miniapp/src/pages/**/*.vue`（另抽检 `src/components`、`src/pages/_shared`、`src/utils`）
- 目标：找出「服务端下发的英文 key / 技术标识直接上屏」的残余，以及「同一概念在不同页面叫不同名字」的口径不一致。

## 方法（可复核）

1. 模板层：脚本遍历所有页面 `.vue` 的 `<template>`，抽取 `{{ … }}` 插值与 `:aria-label/:title/:placeholder/:alt/:label` 绑定，按枚举类字段名过滤（`status|type|kind|category|rarity|quality|period|result|slot|element|reaction|terrain|mode|reason|code|sku|affix|source|tier|role|state|bucket|currency|payload` 等），逐条人工判定。
2. 脚本层：`grep` 所有 `join(` / `Object.entries(` / `Object.keys(` / 字符串拼接点，检查 key → 中文的映射函数是否存在、未知 key 是否原样返回。
3. 映射函数反查：对每个 `*Label / *Name / map[key] ?? key` 的映射表，与 `laiyipao/server/internal/domain` 的实际取值集合比对，确认「映射表覆盖全部服务端取值」而不是只覆盖见过的几个。
4. 跨页对照：同一服务端字段（`rarity` / `slot` / `quality` / `hash` / `based_on`）在所有页面的中文名逐一对照。

未覆盖：服务端自由文本字段本身（`descr` / `title` / `body` / `message`，服务端就是中文，原样显示是对的）、纯数值字段、以及运行时才能拿到的真实响应（本普查以代码与 `server/internal/**` 的字面量为证据）。

## 普查表

判定口径：**中文** = 服务端字段本身就是中文；**已映射** = 有 key→中文映射且未知值原样返回；**潜在** = 当前取值能覆盖，但新增取值会出现错误/不一致；**泄漏** = 英文 key 或技术标识会出现在玩家可见文本里。

### 元素 / 反应 / 地形

| 字段族 | 上屏点 | 字段来源 | 判定 |
|---|---|---|---|
| element | `battle/battle.vue:85`（HUD 元素层）、`:351`（协同可搭配）、`:580`（反应提示） | `stacks` / 手牌元素 / `REACTION_PAIRS` | 已映射（`ELEMENT_NAME`、`REACTIONS[..].name`） |
| element | `skills/skills.vue:240`、`equipment/equipment.vue:204`、`enemies/enemies.vue:230`、`me/me.vue:1032` | 技能/装备/敌人元素、`elements_used` | 已映射（未知原样） |
| element | `battles/battles.vue:548` | 战报 `elements_used` | 已映射（`ELEMENT_NAME[k] ?? k`） |
| reaction | `battles/battles.vue:682`、`me/me.vue:1038` | 战报 `reactions_used` | 已映射（`/config.reactions` name，未知原样） |
| terrain | `stage/stage.vue:280`、`:290`、`me/me.vue:1043` | 关卡地形 / 战报 `terrain_used` | 已映射（`TERRAIN_NAME`，未知原样） |

### 奖励 / 货币 / 产出 / 周期

| 字段族 | 上屏点 | 字段来源 | 判定 |
|---|---|---|---|
| reward | `mail/mail.vue:11` | `reward_json` | 已映射（`rewardLabel`→`currencyName`，非法 JSON 空串） |
| currency | `signin/signin.vue:333`、`shop/shop.vue:306`、`battles/battles.vue:534`、`me/me.vue:1083`、`:1362` | 钱包 / 掉落 / 价格 / 窃取 | 已映射（`currencyName`） |
| payload | `shop/shop.vue:309` | 商城产出 | 已映射（`payloadName`，含 `gem_instance` 特例） |
| period | `mail/mail.vue:9` | 邮件周期 `daily/weekly/onetime` | 已映射（`periodName`） |

### 宝石 / 稀有度 / 部位 / 阶

| 字段族 | 上屏点 | 字段来源 | 判定 |
|---|---|---|---|
| gem quality | `bag/bag.vue:374`、`:748`、`gems/gems.vue:147`、`:274` | `quality` / `gem_qualities` | 已映射（`qualityName`，未知原样） |
| gem affix | `bag/bag.vue:815`、`:880`、`gems/gems.vue:261` | `affix` | 已映射（`affixName`，未知原样） |
| **equipment slot** | `bag/bag.vue:282`、`:668`、`equipment/equipment.vue:203`、`:332`、`:352`、`:371` | `SeedEquipment.Slot` | **泄漏 / 口径不一致 → 本轮已修**（见下） |
| tier | `equipment/equipment.vue:203`（`★ T{n}`）、`skills/skills.vue:241`（`n 阶`）、`bag/bag.vue:127`（配方产物阶） | 数值 | 非映射问题：数值，三处语义不同（装备阶 / 合成技能阶 / 配方产物阶），不算口径冲突 |
| rarity | `battle/battle.vue:328`（`rarityLabel`）、`skins/skins.vue:121`、`bag/bag.vue:489` | 手牌 `CardRarity` / 皮肤稀有度 | 已映射（当前取值全覆盖）；**潜在**：未知档位时战斗页回落「普通」（撒谎），图鉴/背包原样返回；`legendary` 只有皮肤页认识。当前 `CardRarity` 仅 common/rare/epic，故未修 |
| skin passive | `skins/skins.vue:126` | `passive` | 已映射（未知原样） |
| enemy category | `enemies/enemies.vue:102` | `category`（normal/ranged/flying/special/elite/boss） | 已映射（6 值全覆盖，未知原样） |

### 状态 / 结果 / 类型 / 类目

| 字段族 | 上屏点 | 字段来源 | 判定 |
|---|---|---|---|
| order status | `me/me.vue:516` | `status`（pending/paid/delivered/refunded） | 已映射（未知原样） |
| battle result | `me/me.vue:451`、`:328`、`:396`、`:420` | `result` / `won` | 中文（三元式，取值只有 win/lose） |
| skill kind | `skills/skills.vue:202` | `kind`（active/…） | 已映射（active→主动，其余→被动）；**潜在**：第三种 kind 会显示成「被动」 |
| shop category | `shop/shop.vue`（`groups` 分组） | `category` | 已映射：已知 key 分组，未知归「其他」而不是丢弃 |
| mastery kind | `mastery/mastery.vue:310-316` | 服务端 `masteryLayerKinds` | 已映射（8 值，有契约测试钉住） |
| card kind | `battle/battle.vue:323` | `kind` | 只用于 CSS class，不上屏 |

### 依据 / 来源 / 单号 / 分桶 / 哈希

| 字段族 | 上屏点 | 字段来源 | 判定 |
|---|---|---|---|
| `based_on` | `battles/battles.vue:288`、`:345`、`reactions/reactions.vue:238`、`:271`、`equipment/equipment.vue:484`、`:504`、`skills/skills.vue:582`、`:602` | 服务端 `/me/advice/action` 的 `based_on` | **泄漏（未修）**：实测渲染 `依据：battle_records`；字面量来自 `server/internal/service/advice_action.go:55,221-227`（`battle_records.elements_used`、`user_skills`、`user_equipment`、`/config(v=…)`、`source=battle`）、`growth_cold_start.go:45`（`rule_only`）。见下「未修项」 |
| evidence source/window | `equipment/equipment.vue:60`、`gems/gems.vue:45`、`skills/skills.vue:78`、`reactions/reactions.vue:77` | `R6Evidence.source` / `window` | **泄漏（未修）**：`battle_records · 7d` 原样上屏（`recommendation_impact.go:431-433`、`advice_action.go:167`） |
| causal source | `equipment/equipment.vue:90`、`skills/skills.vue:108`、`gems/gems.vue:45` | `r7GameplayCausal.source` | **泄漏（未修）**：`_shared/r7GameplayCausal.ts:44,62` 明确拼 `battle_records` / `battle_records/战报 #id`；`equipment/equipment.vue:88` 还有一段静态中文夹英文的 `依据：battle_records；…` |
| order sku / code | `me/me.vue:513`（`o.sku`）、`:499`（`r.code`） | 订单 SKU / 兑换码 | 非枚举：兑换码是玩家输入的原码，显示原样正确；订单 SKU 是英文商品编码且接口未下发商品中文名，**疑似可用性缺口**（同一商品在商城叫「金币袋」、在订单里叫 `shop_coin_small`），需服务端补字段，miniapp 单侧无法修 |
| efficiency bucket | `battles/battles.vue:143` | `BattleEfficiencyBucket.bucket` | 非英文枚举：服务端按业务日分桶（`battle_efficiency.go:5-7,24-26`），是日期字符串；建议格式化为 `MM/DD`，不算 key 泄漏 |
| replay hash | `battle/battle.vue:447`、`battles/battles.vue:301`、`me/me.vue:343`、`battle/battle.vue:426`、`battles/battles.vue:314` | `replay_hash` | **口径不一致 → t195 已修**（统一为 `REPLAY_HASH_NAME='回放哈希'`，原「重放哈希」/英文 `hash：`） |
| verify hash | `verify/verify.vue:108`、`:132`、`:188`、`:192` | `expected_hash` / `computedHash` / `actual_hash` | 中文（带来源限定：「服务端记录的哈希 / 本地重放哈希 / 你提交的哈希」）；与「回放哈希」是否要统一成一个名词，属产品口径，本轮未动 |

### 公告 / 邮件 / 其它中文文本

| 字段族 | 上屏点 | 字段来源 | 判定 |
|---|---|---|---|
| announcement | `index/index.vue:399`、`announcements/announcements.vue:229` | `title` / `body` / `created_at` | 中文 + 本地日期格式化（非法日期回退原文/空串） |
| mail | `mail/mail.vue:8-11` | `title` / `body` / `reward_json` / `period` | 中文 + 已映射 |
| defense / battle counts | `me/me.vue`、`battles/battles.vue` | 数值 | 数值，仅格式化问题（`fmt` 已统一） |

## 本轮已修：装备部位名跨页不一致

**缺陷**：同一个 `SeedEquipment.Slot` 在不同页面/后台叫不同名字。

| key | 背包 `bag.vue` | 图鉴 `equipment.vue` | 运营后台 `admin` | 服务端注释 |
|---|---|---|---|---|
| `armor` | 护甲 | **胸甲** | 护甲 | 装备名「拼接胸甲」 |
| `charm` | 挂件 | **护符** | 挂件 | `content.go:522 // 挂件` |

同一件装备的部位在两页两个名字，玩家会以为是两个不同部位；`armor` 叫「护甲」还与同页属性「护甲 +35‰」撞名。口径取多数（背包 / 后台 / 服务端注释）：`armor=护甲`、`charm=挂件`，并收敛到 `src/utils/labels.ts` 的 `SLOT_NAME` / `slotName()`（背包与图鉴共用，未知部位原样返回）。

**RED（旧实现断言原文，`src/pages/slot_name_single_source.test.ts`）**：

```
AssertionError: 同一部位不得叫「胸甲」: expected '装备锻造台EQUIPMENT FORGE测试挂饰AI 推荐 · 优先刷取部…' not to contain '胸甲'
AssertionError: charm 部位名: expected '装备锻造台EQUIPMENT FORGE测试挂饰AI 推荐 · 优先刷取部…' to contain '挂件'
AssertionError: labels.ts 应导出 slotName: expected '// Copyright (C) 2026 annsshadow\n// …' to contain 'export function slotName'
```

**GREEN**：`pnpm vitest run src/pages/slot_name_single_source.test.ts` → 3 passed。

**连带改动**：`src/test/equipment_search_feature.test.ts` 原先钉的是局部函数名 `slotLabel(e.slot)`，改为 `slotName(e.slot)`（断言意图不变：按部位中文名搜索），并把文件头注释里的「胸甲/护符」同步为「护甲/挂件」。

## 确认为泄漏但本轮未修（建议下一单）

1. **依据/来源技术标识上屏**（最值得修）：`依据：battle_records · /config · source=battle`、`battle_records · 7d`、`battle_records/战报 #12`。证据见上表。修法建议：`labels.ts` 增加 `basisName()`（`battle_records*`→战报记录、`/config*`→服务端配置、`user_skills`→我的技能、`user_equipment`→我的装备、`source=battle|reactions`→来源：战斗|反应、`rule_only`→纯规则，未知原样），在 `basedOn.join` / `basis.join` 前 `map`。**未修原因**：取值集合分散在多个服务端文件、且 `source/window` 是否该给玩家看是产品口径，先记录不动。
2. **订单 SKU**：需要服务端在订单响应里补商品中文名，miniapp 单侧无法正确映射。
3. **稀有度回落口径**：`battle.vue rarityLabel` 未知档位回落「普通」（撒谎），图鉴/背包回落原 key。当前 `CardRarity` 只有 common/rare/epic，没有真实可达的错值，故只记录。

## 已排查且未发现问题的字段族

元素、反应、地形、奖励/货币/产出、邮件周期、宝石品质/词条、敌人类别、专精属性 kind、订单状态、商城类目、战报结果、公告/邮件正文（服务端中文）、回放哈希术语（t195 已统一）。

## 限制

- 普查以源码与 `server/internal/**` 字面量为证据，没有连真实后端抓响应；「未知 key 原样返回」只能证明不吞值，不能证明未来新 key 一定有中文名。
- 行号为 2026-12-17 普查时的快照；`bag.vue` / `equipment.vue` 在本轮改动后行号有偏移（部位映射相关行见上文当前行号）。
