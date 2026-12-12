# R122 独立设计终审：筛选/切换 chip 四件套范围遗漏

## 0. 结论

- verdict = **pass**。六维全绿；blocker 0 / high 0 / medium 0，low 仅诚实边界类（不阻断）。同意本轮放行进入发布批次。
- 终审性质：队长直派（reviewedTaskId 无正式 task）。只读审业务源码、规范、契约、QA 产物；唯一写域为本报告（UNTRACKED）。
- 基线 HEAD = 8c7b4a3083fdd1bc02604cc36009c4ed2bd752ad，全程未变；tracked 非 ?? 项 = 6（.gitignore + 5 页 vue，均为预期实施/前轮预置规则）。

## 1. 六维逐项裁定

| 维度 | 结论 | 决定性依据 |
|---|---|---|
| ① 缺陷真实性 | pass | B 侦察（2026-11-29-028-round122-b-play-recon.md 117 行）四条件全中；RED-raw.log 逐字显示 6 组改前真实缺口（5 组 role=null/stage 缺 aria-pressed）；git diff 逐行核为启用态筛选/切换 chip 缺四件套，非返工、非伪缺陷。 |
| ② 权威一致 | pass | 唯一真源 2026-11-22-001-ai-visual-system.md:209-214（FilterBar 筛选 chip + 结果数 aria-live + 筛选后焦点不丢失）、:230（双端焦点环键盘可达）、:926（WCAG 2.4.7 焦点可见）；R120 SPEC.md:13/18/47 裁定 aria-pressed 必须纳入且禁静态 true/false。无反向权威覆盖本轮 6 组启用态 chip（R99 排除禁用态、R100 排除遮罩/装饰/在途态，均不适用）。 |
| ③ 实现 Surgical | pass | git diff 逐行核：announcements.vue 开标签 +4 行、bag.vue 两组各 +4 行、me.vue +4 行、reactions.vue 两控件各在开标签补 4 属性、stage.vue 仅 +1 行 :aria-pressed=curChapter===ch.id。role=button + tabindex=0 + @keydown.enter 同名 handler + :aria-pressed 同值布尔表达式；原 @click / :class 状态类 / :style / v-for / 文本节点逐字保留；零业务像素变化。令牌三锚点 tokens.css:14-16 未动；业务与令牌零 --r122-。 |
| ④ 测试有效性 | pass | 契约 r122FilterChipRemnant.contract.test.ts（126 行/12 it=6 缺口+6 不变量）真实 fs.readFileSync 读 5 页 vue + tokens.css + 2 既有契约，无内嵌实现副本；chipBlock 按 class+@click handler 双锚点、lastIndexOf 取开标签、indexOf(>) 闭合，不依赖行号，避开 battles 多模板分支坑；禁静态 aria-pressed；箭头参数显式类型标注规避 vue-tsc TS7006。RED 逐字 6 failed|6 passed(12)、VITEST_RC=1、无 PARSE_ERROR；独立复跑 GREEN 12/12 RC0。 |
| ⑤ QA 覆盖 | pass | QA REPORT.md（100 行，verdict=PASS）：三视口 390/768/1280 × 5 页 = 15 组合 BAD=0；真 Tab 键序列命中未选中 chip + 真 Enter 翻转且 aria-pressed 同组互斥同步；AX 快照（announcements/reactions/me 三页）含 button 语义；cw=sw 零横溢、isLogin=false；G1-G6 门禁全 RC0。终审独立复跑 G1 契约 12/12、G2 三回归 R100/R120/R121 47/47、G4 vue-tsc、G6 diff-check 全 RC0；15 图 sha 独立重算 MATCH15/15 UNIQUE15/15。 |
| ⑥ 诚实边界 | pass | 后端 8080 未起、数据经 init-script 合成、占位令牌仅内存；真键盘决定性验证每页仅取 1 个未选中 chip；焦点环无独立 computed 探针（截图肉眼可见）；AX 仅三页完整 snapshot；改前缺口引用 recon 未重做 A/B；G3 全量 1 skipped file / 2 skipped tests 为既有；.gitignore LF→CRLF warning 非错。QA 与本报告均如实披露，不冒充未做项。 |

## 2. 发现清单与分级

- blocker：0。high：0。medium：0。
- low（均诚实边界/非阻断，无需修复即可放行）：
  - L1 后端未起，QA 数据全合成（init-script XHR/fetch 拦截），未连真实后端。
  - L2 真 Tab+Enter 决定性验证每页仅 1 个未选中 chip，其余同组 chip 由 DOM 属性 + 同组互斥同步坐实。
  - L3 焦点环无独立 computed outline 探针，仅以截图橙色焦点环佐证（非本轮 acceptance）。
  - L4 AX 完整 snapshot 仅 announcements/reactions/me 三页，stage/bag 由 DOM role=button + 真 Tab 命中佐证。
  - L5 改前缺口引用 recon，终审未重做 A/B 对照。
  - L6 G3 全量 1 skipped file / 2 skipped tests 为既有 skip，非本轮引入。
  - L7 git diff --check 仅 .gitignore LF→CRLF warning（非错）。
  - L8 reactions 组两控件合 1 个 it 循环断言，缺口 it 数=6（组数）非控件数；以 vitest 实测 12 为准。

## 3. 终审独立核验记录

- RED-raw.log 176 行逐字：Failed Tests 6，Tests 6 failed | 6 passed (12)，Start 05:57:26，Duration 227ms，VITEST_RC=1；6 失败全为真实缺口，6 不变量 RED 期即绿。
- git diff -U2 五页逐行核：与 SPEC §2 六组精确改点逐字吻合，stage 仅补 aria-pressed 一行。
- 独立复跑：G1 `npx vitest run src/styles/r122FilterChipRemnant.contract.test.ts` → 12 passed RC0；G2 三回归 R100/R120/R121 → 47 passed RC0；G4 `npx vue-tsc --noEmit` → RC0；G6 `git diff --check` → RC0（CRLF warning）。G3 全量沿用 QA 报告 249 files passed|1 skipped / 2349 tests passed|2 skipped RC0。
- 截图：15 张 ops_stat/sha256sum 独立重算 MATCH15/15 UNIQUE15/15；终审亲读 r122-stage-390.png（390×844，章节 chip「QA第3章」橙色选中）与 r122-reactions-768.png（768×1024，贡献视图次数/伤害 chip），均非登录页、零横溢，与探针一致。

## 4. 放行建议

六维全绿、无阻断发现，同意 R122 进入发布批次。写域完整且卫生，业务实现 Surgical、纯展示层属性补全，回归矩阵与契约有效，可按队长既定分批节奏发布。

## 5. hygiene

- HEAD = 8c7b4a3083fdd1bc02604cc36009c4ed2bd752ad 未变；diff-check RC0。
- tracked 非 ?? 项 = 6（.gitignore + announcements/bag/me/reactions/stage 五页 vue），无越权改动业务之外的 tracked 文件。
- 令牌三锚点 tokens.css:14-16 在（lyp-tokens-v1 / lyp-tokens-v3-r3 / lyp-tokens-r6）；业务与令牌零 --r122-（grep 0 命中）。
- auth 五路径及 .pem/.key 全 ABSENT；占位令牌 r122-qa-placeholder-token 仅内存注入，零真值入库。
- 本报告为唯一写域，UNTRACKED；未改业务 vue / 契约 / 规范 / QA 产物 / .gitignore。

（终审人：same-route-reviewer；六维 verdict=pass；blocker 0 / high 0 / medium 0 / low 8）
