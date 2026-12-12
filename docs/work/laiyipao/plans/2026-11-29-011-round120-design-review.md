# R120 独立设计终审报告：筛选/切换 chip 键盘可达性

- 任务：t372（kind=review，round=1；reviewedTask=t370 实施）
- 终审人：same-route-reviewer（worker）
- attempt_id：269cadc3-e054-4475-b461-48273568fabd
- 审阅对象：10 页 miniapp vue 共 16 组筛选/切换 chip 的键盘可达性改造
- 基线 HEAD：5c0475b3de5a8194a0ddaae8ca9251d33d21cb6a（全程未变）
- 终审结论：**verdict = pass**，六维全绿，无 blocker / high / medium，同意放行；9 条 low 如实列明，不阻断。

## 一、审阅范围与裁定口径

本轮独立复核 t370 对 16 组 chip 统一补齐四件套：`role=button` + `tabindex=0` + `@keydown.enter=<同handler>` + `:aria-pressed=<同状态式>`，并要求 `@click` / `:class` / `:style` / `v-for` 逐字保留。终审只做只读核验，未改任何 tracked 文件；业务 vue / 契约 / 规范 / QA 报告均未写。

裁定分六维：①正确性 ②一致性 ③可访问性 ④回归安全 ⑤零真值与 hygiene ⑥证据可信度。任一维出现 blocker / high / medium 即判 needs_revision 或 reject；仅 low 则 pass 放行并逐条列明。

## 二、六维终审表

| 维度 | 裁定 | 决定性依据 |
| --- | --- | --- |
| ①正确性 | pass | 16 组四件套语义全对：`@keydown.enter` 与 `@click` 同 handler；`:aria-pressed` 与选中态同值布尔式，无静态 true/false；空值组（equipment / reactions / shop / skills 的「全部」、skins 的 `!keyword`）用正确空值表达式 |
| ②一致性 | pass | 与 R99/R100/R109/R110 键盘三件套及 R81 容器 aria-label 范式一致；`tabindex=0` 后可真 Tab 命中，区别于 R103/R112/R118 的 programmatic focus 落 BODY 环境限制 |
| ③可访问性 | pass | `role=button` + `tabindex=0` + `aria-pressed` 构成 toggle button 语义；真 Tab/Enter 在 rank、skills 两页坐实，其余页 DOM 四件套属性坐实（诚实边界见 low-L6） |
| ④回归安全 | pass | `@click` / `:class` / `:style` / `v-for` 逐字保留；令牌三锚点 tokens.css:14-16 未动；零 `--r120-`；6 契约回归 68/68、全量 247f|1skip / 2325t|2skip；battles 5 template 分支 lastIndexOf 坑已避开 |
| ⑤零真值与 hygiene | pass | auth 四路径 ABSENT、tracked data=0、占位令牌仅内存、HEAD 未变、tracked 仅 .gitignore + 10vue、34 图 UNIQUE34/34 |
| ⑥证据可信度 | pass | QA 报告 G1-G7 全 RC0，真 Tab/Enter 决定性证据成立；3 张 Enter 对照图未逐一列 sha 表但队长亲读有效、非重复计数（见 low-L7） |

## 三、逐维证据明细

### ①正确性（git diff 逐行核，16/16 全对）

- `.gitignore` +4 行（R120 三目录 712-715）。10 vue numstat：bag 2+/1-、battles 2+/1-、enemies 4+/2-、equipment 2+/2-、mastery 2+/1-、rank 2+/1-、reactions 2+/2-、shop 2+/2-、skills 2+/2-、skins 4+/2-。
- rank.vue:26-32 `switchTab(t.key)` + `:aria-pressed=curType===t.key`；bag.vue:55-59 `bagTab=t.key`；enemies.vue:50-54 `categoryFilter=c.key`、:63-68 `counterElement=el`（`:style` 元素色逐字保留）；equipment.vue:37-44「全部」为 `r3Slot===` 空串、部位为 `r3Slot===b.slot`。
- reactions.vue「全部」`r3Element===` 空串 / 元素 `r3Element===el`；shop.vue `r3Group===` 空串 / `r3Group===g.key`；skills.vue `r3Element===` 空串 / `r3Element===el`。
- skins.vue「全部」`:aria-pressed=!keyword`（正确空值式）、稀有度 `keyword===rarityLabel(r)`；battles.vue:31-37 `filter===f.key`（仅 1 处，避开 lastIndexOf 坑）；mastery.vue:84-92 `curFamily===f.family`。
- 全部 `@click` 与 `@keydown.enter` 同 handler 成立，`aria-pressed` 与 active/hit 同值，无静态布尔。

### ②契约 RED→GREEN 真实性

- RED-raw.log 逐字：line4 `23 tests | 16 failed`、line29 Failed Tests 16、line359 Test Files 1 failed、line360 `Tests 16 failed | 7 passed (23)`、line362 Duration 393ms，无 PARSE_ERROR；两次 RED 一致（393ms / 296ms）。
- 16 个失败全部落在缺口 it，7 个不变量 I1-I7 在 RED 期即绿——失败是真实缺口，非假红；不变量非死变量。
- 终审独立复跑 GREEN：契约 23/23 VITEST_RC=0 Duration 227ms，diff-check RC0。

