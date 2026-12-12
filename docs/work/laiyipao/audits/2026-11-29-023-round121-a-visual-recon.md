# R121-A 侦察：视觉/无障碍维度聚焦侦察（结果数实时播报语义缺口）

- 任务：t374（kind=work，attempt=1，attempt_id=d5f54feb-2dd6-4536-aa7f-708c9a6522fc）
- 执行：design-reviewer-wb（独立侦察，只读；不改任何业务源码）
- 基线 HEAD：d1810c62ebddab5a070a603a8e0c528dd5149a3f（全程未变）
- 报告日期：2026-11-29
- 工具：真 Chromium（agent-browser 0.41.1）+ 本地回环 H5 静态服务器 127.0.0.1:5201（后端 8080 未起，用 init-script 注入合成 config/token 占位，零真值）

## 0. 结论（先说结果）

裁定：**立轮 1 项候选**——miniapp 七个图鉴页的结果数文本（class=result-count）缺 aria-live=polite 实时播报语义，与权威 2026-11-22-001-ai-visual-system.md:214 的逐字要求不符，而 admin 端 9 个视图已全部实现（同仓强对照）。四条件全中。

同轮另探的 document.title / landmark / heading 层级 / 进度条语义 / 表单 label 关联五个方向均被伪缺陷坐实或历史权威排除，见 §8。

## 1. 四条件裁定表

| 条件 | 判定 | 决定性证据 |
| --- | --- | --- |
| ① 真浏览器坐实真实缺陷 | 成立 | 真 Chromium 7 页 × 3 视口 = 21 组合，6 个渲染出 result-count 的图鉴页 18 次命中全部 ariaLiveAttr=null / roleAttr=null；uni-app 编译后该节点是 UNI-TEXT，aria-live 属性透传机制在 R104 已证实可用（同页空态 role=status aria-live=polite 在真浏览器可见）。屏幕阅读器在筛选切换后读不到结果数变化，属真实体验损失。 |
| ② 权威口径一致且唯一 | 成立 | 2026-11-22-001-ai-visual-system.md:214 逐字规定「结果数用 .result-count 文本实时更新并加 aria-live=polite；筛选后焦点不得丢失」；§9:922-929 无障碍底线不可协商；同仓 admin 端 9 视图 result-count 全部带 aria-live=polite（多数并带 role=status）构成正面范式；无任何反向权威或契约禁止该属性。 |
| ③ 修复目标一致唯一 | 成立 | 精确改点=七个页面 result-count 开标签各补 aria-live=polite（可选并补 role=status 对齐 admin）；纯展示层属性，不碰 engine/replay/hash/score/settle/loot/tokens/后端；全仓仅 miniapp 七处 result-count，改点集合唯一。 |
| ④ 可复现坐实 | 成立 | PROBE-rc.log 21 组合数据、21 张截图、静态 grep 三方互证；补属性后可真浏览器复验 ariaLiveAttr=polite。 |

## 2. 决定性证据：结果数实时播报语义缺失

### 2.1 静态源码（miniapp 侧全裸）

全仓 laiyipao/miniapp/src 下 class=result-count 共 7 页各 1 处，开标签均无 aria-live、无 role：

- laiyipao/miniapp/src/pages/announcements/announcements.vue:39  （有 v-if 前缀）共 {{ items.length }} 条公告
- laiyipao/miniapp/src/pages/enemies/enemies.vue:93  显示 {{ filteredEnemies.length }} / 共 {{ enemies.length }} 条
- laiyipao/miniapp/src/pages/equipment/equipment.vue:193  显示 {{ r3FilteredItems.length }} / 共 {{ items.length }} 条
- laiyipao/miniapp/src/pages/gems/gems.vue:133  显示 {{ filteredGems.length }} / 共 {{ gems.length }} 条
- laiyipao/miniapp/src/pages/reactions/reactions.vue:196  显示 {{ r3FilteredReactions.length }} / 共 {{ allReactions.length }} 条
- laiyipao/miniapp/src/pages/skills/skills.vue:191  显示 {{ r3FilteredSkills.length }} / 共 {{ skills.length }} 条
- laiyipao/miniapp/src/pages/skins/skins.vue:111  显示 {{ filteredSkins.length }} / 共 {{ skins.length }} 条

样式定义在 laiyipao/miniapp/src/styles/common.css:344-350（主样式）与 :1070-1073（字距补充），均不涉及任何语义属性。

### 2.2 同仓正面范式（admin 侧全覆盖）

