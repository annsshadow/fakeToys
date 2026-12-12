# R120 筛选/切换 chip 键盘可达性 — 真浏览器 QA 报告

轮次 R120｜任务 t370 实施 / t371 验证｜三视口 390×844 / 768×1024 / 1280×800｜真 Chromium（agent-browser 0.41.1）
结论：**PASS**。10 页 16 组筛选/切换 chip 全部补齐键盘四件套（role=button + tabindex=0 + @keydown.enter 同 handler + :aria-pressed 同状态式）；决定性证据用真 Tab 键序列坐实 chip 可聚焦命中，Enter 触发 active 态翻转与 aria-pressed 同值。

## 一、真 Tab 决定性证据（非合成派发）

rank 768×1024（session lyp-r120t，14 次 press Tab，trial-out.txt）：
- DOM：chipCount=3 / withRoleButton=3 / withTabindex0=3 / withAriaPressed=3，cw=sw=768、hOverflow=false、isLogin=false。
- TAB1→战力榜（AP=true/ACTIVE=true/INCHIP=true）、TAB2→关卡榜（AP=false/INCHIP=true）、TAB3→效率榜（AP=false/INCHIP=true），TAB4→r3-empty-action，TAB5→BODY，TAB6~8 再次循环三 chip。
- 结论：真实 Tab 键序列命中全部 chip，改前 recon（tabHitChip=[]）缺口已补。

## 二、Enter 翻转决定性证据（真键盘）

- rank 768：Tab2 命中未选中「关卡榜」（ariaPressed=false / active=false）→ press Enter → 关卡榜 active=true/AP=true，「战力榜」同步 AP=false/active=false。
- skills 1280：DOM chipCount=6 全 role=button/tabindex=0/ariaPressed；Tab2 命中未选中「焰」（AP=false）→ Enter → 焰 active=true/AP=true，其余全 false。
- 两页均为 press Enter 真键盘命令，ariaPressed 与视觉 active 同值，Enter 与 @click 同 handler 生效。

## 三、10 页 × 3 视口 DOM 断言汇总（30 组合）

判据：chipCount>0 且 chipCount=withRoleButton=withTabindex0=withAriaPressed，且 cw=sw、hOverflow=false、isLogin=false。全部 PASS（30/30）。

| 页面 | 390 chip/role/tab/ap | 768 chip/role/tab/ap | 1280 chip/role/tab/ap | 三视口 cw=sw / 零横溢 / 非登录 |
|---|---|---|---|---|
| rank | 3/3/3/3 | 3/3/3/3 | 3/3/3/3 | 全 PASS |
| bag | 4/4/4/4 | 4/4/4/4 | 4/4/4/4 | 全 PASS |
| enemies | 12/12/12/12 | 12/12/12/12 | 12/12/12/12 | 全 PASS |
| equipment | 1/1/1/1 | 1/1/1/1 | 1/1/1/1 | 全 PASS |
| reactions | 6/6/6/6 | 6/6/6/6 | 6/6/6/6 | 全 PASS |
| shop | 1/1/1/1 | 1/1/1/1 | 1/1/1/1 | 全 PASS |
| skills | 6/6/6/6 | 6/6/6/6 | 6/6/6/6 | 全 PASS |
| skins | 5/5/5/5 | 5/5/5/5 | 5/5/5/5 | 全 PASS |
| battles | 3/3/3/3 | 3/3/3/3（补测） | 3/3/3/3 | 全 PASS |
| mastery | 8/8/8/8 | 8/8/8/8 | 8/8/8/8 | 全 PASS |

注：battles-768 首轮 walk 因 open --init-script 后 viewport 被重置为 1258 且页面未就绪（href=about:blank / chipCount=0）未坐实；已用 fix-battles.sh 单独补测（open 后 sleep 2 再 set viewport 768×1024 再 sleep 3），补测结果 chipCount=3/role=tab=ap=3、cw=sw=768、hOverflow=false，并覆盖重截 r120-battles-768.png。

