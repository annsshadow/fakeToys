# t658 — Table rowKey 下标键「留必有据」收尾

- 日期：2026-12-20
- 任务：t658（attempt 2，attempt_id=e8dc06dd-cb1d-489c-a0f9-c24a1a82690a）
- 范围：`augmentor/web`（组件/页面 + 契约测试）

## 结论：任务前提过时，本轮把审计结论固化为可证伪契约

任务描述称 t60 整改后仍有 9 处 Table `rowKey` 用数组下标、需要「能换的换掉、换不掉的注明理由」。只读取证后发现：

1. **7 处保留的函数式下标键，全部已带「为何无稳定键」的理由注释**，数据源确无业务键可换：
   - `augmentor/web/src/components/DataList.tsx:107-108`（DataItem 无 id、内容可重复）
   - `augmentor/web/src/pages/Analysis.tsx` 差异明细（任意形状、无 id）
   - `augmentor/web/src/components/ExportDialog.tsx` converted_data（开放对象）
   - `augmentor/web/src/pages/Export.tsx` converted_data（开放对象）
   - `augmentor/web/src/pages/Multimodal.tsx` 扫描记录（无 id）
   - `augmentor/web/src/pages/Security.tsx` 脱敏预览（无 id）
   - `augmentor/web/src/pages/Versions.tsx` 版本快照条目（无 id）
   - 这些若硬编复合键会撞键，比下标更糟；判据是「留必有据」而非「下标一律要换」。
2. 其余表均用稳定业务键：`rowKey="word" / "metric" / "index"` 等（`index` 是数据项自带字段，非数组下标），DataManagement 用 WeakMap `rowKeyOf`。
3. 行为测试 `augmentor/web/src/pages/Analysis.test.tsx:975` 已覆盖高频词表 `rowKey={(row) => row.word}` 的「翻转顺序后同一取值行复用同一 DOM 节点」。

**本轮增量**：新增 `augmentor/web/src/pages/T658.rowKeyJustification.contract.test.ts`，把上面这份逐处审计结论钉成源码字符串断言契约——7 处下标键旁必须有理由注释、高频词表仍用业务键（守卫不得反向蔓延）。这样任何一次「注释被删 / 下标键裸奔」都会被测试抓住，是真正可证伪的收尾。

## RED → GREEN（两条注入反证，均字节级还原）

### 反证 A：业务键改回下标键（既有行为测试必红）
- 注入：把 `Analysis.tsx` 高频词表 `rowKey={(row) => row.word}` 临时改为 `rowKey={(_, i) => String(i)}`。
- RED 原文：`AssertionError: expected <tr …> to be <tr …> // Object.is equality`；diff 显示 `data-row-key="0"` → `data-row-key="1"`、`aaa_word_a` → `zzz_word_b`（`src/pages/Analysis.test.tsx:1015`），EXIT=1。
- 还原：恢复业务键与注释；`Analysis.tsx` SHA256 前后一致 `BCCAC903EF810B31F81C9DC86E7FA1BC30F1AAA63665318EC4799FB3E9EF3AB0`（MATCH=True）；该文件 40 passed EXIT=0。

### 反证 B：删除保留理由注释（新契约测试必红）
- 注入：删掉 `DataList.tsx:107` 的理由注释，保留 `rowKey={(_, index) => String(index)}`。
- RED 原文：`../components/DataList.tsx 的下标键缺少保留理由注释: expected false to be true // Object.is equality`（`T658.rowKeyJustification.contract.test.ts:51`），EXIT=1。
- 还原：恢复注释；`DataList.tsx` SHA256 前后一致 `699DB0ACD822170BA0998FB6C0DE78F18B04B4F5EDA3AD146584DE00AEC93AC5`（MATCH=True）；契约测试 2 passed EXIT=0。

> 还原注意：`rowKey={(_, i) => String(i)}` 在 Analysis.tsx 出现 2 次，还原必须用周边 `title={() => '高频词…'}` 锚点精确定位，不能全局替换。

## 改动文件
- 新增 `augmentor/web/src/pages/T658.rowKeyJustification.contract.test.ts`（唯一改动；产品代码原样，前提过时无需改）

## 门禁
- `pnpm typecheck`：EXIT=0
- `pnpm lint`：EXIT=0
- `pnpm format:check`：首次因新文件报格式问题，对新增文件执行 `prettier --write` 后 EXIT=0（其余文件未动）
- `pnpm test`（全量 web）：见下（后台 job `pwsh-da32516298764d2c`）
- 契约测试定向：2 passed EXIT=0；还原后 Analysis.test.tsx 40 passed EXIT=0

## 边界
- 未碰 `.local.keys`、未 git add/commit/push。
- 只改 `augmentor/web` 的测试文件；产品代码零改动（7 处下标键理由注释原已存在，本轮只固化不重写）。