- laiyipao/admin/src/views/ContentView.vue:839  span.result-count aria-live=polite role=status
- laiyipao/admin/src/views/DefensesView.vue:369  同上
- laiyipao/admin/src/views/EconomyView.vue:457  同上
- laiyipao/admin/src/views/EquipmentView.vue:126  同上
- laiyipao/admin/src/views/LevelsView.vue:416  aria-live=polite
- laiyipao/admin/src/views/RecomputesView.vue:487  aria-live=polite
- laiyipao/admin/src/views/SkillsView.vue:249  aria-live=polite
- laiyipao/admin/src/views/UsersView.vue:597  aria-live=polite
- laiyipao/admin/src/views/BattlesView.vue:497  aria-live=polite

历史侦察 ROUND61_B_ADMIN_A11Y_RECON.md:50 与 ROUND92_A_ADMIN_LOADING_RECON.md:93 均已将 admin 的 result-count aria-live=polite 记为「可复用的诚实错误处理范式」。同项目双端不一致，miniapp 侧是确定性缺口。

### 2.3 权威条款

- docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:209-214（§1B.2.5 FilterBar）：H5 横向滚动 chip，活动态 soft 底 + ink 字，结果数用 .result-count 文本实时更新并加 aria-live=polite，筛选后焦点不得丢失。
- 同文档:922-929（§9 无障碍底线不可协商）：信息不得只靠颜色、文字对比度、键盘可达焦点可见、触控目标、reduced-motion、模态对话框闭环。
- 同文档:269：EmptyState 必须含动作按钮与 aria-live/role=status 之一；:657 两步确认成功后 apply-done 用 role=status/aria-live=polite——均佐证本项目对状态播报的一贯要求。
- WCAG 4.1.3 Status Messages（结果数变化须可被辅助技术播报）为平台惯例依据。

## 3. 真浏览器坐实

- 环境：agent-browser 0.41.1；H5 静态 dist 服务器 127.0.0.1:5201（HTTP=200，dist 构建 04:13 含全部 result-count 页面包）；后端 8080 未起，init-script r121-init.js 注入合成 config（含 1 条 QA 公告、1 个 QA 技能、8 个专精族、10 章）+ 占位令牌 r121-qa-placeholder-token + XHR/fetch mock，零真值。
- 脚本：data/probe-rc.js（逐 .result-count 读 text / aria-live 属性 / role 属性 / tagName / cw / sw / isLogin / href）；data/driver-rc.sh（7 页 × 3 视口，cygpath -w 转 init 路径，AGENT_BROWSER_SESSION 同 shell 链式，set viewport 在 open 前）。
- 结果：21 组合全部 isLogin=false、cw===sw（零横溢）。announcements 三视口因合成公告未渲染出 result-count（count=0，属夹具时序，不影响结论）；其余 6 页 × 3 视口 = 18 组合均渲染出 1 个 result-count，18/18 全部 ariaLiveAttr=null、roleAttr=null、tag=UNI-TEXT。完整原始数据在 data/PROBE-rc.log。
- 截图：亲读 rc-enemies-390.png（敌人图鉴页，显示 0 / 共 0 条清晰可见、非登录页）与 rc-skills-1280.png（技能图鉴页，限宽居中、非登录页）确认视觉真实。
- 同页空态对比：enemies.vue:23、equipment.vue:129、gems.vue:72、skills 等空态节点在真浏览器已有 role=status aria-live=polite（R104 探针 PROBE.log 佐证），证明 uni-app H5 编译链不会吞掉 aria-live 属性；缺失是源码未写，不是框架限制。

## 4. 改点建议（供规范轮 test-first）

七页 result-count 开标签各补 aria-live=polite；为与 admin 正面范式一致可并补 role=status，但最小修复为 aria-live=polite 一项。示例（以 enemies.vue:93 为例）：

  改前：text class=result-count 显示 {{ filteredEnemies.length }} / 共 {{ enemies.length }} 条 /text
  改后：text class=result-count aria-live=polite role=status 显示 {{ filteredEnemies.length }} / 共 {{ enemies.length }} 条 /text

其余六页同构。契约建议新增 r121ResultCountLive.contract.test.ts：真实 fs.readFileSync 读 7 页 vue，按 class=result-count 锚点取开标签，断言每处含 aria-live=polite；不变量锁 admin 9 视图不动、common.css .result-count 样式不动、R61/R101/R104 既有 aria-live 断言保留、零 --r121- 业务令牌。GREEN 后须真浏览器复验 6 页 result-count ariaLiveAttr=polite。

## 5. 不重复论证