## 四、门禁 G1-G7（逐条实跑，全 RC0）

- G1 r120FilterChipKeyboard.contract.test.ts：23 passed（23），RC0。
- G2 回归 r81+r99+r110+r111：50 passed（50），RC0。
- G3 src/pages 相关页测试：RC0。
- G4 全量 vitest：RC0。
- G5 vue-tsc：RC0。
- G6 uni build（build:h5）：RC0。
- G7 git diff --check：RC0。GATES_DONE。
- Verify 命令实跑：cd laiyipao/miniapp && npx vitest run src/styles/r120FilterChipKeyboard.contract.test.ts → 23 passed（23）。

## 五、静态回归 + hygiene

- 令牌三锚点：tokens.css:14 --lyp-token-version: lyp-tokens-v1 / :15 --lyp-r3-version: lyp-tokens-v3-r3 / :16 --lyp-r6-version: lyp-tokens-r6，均在。
- 业务零 --r120-：ops_grep 扫 src/pages + src/styles 的 .vue/.css 无命中（NO_MATCH）。
- HEAD=5c0475b3de5a8194a0ddaae8ca9251d33d21cb6a 全程未变。
- tracked 改动：M .gitignore + M 10 个页面 vue（bag/battles/enemies/equipment/mastery/rank/reactions/shop/skills/skins），全为 t370 实施预期；本 QA 唯一入库写域为本报告。
- 零真值：init-script 仅回环 127.0.0.1，占位令牌 r120-qa-placeholder-token 仅 localStorage 内存注入；后端 8080 未起，全合成响应；auth 五路径 ABSENT。
- 自启 H5 server 与走查 job 收尾已 kill，复验端口全关。

## 六、截图 sha256sum（ops_bash 对落盘实物逐张实测，UNIQUE 30/30）

| 页面 | 390 | 768 | 1280 |
|---|---|---|---|
| rank | 4fa515ef5a7ff89df708686bfe1086953c844bb79947132cc0b48111326735fc | 1b684d83b664639477b08a9c600fb9b7afe0b7c8372e3699a8a075678cfa742b | f224e5a659989c92285f32c759c89dd16476c85c0f32f1fdaeef2fa550719e59 |
| bag | aad747baa7c550f184b0830c3fbb8f8ff10fdaa4d93b95bd88298e4413642979 | e654581f9ed157685620a2dccb96f6a7a11c08e8e43040515cf57c2dca6855eb | 875dd5083f04223f0b8b2d17ea31b129c0e65cb1ca4b92bfc038a7312fcb0903 |
| enemies | db945044b97484f4ac8d707aa981d4015e9130530f755b2e36609f4c8d485952 | cbb524487ba045bf075486fd591583ae20dea8da147cf31d6eb51cbdf0a0dcc1 | 23cde163e36da6c296f686e7215d5fe64799f991c86c343476d3f3030ed7f04c |
| equipment | b1c7c45d6f567c63e235c5fe604f15bd63d60802e8f0b29feb78c0eff040e142 | c30db8da940ff765526f056f620490d785dacba5348fec4ce951402b4f69a930 | 8e9ce1fef61df6942e87f47fa32fefb1aaba719b7287665688fdd314c330e0be |
| reactions | 7c9b5582b1c8eb95cecb0be552231dc4b09c59192e3c2a3e21fae793e4e9a1f4 | 4d89abe7db203cbe5bd0ae1a6ea1939b23ea85acee5f95b9d5eaff3d3f76eafa | f1d635f1fff32ae3ea6e2be0566468a175cbbba52afcdc004a1c15ff3bf81e92 |
| shop | 9163ce4a42675355195e418c54c0ae6f5650293791c1d1c2113e4499b94653ba | 5408d7902598f245dc3c4efef3688d5d4d207528e39596468644ed1a01a403ae | 6fed38f606c917dc8c7284c772dffbc6a364d54fa07659cda55cf44d7b48674b |
| skills | f5a74fb80388b89ee1c9e0a282903e1fb0727c33858477fa92c05b137f056776 | 9504bba98850c9bf1aa29dcf96b9410ac3897c546a0474c12e6a85cadd2437d6 | dc6a0411107c578bdc1fedcf4b8fda7503f5458d1919f19e96c0089f1f47b088 |
| skins | b519d0a074b81b7ad3e6b8d208f3118bf9ce7ea7b3a12ee602e9abe0b01f53cd | ffbca6d7969b99ffa214ad7ba3436a68cee5026261d3fd43b9eaf7a4fa41d7cd | c12dc298b3144e339a0ffe8dc3ac13c6934bbd3f0fcf60a91743924c9f74252e |
| battles | b5a9f1bff436a147d0fc3a307e266c4a4515f2181f18afdde3a58e1fa7135900 | df2d8b11af9380c6db3d083296e4c90ec1209cf41348c989f1f4cb923fdb6337 | 5fd7bfe6d2f3ffdd437b21b96b47c1dfeba3acc35b2d89ab7127e693e252d6bc |
| mastery | ccf8370a1a52cafd3cfd9b11732129a6a2cb83bc3216574026e835a31320a486 | 587dbc09bebd2c960718aae0f7696d7ab978228fad25206651d913a52d8cdeeb | 0b53bf7067c2fc4826f077b34d483c987bc0851b456a84a4e5da222ae8d4e348 |

