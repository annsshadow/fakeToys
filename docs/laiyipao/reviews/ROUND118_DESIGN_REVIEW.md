# R118 独立终审报告 · R14 对比弹层键盘闭环

- 任务：t363（kind=review round1，reviewedTask=t361 实施）
- 审阅人：same-route-reviewer（独立终审）
- 基线 HEAD：112852e91da7b0ed75a6a91b2c4c4c36669ce2db（全程未变）
- 裁定：**verdict=pass**，六维全绿，无 blocker/high/medium，同意按分批计划发布第六批。

## 一、RED→GREEN 真实性与契约质量

- RED-raw.log 逐字：`Tests 12 failed | 6 passed (18)`、`Test Files 1 failed (1)`、Start at 02:07:51、Duration 290ms、无 `PARSE_ERROR`。两次 RED（02:06:43 / 02:07:04）均 `VITEST_RC=1`，结果一致。
- 12 处 RED 失败全部为真实缺口：battles G1（mask 开标签缺 role=dialog）、G2（r14CompareRef 未 ref）、G3（open 无 document.activeElement）、G4（closeR14Compare 不存在）、G5（遮罩/取消/完成 0 处引用 closeR14Compare）、G6（trap 不存在）；reactions 同构，G5 实测 5 处 r14CompareOpen=false 残留。6 条不变量 I1-I6 在 RED 期即绿，非假红。
- 契约 `laiyipao/miniapp/src/styles/r118R14CompareKeyboard.contract.test.ts`（184 行 / 18 it）以 `fs.readFileSync` 真读源码，tagBefore 按唯一 class 锚点、blockAfter 按括号配对取函数体，不依赖行号，无内嵌实现副本，非死变量守卫。
- 终审独立复跑 GREEN：`npx vitest run src/styles/r118R14CompareKeyboard.contract.test.ts --reporter=verbose` → `Test Files 1 passed (1)`、`Tests 18 passed (18)`、Start at 02:42:11、Duration 239ms、`PIPE_RC=0`。

## 二、diff 精确性

- `git diff --numstat`：`.gitignore` 4+/0，`battles.vue` 34+/4-，`reactions.vue` 34+/4-，共 3 files / 72 insertions / 8 deletions。业务两页各 34+/4-。
- 逐行核对两页各 6 处改点与 SPEC §2 逐字吻合：① mask 开标签补 `role=dialog aria-modal=true aria-label=当前 vs 推荐·确认替换 ref=r14CompareRef @keydown.esc=closeR14Compare @keydown.tab=trapR14CompareTab`、`@click` 改 `closeR14Compare`；② setup 增 `r14CompareRef`/`r14TriggerEl` 两 ref(null)；③ open 记 `document.activeElement` 并 `nextTick` focus 根 view；④ 新增 `closeR14Compare()` 关弹层后 focus 归还触发源并清引用；⑤ 三处内联 `r14CompareOpen=false` 统一改调 `closeR14Compare`；⑥ 新增 `trapR14CompareTab` 复刻 R112 equipment.vue 首尾循环。两个新 ref 在 open/close/trap 均被引用，无死变量；零越界写域（未改既有业务语义/契约/令牌/admin）。
- `git diff --check` RC0。

## 三、QA 充分性与截图独立复核

- QA REPORT.md（100 行 / verification PASS）三视口 390/768/1280 × battles/reactions 六组合一致：`role=dialog`、`aria-modal=true`、aria-label 正确、AX 含 dialog 与取消/确认替换按钮、`cw=sw` 零横溢、`isLogin=false`。
- 6 图 SHA-256 独立重算与 QA 报告逐字一致，**MATCH 6/6、UNIQUE 6/6**（表见第六节）。
- 终审刻意选取异于 QA 的两张亲读：`r118-battles-1280`（我的战报页覆盖弹层）与 `r118-reactions-768`（反应图鉴页居中弹层）。均真实渲染、非空壳非登录页：标题「当前 vs 推荐 · 确认替换」、当前冰锥（当前）→推荐焰击（推荐）、每波伤害 1000.0→1500.0、依据 /config v1、取消 + 确认替换按钮、遮罩变暗。
- 焦点键盘边界：JS focus 入弹层按钮后 `activeTag=UNI-TEXT inMask=true`；ESC/取消/遮罩关闭由延迟复核坐实 `maskExist=false`；Tab/Shift+Tab 焦点入弹层后首尾循环不逃逸；两步确认 BEFORE_CONFIRM 只预览、确认后写失败保留原配置并提示请重试。

## 四、关键边界与不变量