- R61-A：只查 input 可访问名与错误/即时反馈消息（role=alert / aria-live 在错误态节点），明确不覆盖结果数计数器；本轮对象是筛选结果数实时播报。
- R79-A：查筛选/排序反馈的视觉高亮与 class 切换，未立 aria-live 候选；本轮补的是屏幕阅读器通道。
- R88-A：查搜索体验的样式与清搜索按钮（common.css:344-350 .result-count 仅作样式引用），未查语义属性。
- R104：查骨架屏加载态语义，锁定的是加载中文字与 r6Loading 骨架，非结果数。
- R120：筛选 chip 键盘四件套（role=button/tabindex/keydown.enter/aria-pressed），未触及结果数播报；本轮与 chip 可达性互补。
- R111/R115/R119：令牌真源、登录错误红框、输入属性编译补齐，维度不同。

## 6. 其余方向（伪缺陷与排除项）

### 6.1 document.title（证伪，uni-app 框架自动补齐）

真 Chromium data/PROBE-title.log 18 组合（6 页 × 3 视口）坐实：标准导航页 document.title 正确随 navigationBarTitleText 更新（announce=公告、bag=背包、skills=技能图鉴、rank=排行榜，三视口一致）；自定义导航页（index/battle/me/login）回落为全局标题「来一炮」——由 pages.json 的 globalStyle.navigationBarTitleText 决定，属 uni-app 框架行为，不是页面漏配。源码 grep document.title 零命中不等于缺陷（与 R119 输入属性编译补齐同一类陷阱）。不立轮。

### 6.2 landmark / heading 层级（历史排除）

真 Chromium 18 组合 landmarks 六类 role/native 全 0/0、headings 全空。但 ROUND60_A11Y_RECON.md:13/52/87 已明确将 axe 的 landmark-one-main / page-has-heading-one / region 五项 violation 判为「H5 框架层全站结构，修复需改框架模板/全局 meta，风险高，超出低风险」；2026-11-22-001-ai-visual-system.md 无 heading/landmark 正向权威条款。无一致修复目标，不立轮。

### 6.3 进度条语义（历史判语义堆砌）

全仓 vue 源码 role=progressbar / aria-valuenow / aria-valuemin / aria-valuemax 零命中；ROUND108_A 已真 Chromium 三视口九组合坐实每条进度条旁都有 AX 可读数字文本（0/5、已拥有 0/0、n%），§1B.2.6 数字文本路径已达标，补语义属语义堆砌。不立轮。

### 6.4 表单 label 关联（历史已覆盖）

aria-labelledby / aria-describedby 在 vue 源码零命中，但 R61-A 已坐实 uni-app H5 编译后 input 带 aria-label 可访问名，R107/R115 已补表单错误语义与红框；本轮 PROBE-title.log 显示有 input 的页 labeledInputs=inputCount（bag 1/1、skills 1/1、login 2/2），无新缺口。

### 6.5 其他计数文本（scope 边界）

battles.vue:41 filter-count（已加载 N 场）、rank.vue:39 rank-count（显示前 N 名）、bag.vue:153 dim 文本（N / M）不在 §1B.2.5 的 .result-count 定义域内；权威只点名 .result-count，本轮不做扩大化修复，避免改点不唯一。列观察项 OBS-1：若后续要统一所有筛选计数播报，应另立规范轮明确范围。

## 7. 截图 sha256 表（21 张 rc 证据）

