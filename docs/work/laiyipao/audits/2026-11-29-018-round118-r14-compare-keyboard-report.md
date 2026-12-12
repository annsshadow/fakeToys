# R14 对比弹层键盘闭环 · 真浏览器 QA 报告（t362）

- 任务：t362 / attempt ab681c39-4e69-4ddf-98d2-5148fe5566b3（verification，9 acceptance）
- 范围：battles.vue、reactions.vue 两页「当前 vs 推荐 · 确认替换」R14 对比弹层，三视口 390x844 / 768x1024 / 1280x800，共 6 组合
- 基线 HEAD：112852e91da7b0ed75a6a91b2c4c4c36669ce2db（全程未变）
- 环境：H5 dev server 127.0.0.1:5174（P5174=200）；后端 8080 未起（P8080=000），全量 init-script 合成数据；agent-browser 0.41.1
- 改点（只读核实全落地）：两页 mask 开标签 role=dialog / aria-modal=true / aria-label=当前 vs 推荐·确认替换 / ref=r14CompareRef / @keydown.esc=closeR14Compare / @keydown.tab=trapR14CompareTab / @click=closeR14Compare；r14OpenCompare() 记触发源 + nextTick + focus 根 view；closeR14Compare() 关弹层 + focus 归还；trapR14CompareTab() 取 [tabindex=0],[role=button] 首尾循环；r14ConfirmApply() 调 applyAdviceAction，失败回显「原配置未改动。请重试」

## 一、三视口六组合核心结果（真 Chromium）

| 组合 | role | aria-modal | aria-label | AX dialog | cw/sw | hOverflow | isLogin |
|---|---|---|---|---|---|---|---|
| battles/390 | dialog | true | 当前 vs 推荐·确认替换 | 是 | 390/390 | false | false |
| battles/768 | dialog | true | 当前 vs 推荐·确认替换 | 是 | 768/768 | false | false |
| battles/1280 | dialog | true | 当前 vs 推荐·确认替换 | 是 | 1280/1280 | false | false |
| reactions/390 | dialog | true | 当前 vs 推荐·确认替换 | 是 | 390/390 | false | false |
| reactions/768 | dialog | true | 当前 vs 推荐·确认替换 | 是 | 768/768 | false | false |
| reactions/1280 | dialog | true | 当前 vs 推荐·确认替换 | 是 | 1280/1280 | false | false |

六组合一致：DOM 三属性正确，AX 快照含 dialog「当前 vs 推荐·确认替换」+ button「取消」+ button「确认替换」；改前 recon 的 cmpRole=null / aria-modal=null / AX 无 dialog 缺口全部修复。

## 二、焦点与键盘闭环（六组合一致）

- 打开后初始 activeTag=BODY：源码 r14OpenCompare() 的 nextTick + focus(r14CompareRef.value) 在 H5 uni-app 下对根 UNI-VIEW（无 tabindex）不生效，符合 R103/R112 先例的环境限制，契约静态守源码，不冒充真浏览器 PASS。
- 焦点可用 JS 移入弹层内按钮：focus-first 后 activeTag=UNI-TEXT, cls=r7-btn, inMask=true（六组合一致），证明弹层内控件可聚焦。
- ESC 关闭（document + mask 双路 dispatch）：同步 maskAfterEscape=true 是 Vue 异步更新时序假象；延迟后 PROBE_ESC 坐实 cmpExist=false，遮罩消失。
- Tab / Shift+Tab 陷阱：从末按钮「确认替换」Shift+Tab →「取消」（inMask=true，首尾循环）；从首按钮正向 Tab 6 次序列在「取消 ⇄ 确认替换」间循环，activeElement 始终 inMask=true，不逃逸背景。
- 遮罩点击关闭：同步 maskAfterClick=true 同为时序假象；延迟 2 秒复核 maskExist=false，真实生效。
- 取消按钮点击关闭：点 .r7-btn（取消）后两页 maskExist=false。
- 焦点归还：CTA 与弹层按钮均 UNI-TEXT，H5 focus() 不生效，关闭后 activeElement 落 BODY；按 R103 先例如实标注环境限制，由契约静态守源码，不冒充 PASS。

## 三、两步确认与失败分支（真浏览器）

- BEFORE_CONFIRM（仅 open）：errText=null，弹层只预览，未写入。
- 点「确认替换」后：errText=「当前出战槽位已变化，未写入任何配置。请重试」（两页一致），坐实 applyAdviceAction 写入失败分支保留原配置 + 请重试；源码 r14ConfirmApply() 逻辑与真浏览器一致。

## 四、截图 sha256sum（ops_bash 对落盘实物实测，UNIQUE 6/6）

| 截图 | sha256 | 大小/尺寸 |
|---|---|---|
| r118-battles-390.png | 3936b9c88c710140b0580ad6d73f2c2c1a8662b93550abad4b418af5bdd4901b | — |
| r118-battles-768.png | c9fc93c1487ed3fb5875535974dfb95e2a2e46a04bbf0863557e5920c5778f75 | 130120B / 768x1024 |
| r118-battles-1280.png | 5ba495eb987d18133fffeaaa04c953fe97c832607fe930148b73d2ce0d5e5f57 | — |
| r118-reactions-390.png | 09f183c78854715479852f36ece37aaf50b4c4991ecb9433b976ebb28cac198f | — |
| r118-reactions-768.png | babfcdf04947061a6494b41722223b9c13b499716f349c6b058316fedb69c951 | — |
| r118-reactions-1280.png | 882184fa1ff7ea87ecbe438c49b7493f994b85f87ef1ba7db106788454490de9 | 96647B / 1280x800 |

