# ROUND124 RED 证据（test-first）

- 命令：cd laiyipao/miniapp && NO_COLOR=1 npx vitest run src/styles/r124MasteryNodeState.contract.test.ts --reporter=verbose
- 实测：VITEST_RC=1，Tests 6 failed | 6 passed (12)，Duration 219ms，无 PARSE_ERROR、无定位失败；原始逐字输出见 RED-raw.log。

## 6 个缺口（改前必失败，失败点均为真实文字标签缺口）

1. 缺口1 已点亮：节点块文字区须有字面「已点亮」。
2. 缺口2 未解锁：节点块文字区须有字面「未解锁」。
3. 缺口3 可选：节点块文字区须有字面「可选」。
4. 缺口4 已点亮须与 selected.includes(n.id) 同值共现，禁静态写死。
5. 缺口5 未解锁须与 isLocked(n) 同值共现。
6. 缺口6 可选须绑定状态，三态同一条件链派生非静态写死。

## 6 个不变量（改前全绿）

1. 令牌三锚点未漂移。2. mastery.vue 与 tokens.css 零 --r124-。3. R15 ✓ 与 R43 + 角标保留。4. isLocked 与 toggle 逻辑不动。5. r3SecondaryPages 契约不弱化。6. R15/R97/R100/R101/R104/R120/R121/R122 既有契约不破。

## 契约自身缺陷处置（Fail loud）

首次设计时若不在 stripComments 剥离节点块内 <!-- 已点亮勾选标… --> 与 <!-- R43 可选… --> 注释，缺口1/3 会因注释字样假绿。契约已内置 stripComments + textRegions，仅对可渲染文字区断言，属契约设计规避，未写域外 hack。

## 诚实边界

- 契约以源码静态断言守三态文字标签；真浏览器坐实见 R124-B 侦察报告与后续 QA 轮。
- 三态在一处三元条件链输出即可同时满足缺口1-6；缺口 it 数=6（每态字面 + 状态同值 + 非静态），it 数以 vitest 实测 12 为准（6+6）。
- 第四态 ai-recommended 节点级口径未定义，本轮不补，列观察项 O1。
