# augmentor t600：System 备份恢复/删除 busy 键按行隔离与互相禁点

## 1. 问题与依据

t597 候选 1（P1 数据损坏风险）：系统页备份列表的「恢复」与「删除」两个破坏性动作共用 `busyRef.current.add(row.backup_id)` 作为忙态键，恢复按钮 `loading={busyActions.has(row.backup_id)}`，删除按钮既无 `loading` 也无 `disabled`。存量索引（L250 之前写出的 `index.json`）允许同 `backup_id` 两行，因此列表行键拼了时间戳（见 `System.tsx` 表内 `rowKey`），但忙态键只用 `backup_id`，同 id 两行还会互相抢同一把锁。

真实风险：点「恢复」确认后后端正在把备份覆盖写到目标文件，同一拍用户可继续点「删除」确认，把正在用来恢复的备份索引与文件一起删掉；或同 id 另一行的删除被第一行的恢复误置灰/误放行。既有 `System.backup.test.tsx` 只覆盖单项确认与创建/清理并发，缺交叉动作与重复 id 用例。

## 2. 改动内容（范围仅 augmentor/）

- `augmentor/web/src/pages/System.tsx`：
  - 在既有 `busyRef` / `busyActions` / `syncBusy()` 旁新增 `backupRowKey(row)`（`${row.backup_id}#${row.timestamp}`）与 `backupBusyKey('restore' | 'delete', row)`（`${action}:${backupRowKey(row)}`），并让备份表 `rowKey` 直接复用 `backupRowKey`，忙态键与行键严格同源。
  - `handleRestore` / `handleDelete` 各自以 `backupBusyKey` 记账：入口同时检查本动作键与同行对侧动作键，任一在飞即直接返回；`finally` 只删自己的键，不碰对侧键。
  - 恢复按钮 `loading` 绑 `backupBusyKey('restore', row)`、`disabled` 绑 `backupBusyKey('delete', row)`；删除按钮补 `loading` 绑 `backupBusyKey('delete', row)`、`disabled` 绑 `backupBusyKey('restore', row)`。
  - 同 `backup_id` 但 `timestamp` 不同的两行拥有独立忙态键，互不串扰；同行恢复/删除互斥，且在飞中的按钮不会被第二次点击重发。
- `augmentor/web/src/pages/System.backup.test.tsx`：在「System 恢复与删除」组新增两条双向互斥用例：
  - 「恢复在飞时同行删除被禁用且不发请求，同 id 另一行不串扰，结束后恢复可点」：`restoreBackup` 挂起，确认恢复后断言同行删除按钮 `disabled=true`、点它 `deleteBackup` 调用 0 次、同 id 第二行删除仍可点；resolve 恢复后同行删除恢复可点。
  - 「删除在飞时同行恢复被禁用且不发请求，同 id 另一行不串扰，结束后恢复可点」：`deleteBackup` 挂起，确认删除后断言同行恢复按钮 `disabled=true`、点它 `restoreBackup` 调用 0 次、同 id 第二行恢复仍可点；resolve 删除后同行恢复恢复可点。

## 3. 参考依据

- t597 只读巡检候选 1 报告与最小改法（命名空间化 busy key + 彼此在飞禁点 + 删除按钮 loading/disabled）。
- 同文件既有并发保护先例：t488 引入的 `busyRef: Set<string>` + `busyActions` 派生快照模式，以及既有「两只备份动作并发：先回的那只不许清掉另一只的 loading」用例。
- 存量索引同 id 两行形状来自 `System.backup.test.tsx` 的 `LIST_DUP` 夹具（逐字取自 L250 之前真实 `index.json` 回执），非虚构数据。
- AGENTS.md「先调研再改、定向验证、不吞异常」：不改动任何后端契约与错误文案，`apiErrorDetail` 错误透传路径保持原样。

## 4. 验证方式与实际结果

- RED（反证，临时把 `System.tsx` 覆盖为 HEAD 版本分别跑两条新用例，跑完恢复修改版）：
  - `cd augmentor/web && npx vitest run src/pages/System.backup.test.tsx -t '恢复在飞时同行删除被禁用'` → 1 failed，`AssertionError: expected true / received false`（同行删除按钮 `disabled` 仍为 false，恢复在飞时可点删除）。
  - `cd augmentor/web && npx vitest run src/pages/System.backup.test.tsx -t '删除在飞时同行恢复被禁用'` → 1 failed，`AssertionError: expected true / received false`（删除在飞时同行恢复按钮 `disabled` 仍为 false）。
- GREEN（修改版）：`cd augmentor/web && npx vitest run src/pages/System.backup.test.tsx && npx tsc --noEmit && npx eslint src/pages/System.tsx src/pages/System.backup.test.tsx --max-warnings 0`
  - vitest：1 文件 26 tests passed（含 2 条新增用例），EXIT=0；tsc 无输出 EXIT=0；eslint 无输出 EXIT=0。
- 定向回归：`cd augmentor/web && npx vitest run src/pages/System` → 4 文件 93 tests passed，EXIT=0。
- 分组提交：仅 `git add` 本任务三个精确路径后提交，未触碰在途的 oa4rust 改动。

## 5. 遗留风险与边界

- 未做真实浏览器人工连点截图验收（本任务验收口径为定向 vitest + tsc + eslint + 双向 RED 反证）；真实浏览器流程验收由后续独立验收任务执行。
- 互斥粒度按「同一行（backup_id + timestamp）的恢复/删除」：同 id 两行允许并行操作不同索引行，但它们指向磁盘同一份备份文件；若后端对同 id 两行有文件级并发约束，仍由服务端错误返回提示，前端不新增跨行额外锁。
- 恢复在飞时仅禁用同行删除，不禁用「清理旧备份」与「创建备份」；这两个动作由各自的 `cleanup` / `create` 键记账，跨动作文件级冲突由后端契约兜底。
