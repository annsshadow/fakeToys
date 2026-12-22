# LoginScreen.performance 断言收口

- 日期：2026-12-20
- 任务：t846（attempt 2，attempt_id `5299fbd5-432b-48c1-a77c-3de724427fc5`）
- 目标文件：`oa4rust/frontend/packages/ui/src/components/LoginScreen.performance.contract.test.ts`（46 行 / 8 断言 / 0 变异）
- 被测源码：`oa4rust/frontend/packages/ui/src/components/LoginScreen.vue`、`oa4rust/frontend/packages/ui/src/unocss.config.ts`

## 一、断言清单（改前）

| # | 行 | 断言 |
| --- | --- | --- |
| ① | 25 | `expect(login).toMatch(/Math\.min\(\s*80\s*,/)` |
| ② | 29–30 | `expect(login).toMatch(/LINE_LIMIT/)`、`toMatch(/break/)` |
| ③ | 34–35 | `expect(login).toMatch(/devicePixelRatio/)`、`toMatch(/setTransform/)` |
| ④ | 39–40 | `expect(login).toMatch(/visibilitychange/)`、`toMatch(/document\.hidden/)` |
| ⑤ | 44 | `expect(uno).not.toMatch(/fonts\.googleapis\.com/)` |

`git ls-files` 确认文件存在；`git status` 对该文件无输出（无同文件冲突）。

## 二、判断表

| 原意 | 判定 | 处理 |
| --- | --- | --- |
| ① 粒子数封顶 | 可由调用覆盖（jsdom 无 2d context，但可桩） | 真挂载 + 可记录 2d context + rAF 桩；2000×2000 下一帧 `arc` 恰为 80（未封顶为 266） |
| ② 连线上限 | 同上 | `Math.random=0.5` 让 80 个粒子重合；一帧 `stroke` 恰为 60（未封顶为 3160） |
| ③ dpr 封顶 + setTransform | 同上 | `devicePixelRatio=3`；`canvas.width/height=4000`（2000×2）且 `setTransform(2,0,0,2,0,0)` |
| ④ 隐藏时暂停 | 同上 | `document.hidden=true` + `visibilitychange` → `cancelAnimationFrame(1)` 恰一次 |
| ⑤ UnoCSS 无远程字体 | 无法由运行时对象断言（构建期配置） | 保留源码断言，理由写入 it：`unocss.config.ts` 没有可挂载的运行时对象；断言为整文件域名匹配，本身格式无关 |

## 三、测试与结果

- 文件：同路径（整体重写）。
- harness：`@vitest-environment jsdom` + `createApp` 真挂载；`vi.mock('vue-router')`、`vi.mock('@oa4rust/sdk/vue')`（`useSession` 只在登录 handler 用到）；`HTMLCanvasElement.prototype.getContext` 返回记录 `arc/stroke/setTransform` 的假 context；`requestAnimationFrame` 桩只保存回调，测试手动跑一帧。
- 改后：`5 tests passed`。
- 原文件是源码断言，无法直接给出行为测试的 RED；精确性由第五节注入反证承担。

## 四、发现（不在本单范围，未改产品代码）

`handleVisibility` 恢复时用 `else if (!animFrame)` 判断，但 `cleanupParticles()` 只 `cancelAnimationFrame` 而没有把 `animFrame` 置 0，所以页面从后台回到前台后不会重新启动动画（`animFrame` 仍是旧的 truthy id）。本单纪律只允许改该族测试与 note，故只记录；④ 的用例只断言「隐藏时取消」，未把恢复写成红色用例。

## 五、注入反证（5 条，逐条精确红）

| 注入 | 失败用例 | SHA256 还原 |
| --- | --- | --- |
| `Math.min(80, …)` → `Math.floor(…)` | 仅①红 | LoginScreen.vue `EF06CE3F…9DBC` 前后一致 |
| `break outer` → `{ }` | 仅②红 | 同上 |
| `Math.min(2, dpr)` → `dpr` | 仅③红 | 同上 |
| `if (animFrame) cancel…` → `if (false) cancel…` | 仅④红 | 同上 |
| unocss 注入 `fonts.googleapis.com` | 仅⑤红 | unocss.config.ts `A7540FB4…4EA90` 前后一致 |

每次注入后测试均为 `5 tests | 1 failed`，其余 4 条绿。

## 六、格式无关证明（如实说明）

对 LoginScreen 的空白改动（把 `Math.min(80, …)` 拆成多行）后新测试仍 `5 passed`。旧的 needle 含 `\s*` 或纯标识符（`LINE_LIMIT`/`devicePixelRatio` 等），空白改动不可能让它们变红，所以本族无法构造「旧 needle 命中 0、新断言绿」的空白注入；这一点如实记录，不伪造。

## 七、门禁

- 定向 vitest：`npx vitest run src/components/LoginScreen.performance.contract.test.ts` → 5 passed。
- typecheck：`packages/ui` `npx tsc --noEmit` → exit 2，唯一错误在 `OrganizationSelector.test.ts(87,62)`（TS2345），该文件此刻正被并行成员改动（`git status` 显示 M，diff +125/−18），不在本单范围；本单改动的测试文件无类型错误。
- docs-integrity：`node scripts/check-docs-integrity.mjs` → exit 0（失效 0，tracked 7550）。

## 八、纪律

只改该族测试与本 note；未改 note 152/088/134；未碰 `.local.keys`；未做任何 git 操作。
