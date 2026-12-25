# t604 台账：Quality.tsx 换数据集后作废在飞请求（t597-2）

## 问题依据

t597 巡检候选 2（P1）：`augmentor/web/src/pages/Quality.tsx` 的 `run` 直接 `onDone(await task())`，catch 分支直接清旧结果、写 `retryRef`、弹 toast 与 `actionErrors`；`handleFileChange` 只清了十项结果、错误面与 `retryRef`，没有作废已发出的请求。用户在 A 数据集上点「质量评估」等慢响应期间切到 B，A 的旧成功会把 A 的统计卡写进 B 的页面（同一阈值下张冠李戴），A 的旧失败则会在 B 上弹出 A 的错误面并写入指向 A 参数的重试闭包。

## 参考依据与方案选择

- 同族 `System.tsx`（t582 `lineageSeqRef`）、`DataManagement.tsx`（`listSeq`）、`Versions.tsx`（`detailSeq`）均用「递增序号 + 过期响应丢弃」，本轮沿用同一模式，不引入新抽象。
- 文件代际而非全局请求序号即可：切换文件是唯一需要一次性作废所有在飞任务的身份变更；`busyRef` 继续按 action 键记账，保持「同动作防重、不同动作可并发」的既有语义。
- 过期成功与过期失败都在 `await` 之后比对 `fileGenRef.current !== generation`，成立后直接 `return`：不调 `onDone`、不清结果、不写 `actionErrors`/`retryRef`、不弹 toast；`finally` 仍执行 `busyRef.current.delete(action)`，只收回自身 action 的忙碌标记，不会卡住新文件的后续操作。

## 改动内容

1. `augmentor/web/src/pages/Quality.tsx`：新增 `fileGenRef = useRef(0)`；`handleFileChange` 在身份变化时 `fileGenRef.current += 1`；`run` 入口记录 `generation = fileGenRef.current`，`await task()` 后与 catch 入口各做一次代际比对，过期分支直接 `return`；`finally` 保持原按 action 清忙态。
2. `augmentor/web/src/pages/Quality.test.tsx`：新增 `describe('Quality 换文件作废在飞请求（t597-2 / t604）')` 两支用例——① A 挂起时切到 B 后 resolve A，断言 B 页面无统计卡/无 A 的 101 样本蜜罐，且 A 的 `finally` 收回 busy 后 B 可继续评估并显示 B 的 7 样本读数；② A 挂起时切到 B 后 reject A，断言 B 无错误面、无「质量评估失败」、无「A 文件的旧 503」toast/详情、无重试按钮，且 B 后续评估正常。

## 验证方式与实际结果

- **RED（改前）**：把 `Quality.tsx` 恢复为父版后跑 `npx vitest run src/pages/Quality.test.tsx -t '换文件作废在飞请求'` = **2 failed | 13 skipped**；失败分别是 A 的旧成功回填 4 张统计卡（期望 0）与 A 的旧失败写出 `ant-alert-error`「质量评估失败 / A 文件的旧 503 / 重 试」，与 t597-2 描述一致。
- **GREEN（改后）**：`cd augmentor/web && npx vitest run src/pages/Quality.test.tsx src/pages/Quality.healthgate.test.tsx` = **2 files / 28 passed / 0 failed**（EXIT 0）。
- **静态检查**：`npx tsc --noEmit` EXIT 0；`npx eslint src/pages/Quality.tsx src/pages/Quality.test.tsx src/pages/Quality.healthgate.test.tsx --max-warnings 0` EXIT 0。
- **反证**：两支新增用例只在改前父版实现上失败、改后通过，证明守卫确实拦下过期成功与过期失败；还原后 `Quality.tsx` sha256 与提交字节一致。

## 遗留风险

- 同族缺陷 `augmentor/web/src/pages/Security.tsx` 的 `run` / `handleFileChange` 同样无文件代际守卫（换文件只清 `sanitized`/`audit`，在飞任务的 `onDone(await task())`、`setActionErrors`、`setActionDoneAt` 仍可能回填到新文件）；按任务边界仅记录，不在本轮修改。
- 本轮为定向 vitest + 静态检查，未跑全量前端套件与真实浏览器端到端流程；`busyRef` 按 action 记账意味着同文件同动作在旧请求未结算前仍不可并发提交（既有语义，未改）。
- 未碰 `augmentor/web/package-lock.json` 及任何非 `augmentor/` 目录；工作区既有其它目录改动非本任务所为。
