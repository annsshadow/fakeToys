# ROUND118 聚焦侦察报告：R14 对比弹层 dialog 语义遗漏

## 0. 任务与裁定

命题：R14 §C.3「当前 vs 推荐 · 确认替换」对比弹层复用 r7-compare-mask class。skills.vue 与 equipment.vue 两页已由 R112 补齐完整 dialog 闭环；battles.vue 与 reactions.vue 两页仍是裸 view（仅 v-if="r14CompareOpen" class="r7-compare-mask" @click="r14CompareOpen = false"），无 dialog 语义、无 ESC 关闭、无 Tab 陷阱、无焦点移入归还。

基线 HEAD=112852e91da7b0ed75a6a91b2c4c4c36669ce2db（全程未改 tracked）。

裁定：四条件全中，判立候选 1 项——R14 对比弹层在 battles.vue:331 与 reactions.vue:260 两页缺 dialog 语义 + ESC + Tab 陷阱 + 焦点管理。这是对 R112 遗漏两页的同 class 补漏，非重复立轮（详见 §4）。

## 1. 候选精确改点（照 R112 六处/页口径，两页对称）

对象：battles.vue（模板 :331 起 / setup r14OpenCompare :785-790）、reactions.vue（模板 :260 起 / setup r14OpenCompare :587-593）。

静态缺口（与真浏览器一致）：
- 外层 view v-if="r14CompareOpen" class="r7-compare-mask" @click="r14CompareOpen = false" 无 role="dialog"、无 aria-modal、无 aria-label、无 @keydown.esc、无 @keydown.tab 陷阱、无 ref。
- r14OpenCompare() 只置 r14CompareOpen.value = true，不记录触发源、不 nextTick 移入焦点。
- 关闭为内联 r14CompareOpen = false（battles :346/:347，reactions :275/:276，含遮罩点击），无 focus 归还，无统一 close 函数。
- 弹层内按钮已有 role=button/tabindex/@keydown.enter，但遮罩容器本身无语义。

建议改法（两页各六处）：
1. 外层 mask 补 role="dialog" aria-modal="true" aria-label="当前 vs 推荐·确认替换"、ref="r14CompareRef"、@keydown.esc="closeR14Compare"、@keydown.tab="trapR14CompareTab"。
2. setup 增 r14CompareRef / r14TriggerEl 两 ref(null)。
3. r14OpenCompare 记 document.activeElement 到 r14TriggerEl + nextTick + focus r14CompareRef.value。
4. 新增 closeR14Compare()：关弹层 + focus 归还 r14TriggerEl.value。
5. 三处内联 r14CompareOpen = false 统一改调 closeR14Compare。
6. 新增 trapR14CompareTab 复刻 R103 trapTimelineTab（首尾循环）。
7. 新增 r14CompareKeyboard.contract.test.ts RED（不变量锁两步确认/写失败保留原配置+请重试/令牌三锚点/R112+R73+R103 不动/零 --r118-）。

焦点边界（沿用队长 R112 裁定）：CTA 为 UNI-TEXT，H5 focus() 不生效；移入优先 focus 弹层根 view（UNI-VIEW，真浏览器可坐实）；归还目标 CTA 若落 BODY，按 R103 先例由契约静态守源码，QA 如实披露不冒充真浏览器 PASS。

## 2. 权威口径（唯一真源，无反向权威）

2026-11-22-001-ai-visual-system.md:120 面板仍需焦点陷阱 + Esc + 焦点归还（§9.6）；:825 Esc 关闭、点击遮罩关闭；:830 焦点陷阱（Tab 不逃出面板）；:831 role="dialog" + aria-modal="true"，打开时焦点移入、关闭时归还触发元素；:929 命令面板为模态对话框时必须焦点陷阱 + Esc 关闭 + 焦点归还。

同仓正面范式：equipment.vue:226 与 skills.vue:264（R112 已补齐完整闭环），r112R7CompareKeyboard.contract.test.ts（18 it = 12 缺口 + 6 不变量）。全局排查未发现允许裸 view 对比弹层的反向权威。

