# ROUND118 规范：R14 对比弹层键盘闭环契约

## 0. 立轮依据

聚焦侦察报告 docs/laiyipao/recon/2026-11-29-015-round118-r14-compare-dialog-recon.md（91 行，四条件全中）。同为 r7-compare-mask 弹层：skills.vue:264 / equipment.vue:226 已由 R112 补齐完整 dialog 闭环；battles.vue:331 / reactions.vue:260 仍是裸 view（仅 v-if="r14CompareOpen" class="r7-compare-mask" @click="r14CompareOpen = false"），无 role=dialog / aria-modal / aria-label / ref / @keydown.esc / @keydown.tab，打开不记录触发源不移入焦点，关闭三处内联无焦点归还。真 Chromium 6 组合（两页×390/768/1280）坐实缺全部语义、ESC 不关、focus 未移入（activeElement=BODY）、零横溢非登录页；equipment 正面对照 cmpRole=dialog / aria-modal=true。

## 1. 缺陷陈述

R14 §C.3「当前 vs 推荐 · 确认替换」两步确认弹层在 battles / reactions 两页只做视觉呈现与两步写入，未继承同 class 的 R7 弹层键盘/语义闭环：
- 遮罩开标签缺 role="dialog"、aria-modal="true"、aria-label="当前 vs 推荐·确认替换"、ref、@keydown.esc、@keydown.tab。
- r14OpenCompare 仅置 r14CompareOpen.value=true，不记录 document.activeElement、不 nextTick 移入焦点到弹层根 view。
- 关闭为内联 r14CompareOpen=false（遮罩/取消/完成），无 focus 归还、无统一 close 函数、无 Tab 陷阱。
权威唯一真源 docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:120 / :825 / :830 / :831 / :929 要求 dialog 语义 + aria-modal + Esc 关闭 + Tab 陷阱 + 焦点移入归还；同仓正面范式 R112（equipment/skills）、R103（trapTimelineTab）、R73（legendFocus）。无反向权威。队长裁定：§5「命令面板 PC 专属」不构成降级理由，§1A.5:120 + §9.6:929 为通用模态要求，采纳全量 dialog 闭环。

## 2. 修复目标（供实施轮，两页各六处）

对象：battles.vue（模板 mask 开标签 :331，三处内联关闭 :346/:347/:348，setup r14OpenCompare :785-790）、reactions.vue（模板 mask 开标签 :260，三处内联关闭 :275/:276/:277，setup r14OpenCompare :587-593）。两页结构对称。
1. mask 开标签补 role="dialog" aria-modal="true" aria-label="当前 vs 推荐·确认替换" ref="r14CompareRef" @keydown.esc="closeR14Compare" @keydown.tab="trapR14CompareTab"，保留 v-if；遮罩 @click 改调 closeR14Compare。
2. setup 增 r14CompareRef / r14TriggerEl 两个 ref(null)。
3. r14OpenCompare 记录 document.activeElement 到 r14TriggerEl + nextTick focus 弹层根 view（r14CompareRef.value）。
4. 新增 closeR14Compare()：r14CompareOpen.value=false 后 focus 归还 r14TriggerEl.value 并清引用。
5. 遮罩/取消/完成三元素内联 r14CompareOpen=false 统一改调 closeR14Compare（模板不留内联赋值）。
6. 新增 trapR14CompareTab(e) 复刻 R112 trapR7CompareTab（equipment.vue:542-578）：root.querySelectorAll('[tabindex="0"], [role="button"]') 首尾循环，shiftKey+active===first 或 !contains→last.focus()，否则 active===last 或 !contains→first.focus()。
7. 新增 r14CompareKeyboard.contract.test.ts 的 GREEN 实施（本轮先出 RED 契约，实施轮让业务 vue 满足之）。两步确认与写失败保留原配置+请重试不得改变。

## 3. 焦点边界（队长裁定）

- 触发 CTA 与弹层按钮均为 text（UNI-TEXT），H5 focus() 不生效（R103 已坐实）。
- 焦点移入优先 focus 弹层根 view（UNI-VIEW，真浏览器可坐实）——契约锁定 r14CompareRef.value。
- 焦点归还目标 CTA 是 text，若落 BODY，按 R103 先例由契约静态守源码 closeR14Compare 含 focus 归还调用；QA 须如实披露不冒充真浏览器 PASS。
- dialog 语义 / ESC 关闭 / Tab 陷阱属 DOM 层，必须真浏览器坐实，不以静态通过替代。

## 4. 契约结构（r118R14CompareKeyboard.contract.test.ts，18 it）

真实 fs.readFileSync 读 battles.vue / reactions.vue / tokens.css / r112R7CompareKeyboard.contract.test.ts / battle.vue / skills.vue / equipment.vue，禁止内嵌实现副本。tagBefore 按唯一 class 锚点（r7-compare-mask）定位开标签、blockAfter 按函数名括号配对取函数体，均不依赖行号。const BS=String.fromCharCode(92) 单次拼接正则反斜杠；所有箭头函数参数显式类型标注（vue-tsc TS7006 约束）。
- 12 缺口 it（两页各 6，改前必须失败）：G1 mask dialog+ref+esc+tab；G2 两 setup ref；G3 open 触发源记录+nextTick+focus 根 view；G4 close 存在且 focus 归还；G5 模板内联关闭统一改调；G6 trapR14CompareTab 存在。
- 6 不变量 it（改前全通过）：I1 两步确认（open 只预览、r14ConfirmApply 才写入）；I2 写入失败保留原配置 + 请重试；I3 令牌三锚点 tokens.css:14-16 + 零 --r118-；I4 R112 正面范式 / R73 / R103 闭环不动；I5 r14CompareOpen 的 v-if 与内层 @click.stop 保留；I6 数据端点/CTA 标识保留（r14-advice-action-btn / data-r14-source=battle|reactions）。

## 5. RED 验证口径

命令：cd laiyipao/miniapp && npx vitest run src/styles/r118R14CompareKeyboard.contract.test.ts --reporter=verbose（勿指定 vite.config.ts）。期望 exit 1、12 failed | 6 passed (18)，12 失败全为真实缺口，6 不变量全绿，无 PARSE_ERROR。逐字日志写 RED-raw.log，摘要写 2026-11-28-001-red-evidence.md。

## 6. 写域 hygiene

唯一写域：docs/laiyipao/specs/round118-r14-compare-keyboard/{SPEC.md,2026-11-28-001-red-evidence.md,RED-raw.log} + laiyipao/miniapp/src/styles/r118R14CompareKeyboard.contract.test.ts，全部 UNTRACKED。禁改业务 vue / .gitignore / 令牌 / 既有契约 / admin；零真值；HEAD 未变；自启 job 回收；库内不写真服务器地址或密钥。