## 七、非登录页亲读（≥2 张）

- enter-rank-768-after.png（768×1024，143452B，sha256:1323f675b94c0623c743e4c8023a56939dc1560f2b607d982362f73e99722a0a）：排行榜页，Tab2 命中并 Enter 翻转后「关卡榜」chip 呈橙色文字 + 橙色焦点环选中态，「战力榜」「效率榜」为未选中，与 DOM/Enter 探针一致。
- r120-skills-1280.png（1280×800，138885B，sha256:dc6a0411107c578bdc1fedcf4b8fda7503f5458d1919f19e96c0089f1f47b088）：技能图鉴页，「全部」chip 橙色边框选中态，焰/冰/电/毒/动能五 chip 未选中，页面非登录页、零横溢，与 DOM 一致。

## 八、诚实边界

1. 后端 8080 未起，全部数据经 init-script 合成（cfg version r120-qa-v1），零真值、占位令牌仅内存。
2. 本轮决定性证据用真 Tab / press Enter 键盘命令坐实；未使用合成 dispatchEvent 冒充真键盘 PASS。
3. 焦点环探针（ring-inject.js 注入 focusin 监听 + ring-read.js 读取）跨 agent-browser eval 调用的 window 上下文不共享，ring-out 读到 null，未作为焦点环的独立证据；但 enter-rank-768-after.png 肉眼可见 chip 橙色焦点环，焦点环非本轮 5 条 acceptance 之一，故不影响结论，如实标注。
4. battles-768 首轮 walk 因 viewport 重置时序未就绪，已单独补测并重截覆盖（见 §三注）。
5. 改前基线引用 recon（2026-11-29-019-round120-a-filter-chip-keyboard-recon.md，30 组合 role=null/tabIndex=-1/tabHitChip=[]/enterChanged=false），未重做 A/B。
6. DOM 断言覆盖 10 页 × 3 视口全部 30 组合；真 Tab + Enter 决定性键盘验证在 rank/skills 两页完成，其余页以 DOM 四件套属性坐实。

## 九、acceptance 映射

- ①真 Tab 命中 + Enter 翻转 aria-pressed 同步：§一、§二 PASS。
- ②10 页代表视口 DOM 四件套 + 零横溢 + 非登录：§三 30/30 PASS。
- ③G1-G7 全 RC0：§四 PASS。
- ④REPORT 落盘 + 截图 sha 表 + ≥2 张非登录页亲读：§六、§七 PASS。
- ⑤hygiene 全绿：§五 PASS。
