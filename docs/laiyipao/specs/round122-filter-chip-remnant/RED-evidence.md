# ROUND122 RED 证据（test-first）

- 命令：cd laiyipao/miniapp && NO_COLOR=1 npx vitest run src/styles/r122FilterChipRemnant.contract.test.ts --reporter=verbose
- 首轮：VITEST_RC=1，Tests 6 failed | 6 passed (12)，Start at 05:57:13，Duration 254ms，无 PARSE_ERROR。
- 复跑：VITEST_RC=1，Tests 6 failed | 6 passed (12)，一致；原始输出见 RED-raw.log。

## 6 个缺口（改前必失败，失败点均为真实缺口）

1. announcements 公告时间筛选 —— 须 role="button"（裸 view 缺四件套）。
2. stage 章节切换 —— 须 :aria-pressed="curChapter === ch.id"（三件套 R100 已补，仅缺 aria-pressed）。
3. reactions 贡献视图切换 —— 须 role="button"（裸 text×2 缺四件套）。
4. bag 技能元素筛选 —— 须 role="button"（裸 text 缺四件套）。
5. bag 只看已拥有 —— 须 role="button"（裸 text 缺四件套）。
6. me 我的页签 —— 须 role="button"（裸 text 缺四件套）。

## 6 个不变量（改前全绿）

1. 令牌三锚点未漂移。2. 零 --r122-。3. 原 @click/class/:class 状态类保留。4. 禁静态 aria-pressed true/false。5. stage 三件套(R100)+R100/R120 既有契约在。6. reactions 容器 aria-label 保留。

## 诚实边界

- 契约以源码静态断言守四件套；真浏览器坐实见侦察报告与后续 QA 轮。
- reactions 组两控件合在 1 个 it 内循环断言，缺口 it 数=6（组数），非控件数。
- it 数以 vitest 实测 12 为准（6+6）。
