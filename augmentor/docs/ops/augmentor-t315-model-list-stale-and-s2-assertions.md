# augmentor t315 台账：模型列表 stale 标记与 S2 断言

任务 t315（收口 t242 验收的两条低优先遗留）；分支 main；日期 2026-12-23；
attempt 3b9b253b-6cd7-4132-97af-6127186b27e2。

## §1 改动

1. `augmentor/web/src/pages/Dashboard.tsx`：「可用模型」标签卡
   - 卡头加「刷新」按钮（`aria-label="刷新模型列表"`，点击 `models.run()`）；
   - 刷新失败且旧数据仍在时渲染 `ResultError`（`staleAt={models.lastOkAt}` + 重试），
     旧标签保留 —— 与上方统计卡、`useAsyncResource` 的 A 模式口径一致。
2. `augmentor/web/src/pages/Dashboard.test.tsx`：新增用例
   「可用模型标签列表刷新失败：保留旧标签并标明「显示的是上次读数」，重试恢复」。
3. `augmentor/web/src/pages/System.backup.test.tsx`：S2 备份用例补齐
   - 正向断言 `显示的是上次读数` 真的出现（原先只在重试后断言标记消失，标记从未出现也会假绿）；
   - 失败前后表格行数相等（旧表格不被一次失败扔掉）。

## §2 依据

- `augmentor/web/src/hooks/useAsyncResource.ts` 头注释：刷新失败必须保留旧读数、
  标明「显示的是上次读数」并给重试；
- `augmentor/web/src/pages/System.tsx` 的 S2 实现（错误面 + `staleAt`）就是目标形态；
- t242 验收遗留清单的两条低优先项。

## §3 验证

- RED（变异反证，逐条）：
  - ① 把标签卡的错误面换成 `false` ⇒
    `AssertionError: expected '可用模型刷 新ernieopenai' to contain '显示的是上次读数'`；
  - ② 把备份卡的 `staleAt={backups ? backupsLastOkAt : null}` 改成 `staleAt={null}` ⇒
    同一断言词面失败；
  - 两处恢复后文件与改前逐字节相同（脚本比较 true/true）。
- 初始 RED：用例第一次运行时 `getByRole('刷新模型列表')` 找不到按钮（修复前 2 failed）。
- 定向：`npx vitest run src/pages/Dashboard.test.tsx src/pages/System.backup.test.tsx`
  ⇒ 2 files / 41 passed。
- 类型与风格：`npx tsc --noEmit` EXIT 0；`npx eslint` 三个文件 EXIT 0。
- 全量 web：`npx vitest run` ⇒ 71 files / 686 passed。

## §4 结果

- 第一版给刷新按钮挂了 `loading={models.loading}`：实测 antd v6 Button 在带 loading 属性时
  点击被吞（DOM 上一直有 `ant-btn-loading`，即使 `models.loading` 为 false）。
  改为不带 spinner 的普通按钮，点击生效、用例转绿。
- 备份表行数断言用「失败前后相等」而不是固定 3：表格实际渲染 4 行（夹具 3 条记录 + 1 行），
  相等断言才是「没有丢行」的不变量。

## §5 遗留风险

- 模型源失败时统计卡与标签卡各有一处错误面（同源两处反馈）——与现有卡片布局一致，
  但视觉上重复；如果以后统一成页面级错误条，这两处都要跟着改。
- 行数相等断言依赖同一渲染周期内的表格；翻页或虚拟滚动上线后需要换成按记录 id 断言。