## 3. 真浏览器坐实（agent-browser 0.41.1）

环境：H5 静态 dist server 127.0.0.1:5201（HTTP=200，dist 含 r7-compare-mask 新鲜构建）；后端 8080 未起，用 init-script r118-init.js 合成 advice-action-v1 权威 schema 响应（占位令牌 r118-qa-placeholder-token 零真值）；cygpath -w 转 init-script 原生路径、AGENT_BROWSER_SESSION 同 shell 链式、set viewport 在 open 前。

6 组合（battles / reactions × 390 / 768 / 1280）结果完全一致：
- battles 三视口：点开战报行后点 CTA「一键替换为 推荐焰击 →」，cmpExist=true、cmpRole=null、cmpAriaModal=null、cmpAriaLabel=null、cmpHasEscAttr=false、cmpHasTabAttr=false、cmpRef=null、title="当前 vs 推荐 · 确认替换"。
- reactions 三视口：点 CTA 后同上，cmpExist=true、cmpRole=null、cmpAriaModal=null、cmpHasEscAttr=false、cmpHasTabAttr=false、cmpRef=null。
- ESC 双路（document + mask）dispatch KeyboardEvent 后 maskAfterEscape=true（弹层不关），6 组合全中。
- activeTag=BODY（焦点未移入弹层），6 组合全中。
- cw === sw（零横溢）、isLogin=false、hrefOK=true（非错误页），6 组合全中。

数据路径已核实：battles onLoad(:472-475) → 展开行 @click(:186) → loadDetail(:837-852) → myBattleDetail → loadR14Advice(:775-783) → fetchAdviceAction({element,reaction,source:battle})，CTA :286 id=r14-advice-action-btn；reactions store.config?.reactions(:313) → r3FilteredReactions(:437-441) → v-for(:198) → r14AdviceOf(:575-577) → fetchAdviceAction({element,source:reactions})，CTA :240。响应经 normalizeAdviceAction（r14AdviceAction.ts:69-117）严格归一后 status=ready，弹层渲染。

## 4. 正面对照与不重复论证

正面对照（同 class、已闭环）：equipment.vue:226 的 R7 对比弹层，真浏览器同法探针 cmpRole="dialog"、cmpAriaModal="true"、cmpAriaLabel="当前 vs 推荐·确认替换"、cmpExist=true、isLogin=false（截图 r14-equipment-r7-positive.png）。证明同 class 的 mask 完全具备 dialog 语义能力，R14 两页是遗漏而非设计取舍。

与既有轮次不重复：
- R112 补的是 skills/equipment 两页的 R7 对比弹层（ref r7CompareOpen）；本轮是 battles/reactions 两页的 R14 对比弹层（ref r14CompareOpen、CTA id r14-advice-action-btn、端点 /me/advice/action）——同 class 但不同 ref、不同组件、不同页面、不同服务端 CTA，是 R112 遗漏的两页。
- R100/R102/R109 是裸 view CTA 三件套（role/tabindex/keydown），R73/R103 是 battle.vue 的图例/时间线弹层，均非本轮对象。

## 5. 四条件裁定表

① 真 Chromium 坐实：通过——6 组合一致缺 dialog 语义、ESC 不关、焦点未移入，正面对照同类弹层有完整语义。
② 权威口径一致且唯一：通过——AI_VISUAL_SYSTEM §1A.5/§5/§9.6 多处指定，同仓 R112 正面范式，无反向权威。
③ 修复目标一致唯一：通过——照 R112 六处/页同构，两页对称，唯一改点在 mask 开标签 + setup 四函数。
④ 可复现坐实：通过——静态源码 + 真浏览器双证据，init-script 合成数据走权威 schema。

## 6. 截图 sha256（8 张，均非登录页）

