# ROUND124 规范：专精树节点三态文字标签（test-first RED）

## 0. 立轮依据

队长直派 m16992 裁定立轮，推翻 R124-B 侦察（docs/laiyipao/recon/2026-11-29-032-round124-b-play-recon.md，裁定不立轮列观察项 O2）中「③改点唯一性不成立」的保守判断。B 路注意到权威把 ai-recommended 列为节点级第四态、而项目只在系级卡实现 AI 推荐，推断补三态只部分满足 must 级要求；队长裁定：三态文字标签是独立完整的最小修复，第四态强行补节点级会制造伪态，故三态单独立轮，第四态节点级口径列观察项 O1。真 Chromium 三视口 mastery×390/768/1280 已坐实节点文字仅 ✓ / + / 节点名 / +数值，无「未解锁/可选/已点亮」文字标签，锁定态纯靠 opacity 底色（正是权威禁止的「只换颜色」）。

## 1. 缺陷陈述

laiyipao/miniapp/src/pages/mastery/mastery.vue:149-167 节点块三态仅靠符号与颜色区分：
- :154 on: selected.includes(n.id) → :162 <view class="node-check">✓</view>（已点亮仅 ✓ 符号）；
- :156 selectable: !selected.includes(n.id) && !isLocked(n) → :164 <text class="node-plus">+</text>（可选仅 + 符号）；
- :155 locked: isLocked(n) → 无任何标记，仅 :class locked 使底色变暗（纯颜色，读屏与色觉障碍用户无法感知）。
节点级缺文字标签，违反权威 docs/laiyipao/design/2026-11-22-001-ai-visual-system.md:216-222 §1B.2.6 ProgressTree：:218 逐字「状态机 locked / available / selected / ai-recommended，每态必须带文字标签『未解锁 / 可选 / 已点亮 / AI 推荐』，不得只换颜色」。无反向权威覆盖：r100ClickableView.contract.test.ts:99-107 排除 mastery .node 补键盘三件套属键盘维度，不构成文字标签维度覆盖；r3SecondaryPages.contract.test.ts:69-75 仅锁进度条数字文本与智能空态；mastery_kind_label_contract.test.ts 是服务端 kind 属性名，与四态无关。

## 2. 修复目标（供实施轮参考，契约只断言语义不规定 DOM 结构）

队长建议改法：给每个节点加独立文字标签，三元输出 selected.includes(n.id) ? '已点亮' : isLocked(n) ? '未解锁' : '可选'；保留 R15 node-check ✓ 与 R43 node-plus + 角标（权威只要求补文字，未要求删符号）。@click="toggle(n)"、:class 三态表达式、class="node"、v-for="n in nodesInLayer(layer)" 原样保留。

## 3. 第四态裁定与观察项 O1

:218 把 ai-recommended 列为四态之一、:219 要求该态边框 --ai-accent + 汉字 AI + 一行依据。项目现状 AI 推荐完全在系级卡 r3-ai（mastery.vue:28-37：AI badge + conclusion + basis + CTA，computed r3AiMastery 按系），GAME_DESIGN §I-3 只定义 8 系×3 层×4 节点与每层 4 选 2，未定义「哪个节点被推荐」的节点级口径。强行补节点级第四态=制造伪态，不属本轮范围。第四态节点级口径列观察项 O1，待权威/产品给出节点级推荐口径后另立轮。本轮只做三态，独立满足「不得只换颜色」的可感知价值。

## 4. 不变量（改前全绿）

- 令牌三锚点 tokens.css:14-16 不漂移（--lyp-token-version / --lyp-r3-version / --lyp-r6-version）。
- mastery.vue 与 tokens.css 零 --r124- 前缀（本轮不引入新业务令牌；权威文字标签用既有文本色）。
- R15 node-check ✓ 角标与 R43 node-plus + 脉冲角标保留。
- isLocked 判定（上层未点亮 / 本层已满 2）与 toggle 逻辑（在途守卫、已点亮须重置、锁定原因 toast、专精点不足 toast）不动。
- r3SecondaryPages.contract.test.ts 不弱化（含 r3AiMastery、ProgressTree 数字文本断言）。
- R15/R97/R100/R101/R104/R120/R121/R122 既有契约仍在且非空。

## 5. 契约结构（r124MasteryNodeState.contract.test.ts，12 it）

真实 fs.readFileSync 读 mastery.vue + tokens.css + 8 个既有契约，禁内嵌实现副本。用 nodesInLayer(layer) 作模板内唯一锚点，nodeBlock 以 <view 深度计数取完整节点块（含嵌套 node-check view），不依赖行号；stripComments 先剥离 <!-- --> 再断言，规避节点块注释里已有的「已点亮/可选」字样造成假绿。textRegions 只取 {{插值}} 与 >文本< 两类可渲染文字区。const BS=String.fromCharCode(92) 单次拼接规避转义双写坑；箭头参数显式类型标注（: string）规避 vue-tsc TS7006；取模板范围 lastIndexOf('</template>')。6 缺口 it（三态字面存在 + 与 selected/isLocked 表达式同值共现 + 三态同一条件链派生非静态写死）改前必失败；6 不变量 it 改前全通过。

## 6. RED 验证口径

命令：cd laiyipao/miniapp && NO_COLOR=1 npx vitest run src/styles/r124MasteryNodeState.contract.test.ts --reporter=verbose（勿指定 vite.config.ts）。实测 VITEST_RC=1、6 failed | 6 passed (12)、Duration 219ms，无 PARSE_ERROR、无定位失败。逐字日志 RED-raw.log。失败全为 6 个真实文字标签缺口，6 不变量 RED 期即绿，无死变量。

## 7. 写域 hygiene

唯一写域：laiyipao/miniapp/src/styles/r124MasteryNodeState.contract.test.ts + docs/laiyipao/specs/round124-mastery-node-state/{SPEC.md,2026-11-28-001-red-evidence.md,RED-raw.log}，全部 UNTRACKED。禁改业务 vue / .gitignore / 令牌 / 既有契约 / admin；零真值；HEAD=c52d5f3e7730a0663f0172632ee7df5010d74922 未变（.gitignore 的 M 是历史侦察轮预置，非本轮写入，不碰）。