### ③可访问性与真浏览器坐实

- QA REPORT.md（93 行 9 节）：真 Tab 决定性证据在 rank768 trial-out，14 次 Tab：TAB1-3 命中战力/关卡/效率榜，TAB4 空态 CTA，TAB5 BODY，TAB6-8 再循环；`chipCount = withRoleButton = withTabindex0 = withAriaPressed = 3`。
- Enter 翻转：rank768 关卡榜、skills1280 焰，均 press Enter 真键盘，`ariaPressed` 与 `active` 同值。
- 10 页 × 3 视口共 30/30 组合 DOM 四件套全 PASS；battles-768 首轮 viewport 重置时序未就绪，已单独补测覆盖。
- 终审刻意异于 QA 另亲读两张非登录页：`r120-enemies-768`（类别筛选 chip 全部橙色选中 + AI 诚实边界卡）、`r120-mastery-1280`（流派页签 8 chip + AI 建议卡结论/依据/CTA），均真实渲染、零横溢；合成数据 undefined 点为夹具产物，非前端缺陷。

### ④回归安全与独立门禁

- 终审独立复跑全绿：契约 23/23、VUE-TSC RC=0、BUILD:H5 RC=0（DONE Build complete）、git diff --check RC0。
- 契约回归 68/68、全量 247f|1skip / 2325t|2skip；QA §6 G1-G7 全 RC0。
- 令牌三锚点 tokens.css:14-16（`--lyp-token-version:lyp-tokens-v1`、`--lyp-r3-version:lyp-tokens-v3-r3`、`--lyp-r6-version:lyp-tokens-r6`）未动；零 `--r120-`。

### ⑤零真值与 hygiene

- HEAD=5c0475b3 未变；tracked 非 ?? 项 = 11（.gitignore + 10vue），diff-check RC0。
- 产出全 UNTRACKED；tracked data=0；auth 四路径（laiyipao/deploy/.env、.local.keys、remote-config.env、laiyipao/server/.env）ABSENT；无 pem/key。
- 占位令牌 `r120-qa-placeholder-token` 仅内存，零真值；报告零真值。

### ⑥证据可信度

- 34 张截图 UNIQUE34/34；QA 表 30 张 sha 独立重算 MATCH30/30；两张亲读图 sha 匹配。
- 3 张 Enter 对照图（enter-rank-768-{before,after}、enter-skills-1280-{before,after} 中的 Enter 对照）未逐一列于 QA sha 表，但队长已亲读、内容与结论一致，非重复计数；终审据实披露，不据此判阻断。

## 四、发现清单（low，不阻断）

| id | 严重度 | 问题 | 修复建议 / 说明 |
| --- | --- | --- | --- |
| L1 | low | 后端 8080 未起，页面数据全部 init-script 合成 | 环境限制，非实现缺陷；真机联调阶段另行覆盖 |
| L2 | low | 真键盘只 rank、skills 两页坐实，其余 8 页以 DOM 四件套属性坐实 | 属性等价且四件套一致；如需更强可在后续轮补真键盘矩阵 |
| L3 | low | 焦点环探针跨 eval window 不共享，ring-out=null | 未作独立 acceptance 证据；截图肉眼可见焦点环，故不阻断 |
| L4 | low | battles-768 首轮 viewport 重置时序未就绪 | 已单独补测覆盖，结论不受影响 |
| L5 | low | 改前引用 recon 未重做 A-B 对照 | 改前基线由 RED 缺口日志代替，逻辑等价 |
| L6 | low | 真 Tab/Enter 决定性证据仅两页，其余为 DOM 属性 | 如实披露，见 L2；不构成 SR 盲区 |
| L7 | low | 3 张 Enter 对照图未逐一列 QA sha 表 | 队长亲读有效、非重复；建议后续 QA 统一补齐 sha 表 |
| L8 | low | 全量 2 skipped、.gitignore LF→CRLF warning | 既有告警，非本轮引入 |
| L9 | low | 合成数据出现 undefined 显示点 | 夹具字段缺失产物，非前端渲染缺陷 |

## 五、放行建议

verdict=pass。六维全绿、无 blocker/high/medium，16 组 chip 键盘可达性四件套语义正确、回归安全、证据链完整（RED 真实缺口 → 实施 → QA 真浏览器 → 终审独立复核）。同意放行进入分批发布；上述 9 条 low 作为后续可选增强，不构成本轮阻断。

## 六、hygiene 复核

- HEAD：5c0475b3de5a8194a0ddaae8ca9251d33d21cb6a，全程未变。
- tracked 非 ?? 项：11（.gitignore + 10vue），diff-check RC0。
- 令牌三锚点未动；零 `--r120-`；auth 四路径 ABSENT；无 pem/key；占位令牌仅内存。
- 自启后台 job（gates bash-f1d1555d6352497f）已 completed 并回收；报告文件全 UNTRACKED。

（本报告为终审产出，未改任何业务代码、契约、规范或 QA 报告。）