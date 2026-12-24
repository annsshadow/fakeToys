# augmentor t622：Augmentation 轮询加 in-flight 互斥与代际序号守卫

## 1. 问题与依据

t616 §5 同族遗留：数据增强页 `setInterval` 每 2 秒触发一次 `checkProgress`，既无 in-flight 互斥，也无请求序号守卫。若 `getProgress` 响应或终态 `reloadFiles` 慢于 2 秒，下一拍会在上一拍尚未落地时并发发起；旧响应（例如上一代任务的低进度或空快照）回来后可覆盖新进度，终态刷新也可能重复触发。

参考同族既有范式：`Quality.tsx` 的 `fileGenRef` 代际守卫、`Security.tsx` 的 `fileGenRef` + `run` 捕获 generation、`System.tsx` 的 `lineageSeqRef`，以及 `useFileOptions` 的 `seqRef`。本任务按最小改动原则在 `Augmentation.tsx` 增加两枚 ref，不改任何后端契约与错误文案。

## 2. 改动内容（范围仅 augmentor/）

- `augmentor/web/src/pages/Augmentation.tsx`：
  - 新增 `pollInFlightRef = useRef<object | null>(null)`（以独占 token 标记在飞拍，避免新代启动时误清他代标记）与 `pollSeqRef = useRef(0)`（代际序号）。
  - `checkProgress` 入口先捕获 `seq = pollSeqRef.current`；若 `pollInFlightRef.current !== null` 立即返回，否则创建 token 并占位；`finally` 仅在 token 仍属于本拍时清空。
  - `await getProgress(...)` 之后及 `catch` 入口均先校验 `seq === pollSeqRef.current`，不一致即丢弃过期响应/错误（不写进度、不弹 toast、不收表）。
  - 到终态（`progress >= 1`）时先递增 `pollSeqRef.current` 并 `setPolling(false)`，再 `await reloadFiles()`，保证终态只由这一拍触发一次刷新，且不会重复弹完成提示。
  - `handleStart` 在 `setRunning(true)` 同处递增 `pollSeqRef.current` 并清空 `pollInFlightRef.current`，新一次运行开启新一代，上一代在途响应一律作废、新轮询不被旧在飞标记阻塞。
- `augmentor/web/src/pages/Augmentation.test.tsx`：新增 `describe('Augmentation 轮询 in-flight / seq 守卫（t622）')` 两条用例：
  - ① 首拍 `getProgress` 慢于 2s 时推进 3 拍，断言只发一次请求，放行首拍后进度正常显示。
  - ② 上一代慢拍在飞时启动新任务，新任务拍先到终态，断言终态进度与任务 ID 显示、`reloadFiles` 只触发一次；随后释放上一代慢响应，断言终态进度不被覆盖、不重复刷新。

## 3. 参考依据

- 任务书：t616 §5 同族遗留最小改动要求；参考 `Quality.tsx` 的 `fileGenRef` seq 范式。
- 同页既有约定：L277 终态收表、第 33 轮无任务收表、t426 轮询失败过期标记、t589 故障去重提示、A408 点名任务身份，均保持原有语义与文案不变。
- `docs/shared/solutions/` 与 AGENTS.md：先调研后改、定向验证、不吞异常、不引入假数据。

## 4. 验证方式与实际结果

- RED（反证，将 `Augmentation.tsx` 临时覆盖为 HEAD 版本跑新用例，跑完恢复修改版；恢复后 sha256 与修改版一致）：
  - 父版 sha256：`439163597749d56519fd7188b4678c7e0f31a18812e28c9127ac2827873ea0b5`
  - 命令：`cd augmentor/web && npx vitest run src/pages/Augmentation.test.tsx -t 't622' --retry=0`
  - 结果：2 failed | 27 skipped。① `AssertionError: expected "vi.fn()" to be called 1 times, but got 4 times`（首拍在飞时并发重入）；② 断言 `已处理: 10` 失败（上一代 `已处理: 2` 响应覆盖终态）。
- GREEN（修改版，sha256：`5e0f5d12d5f97e83509efda79430397f33d0707e288b08649bec3d4e60e50088`）：
  - `cd augmentor/web && npx vitest run src/pages/Augmentation.test.tsx --retry=0` → 29 passed（1 个测试文件，EXIT=0）。
  - `cd augmentor/web && npx tsc --noEmit` → 无输出，EXIT=0。
  - `cd augmentor/web && npx eslint src/pages/Augmentation.tsx src/pages/Augmentation.test.tsx --max-warnings 0` → 无输出，EXIT=0。
  - 全量 `cd augmentor/web && npx vitest run --retry=0` → 736 tests：734 passed、2 failed（77 个测试文件）。两处失败与本次改动无关，已在父版（`git stash` 本任务两个改动文件）复测同两条仍失败，属既存基线：`DataManagement.transformRefresh.test.tsx`「选中的文件不在新列表里：清空选择并提示」与 `Quality.test.tsx`「同一动作二次失败时旧读数清空，错误面互相排斥且可重试，重试成功恢复读数」。

## 5. 遗留风险与边界

- 本任务验收口径为 RED→GREEN、定向 vitest、tsc、eslint；真实浏览器完整流程验收由后续独立验收任务执行。
- 首拍在飞期间用户点「重 试」（轮询失败面的手动重试）会被 in-flight 互斥跳过；仅在正常 2s 自动轮询与启动新任务场景下保证互斥与代际丢弃。若希望手动重试强制打断慢拍，需要额外区分重试来源与自动拍，本任务按最小改动未扩展。
- 全量套件存在两条既存基线失败（DataManagement 变换刷新清选择提示、Quality 二次失败重试用例），父版同样失败，与本任务改动无交集；本任务不扩张范围去修这两条。
- 终态 `reloadFiles()` 若本身失败，`useFileOptions` 的持久错误面与重试按钮照旧生效；seq 守卫只负责避免重复触发与旧响应覆盖，不改变文件列表错误语义。