- 焦点边界按队长 R112/R103 既有裁定处理：CTA 与弹层按钮为 UNI-TEXT，H5 `focus()` 不生效；焦点移入目标为 UNI-VIEW，自动落 BODY、关闭归还落 BODY 均属 H5 环境限制。QA 如实披露、按 R103 先例由契约静态守源码，不冒充真浏览器 PASS。终审**不据此判 blocker/high/medium**。
- I1 两步确认（open 仅预览、`r14ConfirmApply` 才写 applyAdviceAction）、I2 写失败保留原配置 + 重试、I5 mask v-if 与内层 @click.stop 保留、I6 CTA id `r14-advice-action-btn` 与 `data-r14-source=battle|reactions` 保留——独立复跑全绿。
- I4 R112 正面范式、R73 图例、R103 时间线闭环不回退（独立重跑 R112 18/18、R7/R103/R73 23/23 全 RC0）。

## 五、独立门禁复跑（全部 RC0）

| 门禁 | 命令 | 结果 | RC |
| --- | --- | --- | --- |
| G1 r118 契约 | npx vitest run r118R14CompareKeyboard.contract.test.ts | 18 passed (18) | 0 |
| G2 R112 契约 | npx vitest run r112R7CompareKeyboard.contract.test.ts | 18 passed (18) | 0 |
| G3 R7/R103/R73 回归 | npx vitest run r7/r103/r73 | 23 passed (23) | 0 |
| G4 全量测试 | npm test -- --reporter=dot | 246 passed | 1 skipped files / 2302 passed | 2 skipped tests | 0 |
| G5 type-check:test | tsc --noEmit -p tsconfig.vitest.json | 通过 | 0 |
| G6 type-check | vue-tsc --noEmit -p tsconfig.json | 通过 | 0 |
| G7 build:h5 | uni build | DONE Build complete | 0 |
| G8 diff-check | git diff --check | 无输出 | 0 |

## 六、6 图 SHA-256（独立重算，与 QA 逐字一致）

| 截图 | SHA-256 | 字节 |
| --- | --- | --- |
| r118-battles-390.png | 3936b9c88c710140b0580ad6d73f2c2c1a8662b93550abad4b418af5bdd4901b | 64814 |
| r118-battles-768.png | c9fc93c1487ed3fb5875535974dfb95e2a2e46a04bbf0863557e5920c5778f75 | 130120 |
| r118-battles-1280.png | 5ba495eb987d18133fffeaaa04c953fe97c832607fe930148b73d2ce0d5e5f57 | 87147 |
| r118-reactions-390.png | 09f183c78854715479852f36ece37aaf50b4c4991ecb9433b976ebb28cac198f | 79090 |
| r118-reactions-768.png | babfcdf04947061a6494b41722223b9c13b499716f349c6b058316fedb69c951 | 101586 |
| r118-reactions-1280.png | 882184fa1ff7ea87ecbe438c49b7493f994b85f87ef1ba7db106788454490de9 | 96647 |

## 七、不变量卫生

- tokens.css 三锚点在：`:14 --lyp-token-version: lyp-tokens-v1`、`:15 --lyp-r3-version: lyp-tokens-v3-r3`、`:16 --lyp-r6-version: lyp-tokens-r6`。
- `ops_grep --r118-` 于 laiyipao/miniapp/src（**/*.vue、**/*.css）命中为空，零残留；HEAD 全程未变；auth 五路径（deploy/.env、.local.keys、remote-config.env、server/.env）与 pem/key 全 ABSENT；报告为 UNTRACKED，零真值入库。

## 八、低风险项（如实记录，不阻断发布）

- L1 后端未起：全量数据经 init-script 合成（零真值），未连真实后端。
- L2 焦点移入：nextTick focus 根 view 在 H5 UNI-VIEW 无 tabindex 不生效，初始落 BODY；契约静态守源码。
- L3 焦点归还：CTA 为 UNI-TEXT，H5 focus() 不生效，关闭后落 BODY，属环境限制。
- L4 同步时序假象：maskAfterEscape/maskAfterClick 的 true 为 Vue 异步更新假象，以延迟复核坐实真实关闭。
- L5 Tab 初始落 BODY 时先经过背景控件，属同一环境限制（焦点入弹层后陷阱成立）。
- L6 改前基线引用 recon 未重做 A/B；AX 为 snapshot 文本非原生 AX 树导出。
- L7 真实鼠标坐标准确点击遮罩边缘因坐标提取失败未坐实，以延迟 JS click 复核。
- L8 规范轮契约曾存在 indexOf→lastIndexOf 缺陷致 battles G1/G5 假失败，队长已就地修复并追加 evidence_note 保留历史；实现版本完整保留，终审按修复后契约复跑。
- L9 全量 2 skipped；.gitignore 的 LF→CRLF 改写 warning（Git 行尾提示，非内容问题）。

## 九、裁定

R118 R14 对比弹层键盘闭环在真实 Chromium 三视口六组合核心项 PASS，六维审阅全绿，无 blocker/high/medium。上述 9 条 low 为诚实边界与环境限制，不构成阻断。**verdict=pass，同意按分批计划发布第六批。**