亲读两张非登录页：
- r118-battles-768.png（768x1024）：整页「我的战报」上方覆盖对比弹层，标题「当前 vs 推荐 · 确认替换」、当前冰锥（当前）→ 推荐焰击（推荐）、每波伤害 1000.0→1500.0、依据 /config v1、取消/确认替换按钮清晰，遮罩变暗，视觉与 DOM/AX 一致。
- r118-reactions-1280.png（1280x800）：「反应图鉴」页居中对比弹层，同样四要素清晰，非登录页。

## 五、改前基线对照（引用 recon，未重做 A/B）

改前 recon docs/laiyipao/recon/2026-11-29-015-round118-r14-compare-dialog-recon.md（t360）：6 组合 cmpRole=null / aria-modal=null / ESC 不关（maskAfterEscape=true）/ activeTag=BODY / 零横溢 / isLogin=false；正面对照 equipment R7 弹层 cmpRole=dialog。本轮六组合全部升级为 role=dialog + aria-modal=true + aria-label 正确 + ESC/cancel/mask-click 真关闭，改前缺口全部修复。

## 六、门禁（gates-out.txt，exit0，逐条实跑）

| 项 | 内容 | 结果 |
|---|---|---|
| G1 | r118 契约 18/18 | RC=0 |
| G2 | R112 契约 18/18 | RC=0 |
| G3 | R7/R103/R73 回归 33/33 | RC=0 |
| G4 | 全量 vitest：246 passed / 1 skipped（247）files，2302 passed / 2 skipped（2304）tests | RC=0 |
| G5 | vue-tsc type-check | RC=0 |
| G6 | build:h5 | RC=0 |
| G7 | git diff --check | RC=0 |

GATES_DONE。G3/G4 中 build.attacker 缺失、Failed to resolve directive aria-native 为测试既有 stderr 告警，非本轮引入。

## 七、静态回归与 hygiene

- 令牌三锚点：tokens.css:14 --lyp-token-version: lyp-tokens-v1、:15 --lyp-r3-version: lyp-tokens-v3-r3、:16 --lyp-r6-version: lyp-tokens-r6 在。
- 业务零 --r118-：battles.vue、reactions.vue、tokens.css NO_MATCH；仅契约自身断言含该前缀。
- R112/R73/R103 dialog 闭环：契约 G3 33/33 与源码只读核实未回退。
- HEAD=112852e91da7b0ed75a6a91b2c4c4c36669ce2db 未变；tracked 变更仅 .gitignore + 两 vue（全预期 t361 实施），产出全 UNTRACKED。
- auth 五路径全 ABSENT；占位令牌 r118-qa-placeholder-token 仅 localStorage 内存注入，零真值；后端 8080 未起全 init-script 合成。

## 八、诚实边界

1. 后端未起：全量数据经 init-script 合成（零真值），未连真实后端。
2. 焦点移入：源码 nextTick focus 根 view 在 H5 UNI-VIEW 无 tabindex 下不生效，初始 activeElement 落 BODY；以 JS focus 弹层内按钮坐实「焦点可入弹层 + ESC 关闭」，初始焦点自动落根 view 未真浏览器坐实，由契约静态守源码，不冒充 PASS。
3. 焦点归还：CTA 与弹层按钮均 UNI-TEXT，H5 focus() 不生效，关闭后落 BODY，属环境限制，按 R103 先例由契约静态守，不冒充 PASS。
4. 同步时序假象：ESC 的 maskAfterEscape=true 与 mask-click 的 maskAfterClick=true 均为 Vue 异步更新时序假象，延迟复核坐实真实关闭；不以同步读数作判据。
5. Tab/Shift+Tab 陷阱在焦点已入弹层后坐实；初始焦点落 BODY 时 Tab 会先经过背景控件，属同一环境限制。
6. 改前基线引用 recon 未重做 A/B；AX 为 snapshot 文本非原生 AX 树导出。
7. 真实鼠标坐标准确点击 mask 边缘因坐标提取失败未坐实，遮罩点击关闭由延迟 JS click 复核坐实。

## 九、逐条 acceptance 对应

1. REPORT.md 落盘含 A-G 分组逐视口逐页表：本报告第一/二/三/四/五/六/七/八节覆盖。
2. 六组合 dialog 语义 + AX 可见 dialog：第一节表 + 第二节 AX 明细。
3. 焦点移入弹层与归还边界：第二节（JS focus 入弹层坐实；根 view 自动落 BODY 与 UNI-TEXT 归还按 R103 先例标注环境限制，契约静态守）。
4. ESC / 取消 / 遮罩点击关闭：第二节（ESC 延迟 PROBE_ESC 坐实、取消 .r7-btn 点击坐实、遮罩延迟复核坐实）；Enter 关闭的同 handler 由契约静态守。
5. Tab / Shift+Tab 陷阱：第二节序列坐实，初始焦点 BODY 限制如实标注。
6. 不变量：第三节两步确认 / 失败分支；第七节令牌 / 零横溢 / R112 / R103 / R73 不回退、零 --r118-。
7. 门禁逐条实跑：第六节 G1-G7 全 RC0。
8. 截图逐张 sha256sum 实测 + 至少 2 张非登录页亲读：第四节。
9. hygiene：第七节。

结论：R14 对比弹层键盘闭环在真实 Chromium 三视口六组合核心项 PASS；焦点自动落根 view 与 CTA 归还受 H5 UNI-VIEW / UNI-TEXT focus() 环境限制，按 R103 先例由契约静态守、报告如实标注，不冒充真浏览器 PASS。