| 文件 | sha256 |
| --- | --- |
| rc-enemies-390.png | db945044b97484f4ac8d707aa981d4015e9130530f755b2e36609f4c8d485952 |
| rc-enemies-768.png | cbb524487ba045bf075486fd591583ae20dea8da147cf31d6eb51cbdf0a0dcc1 |
| rc-enemies-1280.png | 23cde163e36da6c296f686e7215d5fe64799f991c86c343476d3f3030ed7f04c |
| rc-equipment-390.png | b1c7c45d6f567c63e235c5fe604f15bd63d60802e8f0b29feb78c0eff040e142 |
| rc-equipment-768.png | c30db8da940ff765526f056f620490d785dacba5348fec4ce951402b4f69a930 |
| rc-equipment-1280.png | 8e9ce1fef61df6942e87f47fa32fefb1aaba719b7287665688fdd314c330e0be |
| rc-gems-390.png | bacd2bd9df75b35dc45dc86e917309023a166d156ae0fb729dd2143ef0f4f9cd |
| rc-gems-768.png | 95af0ee9845bcf9edd185b170e1f31d44029c0a1d14c163633121c7d079150e0 |
| rc-gems-1280.png | ecbd7af53bdd78ad0a6dddb493eb6e1f98d0ccc3487621714aeebab2e65b0248 |
| rc-reactions-390.png | 7c9b5582b1c8eb95cecb0be552231dc4b09c59192e3c2a3e21fae793e4e9a1f4 |
| rc-reactions-768.png | 4d89abe7db203cbe5bd0ae1a6ea1939b23ea85acee5f95b9d5eaff3d3f76eafa |
| rc-reactions-1280.png | f1d635f1fff32ae3ea6e2be0566468a175cbbba52afcdc004a1c15ff3bf81e92 |
| rc-skills-390.png | f5a74fb80388b89ee1c9e0a282903e1fb0727c33858477fa92c05b137f056776 |
| rc-skills-768.png | 9504bba98850c9bf1aa29dcf96b9410ac3897c546a0474c12e6a85cadd2437d6 |
| rc-skills-1280.png | dc6a0411107c578bdc1fedcf4b8fda7503f5458d1919f19e96c0089f1f47b088 |
| rc-skins-390.png | b519d0a074b81b7ad3e6b8d208f3118bf9ce7ea7b3a12ee602e9abe0b01f53cd |
| rc-skins-768.png | ffbca6d7969b99ffa214ad7ba3436a68cee5026261d3fd43b9eaf7a4fa41d7cd |
| rc-skins-1280.png | c12dc298b3144e339a0ffe8dc3ac13c6934bbd3f0fcf60a91743924c9f74252e |
| rc-announcements-390.png | b1567bdc8e4a9ff58822afc4a81686ec053eca34f387831f4105583a20bb4377 |
| rc-announcements-768.png | 4acbd7ea339cc875a95f3d028dc6cd52075bea0ef71940144d3ab51c50686fd6 |
| rc-announcements-1280.png | 83f535a876f54c4646098718e78d59718c2a39aa87a15b08775a55c74f2ffa1e |

另有 18 张 title-*.png（PROBE-title.log 的伪缺陷取证，非候选证据），见同目录。

## 8. 诚实边界

- 数据由 init-script 合成（后端 8080 未起），但缺陷在 DOM 属性结构层，与数据真伪无关；合成 0 条数据下 result-count 文本为「显示 0 / 共 0 条」，仍能验证节点存在与语义属性缺失。
- announcements 三视口 result-count count=0 为合成公告未在该页渲染的时序差异，静态源码 :39 确认节点存在，不影响候选成立；GREEN 复验时应单独覆盖。
- aria-live 的实际屏幕阅读器播报效果未在真机 NVDA/VoiceOver 验证；本报告以 DOM 属性 + 权威条款 + admin 同构范式为证据，属可复现的语义层缺口。
- role=status 是否必须同时补（admin 多数带、部分仅 aria-live）由规范轮定夺；本轮只锁定权威逐字要求的 aria-live=polite 为最小必要项。
- 真浏览器无法证明「补前一定读不到」的听觉体验，只能证明语义属性缺失；已按 R104 同页空态对照证明编译链不吞属性。

## 9. hygiene

- HEAD=d1810c62 全程未变；git status --porcelain 去 ?? 后 TRACKED=0；git diff --check RC=0。
- 业务 vue 零 --r121-；auth 四路径 ABSENT（laiyipao/deploy/.env、.local.keys、remote-config.env、laiyipao/server/.env）且无 pem/key。
- 自启 job 全回收：静态 server bash-326b131e、title driver bash-3385ae0c、rc driver bash-0afaad2f 均 job_kill。
- 产出全部 UNTRACKED：docs/laiyipao/recon/2026-11-29-023-round121-a-visual-recon.md + docs/laiyipao/audits/round121-a-visual/（data 5 文件 + 39 截图）。零真值（占位符 r121-qa-placeholder-token + 回环 127.0.0.1:5201 属允许形状）。

## 10. 教训

① uni-app H5 会自动补 document.title 与输入属性，源码 grep 零命中不能直接判缺陷，必须真浏览器核实编译后 DOM。② 同仓双端不一致（admin 全覆盖 aria-live、miniapp 全裸）是强对照信号，优先于「源码零命中」的伪缺陷。③ 权威逐字点名某 class（.result-count）+ 属性（aria-live=polite）时，修复目标唯一、条件③易成立。④ agent-browser driver 在 DONE 写入后守护卡死须 job_kill，日志截图在 kill 前已落盘。⑤ 文件读写一律走 OPS，shell 仅启动 server / 只读哈希 / git 检查；一次 ops_load_sdk 最多 5 名。