r14-battles-390.png = 3936b9c88c710140b0580ad6d73f2c2c1a8662b93550abad4b418af5bdd4901b
r14-battles-768.png = c9fc93c1487ed3fb5875535974dfb95e2a2e46a04bbf0863557e5920c5778f75
r14-battles-1280.png = 5ba495eb987d18133fffeaaa04c953fe97c832607fe930148b73d2ce0d5e5f57
r14-reactions-390.png = 09f183c78854715479852f36ece37aaf50b4c4991ecb9433b976ebb28cac198f
r14-reactions-768.png = babfcdf04947061a6494b41722223b9c13b499716f349c6b058316fedb69c951
r14-reactions-1280.png = 882184fa1ff7ea87ecbe438c49b7493f994b85f87ef1ba7db106788454490de9
r14-equipment-390.png = 8e0ccb9224e9de2031d29efbd07da8315f3ea94808f670e0e966f8494c85d088
r14-equipment-r7-positive.png = 09e0d8ed20b1a6d5e1ae72986874f066f115a2b527b2af2c8a26296c605ea6fd

亲读 r14-battles-390.png 与 r14-reactions-768.png：非登录页，弹层可见，标题「当前 vs 推荐 · 确认替换」、当前/推荐对比行、每波伤害预估、取消/确认替换按钮均清晰；视觉层级正常，缺陷在语义/键盘层。

## 7. 诚实边界

- 数据由 init-script 合成（advice-action-v1 权威 schema + 占位令牌），但弹层 DOM 结构来自真实 dist 构建，缺陷定位在 DOM 属性层，非合成产物。
- 焦点以 activeElement=BODY 作「未移入弹层」证据；Tab 陷阱未做真 Tab 序列，以 @keydown.tab 静态缺失 + ESC DOM 事件后弹层不关作决定性证据，不冒充完整真键盘 PASS。
- 正面对照 equipment 探针的 cmpHasEscAttr=false / cmpRef=null 是探针局限：Vue 编译后 @keydown.esc 不保留为 DOM 属性、ref 不落到 DOM 节点，R112 契约静态守源码，不能据此判定 R7 无 ESC；决定性对照是 cmpRole=dialog / aria-modal=true，R14 两页确实缺失。
- 权威 §5 命令面板标题标注 PC 专属，但 §1A.5:120 明确「面板仍需焦点陷阱 + Esc + 焦点归还」且 §9.6:929 为通用模态要求；R112 已就同类 R7 弹层在 H5 立轮，本轮口径一致。触屏 H5 是否适用完整 ESC/Tab 闭环仍请队长裁定；若否可降级为仅 dialog 语义 + 焦点移入归还。
- status=ready 依赖后端实发 advice-action-v1 响应；合成夹具按权威 schema 构造，未验证真实服务端当下是否返回 ready（不影响弹层结构层缺陷的判定）。

## 8. hygiene 与教训

HEAD=112852e91da7b0ed75a6a91b2c4c4c36669ce2db 全程未变；tracked diff=0；git diff --check RC0；业务 vue 零 --r118-；auth 五路径（laiyipao/deploy/.env/.local.keys/remote-config.env、laiyipao/server/.env）全 ABSENT 且无 pem/key；自启 job（静态 server bash-4c366b307a1d4f17、主 driver bash-49d03dc97d914f34、正面 driver bash-342c850b793c44d1）全回收；产出全 UNTRACKED；零真值（占位符 + 回环属允许形状）。

教训：①同 class 复用的弹层须逐页核查是否都已闭环，R112 只改 skills/equipment 漏了 battles/reactions；②agent-browser Vue 编译后 @keydown.* 与 ref 不落 DOM 属性，探针只能坐实 role/aria-modal 这类保留属性，键盘闭环须静态契约 + ESC DOM 事件双证；③driver 守护在 DONE 写入后仍卡死须 job_kill，日志截图 kill 前已落盘；④文件读写一律走 OPS，shell 仅用于 mkdir/只读哈希/curl 探测。
