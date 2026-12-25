# t582 台账：System.tsx 血缘刷新请求序号（消除过期快照覆盖）

## 问题依据

t580 巡检 C2（依赖诊断页优先）：`augmentor/web/src/pages/System.tsx` 的 `refreshLineage` 并发取「已登记数据集」与「依赖图」两面，直接把响应写回 state，没有请求序号。挂载取数（useEffect）与四处写入后刷新（登记数据集、建立依赖边、注销数据集、删除依赖边）可重叠：挂载那次慢响应若晚于登记成功后的刷新返回空表，会把刚登记的数据集从页面上抹掉；依赖图旧响应晚到同理会复活已删除的悬空边。用户刚看到成功提示后列表/图回滚，误以为写失败或数据丢失。

## 参考依据与方案选择

- 同页 `DataManagement.tsx` 的 `listSeq` 与 `Versions.tsx` 的 `detailSeq` 已采用「递增序号 + 过期响应丢弃」口径；本任务沿用同一模式，不引入新抽象。
- 两面独立取数、独立报错的既有契约必须保留：序号只丢弃过期响应与过期 loading/错误提示，不把两面的失败合并判死。
- 最小改法：`lineageSeqRef` 递增序号；数据集支与图支各自在 await 后、catch 中与 finally 里按 `seq === lineageSeqRef.current` 判定；过期数据集支直接 return，不再发起图取数，也不清除新请求的 loading。

## 改动内容

1. `augmentor/web/src/pages/System.tsx`：在 `refreshLineage` 前新增 `lineageSeqRef = useRef(0)`；`refreshLineage` 入口 `const seq = ++lineageSeqRef.current`，数据集与图两路的成功写入、错误上报与 loading 复位均受序号守卫；过期数据集支在 finally 后提前 return。
2. `augmentor/web/src/pages/System.lineage.test.tsx`：新增 `describe('System 血缘刷新请求序号（t582）')` 两支用例——① 挂载首取延迟回空表，登记成功后刷新先回，断言晚到的空表不覆盖 `dsC`/`dsA`；② 依赖图首取延迟回悬空边图，登记后刷新回空图，断言晚到的旧图不复活 `ghost12345` 与校验问题。导入增加 `act` 以安全释放受控 Promise。

## 验证方式与实际结果

- **RED（改前）**：`npx vitest run src/pages/System.lineage.test.tsx -t '血缘刷新请求序号'` = 2 failed / 26 skipped；两支失败均为过期响应覆盖（`'dsC'` 被空表抹掉；`'ghost12345'` 重新出现），与 t580 C2 描述一致。
- **GREEN（改后）**：同命令 = **2 passed / 26 skipped**；完整 `npx vitest run src/pages/System.lineage.test.tsx` = **28 passed / 0 failed**（EXIT 0）；四只 System 套件 `System.test.tsx` / `System.backup.test.tsx` / `System.lineage.test.tsx` / `System.ops.test.tsx` = **91 passed / 0 failed**（EXIT 0）。
- **静态检查**：`npx tsc --noEmit` EXIT 0（0 error）；`npx eslint src/pages/System.tsx src/pages/System.lineage.test.tsx` EXIT 0（0 warning / 0 error）。
- **反证**：新增两支用例在改前的 System.tsx 上均失败，改后全绿，证明序号守卫确实消除了过期快照覆盖，而非用例空转。

## 遗留风险

- 本轮按用户暂停指令只做最小收口，未跑全量 vitest/pytest 与真实浏览器端到端流程；依赖诊断的其余竞态面（例如 `handleDeleteEdge` 使用 state `deletingEdge` 而非 ref）仍属窄窗口弱观察，未在本轮处理。
- 未改动 `augmentor/web/package-lock.json` 及任何非 augmentor/ 目录；工作区既有其它目录改动与未跟踪锁文件非本任务所为，由队长统一处理。
