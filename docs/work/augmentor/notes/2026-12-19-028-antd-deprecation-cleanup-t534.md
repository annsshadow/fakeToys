# antd 弃用项收尾：index rowKey 与 List → Listy（T534）

- 日期：2026-12-19
- 范围：`augmentor/web/src`（React + antd 6.7.4）。
- 性质：先把清单逐条复核，再只改**确定该改**的；保留项写理由。
- 改动面：`pages/Export.tsx`、`pages/Quality.tsx`、`pages/Quality.healthgate.test.tsx`。

## 1. rowKey 全量复核（以 grep 现量为准，不信旧行号）

| 位置 | 现量 | 数据面 | 判定 |
|---|---|---|---|
| `DataList.tsx:108` | `rowKey={(_, index) => String(index)}` | 数据集预览条目（instruction/input/output，可重复） | **保留**：没有身份字段，内容键会重复（React 同键告警），复合键会撞。展示型表格、行内无状态，保留下标是诚实的。 |
| `ExportDialog.tsx:169` | 同上 | `converted_data`（开放对象） | **保留**：同上的开放对象，无 id 且可重复。 |
| `Export.tsx:200` | 同上 | 预览 `converted_data` | **保留**：同上。 |
| `Analysis.tsx:1478` | 同上 | 双集对比的差异明细（任意形状，可重复） | **保留**：既有注释已写明「没有 id；数据集允许重复条目，编复合键会撞」。 |
| `Multimodal.tsx:261` | 同上 | 扫描回执逐条记录（text/image/audio 都可重复） | **保留**：无 id 且合法重复。 |
| `Analysis.tsx:980` | `rowKey="index"` | 语义检索结果，行里有 `index: hit.index` 字段 | **不是弃用项**：这里 `index` 是**业务字段**（命中条目下标），不是 antd 那个已弃用的行下标参数。 |
| `Quality.tsx:725` | `rowKey="index"` | 离群样本行，行里有 `index` 字段 | 同上，业务字段。 |
| `Versions.tsx` | 已无 index 键 | 版本/历史行 | t460 之前已改用 `version_id` / `historyRowKey`。 |
| `DataManagement.tsx:819` | `rowKey={rowKeyOf}` | 数据行 | 用盘上下标 WeakMap，已非下标参数。 |
| `Security.tsx:239` | `rowKey="pattern"` | 模式统计 | 业务键。 |

**为什么不把 5 处下标“清零”**：任务明说「不许盲改」。这五张表都是只读展示、行内无状态，且数据允许重复；内容键会造出同键告警，复合键会撞。保留 `index` 参数会继续有一条 antd 弃用警告，这是**有意的取舍**，不是漏改。

## 2. List → Listy（6 条弃用项清零）

antd 6.7.4 同时导出 `List` 与 `Listy`（`node_modules/antd/es/listy`）。现量 3 处 `<List` + 3 处 `<List.Item`：

- `Export.tsx:248-266`（导出结果）：迁移成 `Listy`，`items={Object.entries(batchResult)}`、`rowKey={(entry) => entry[0]}`、
  `itemRender` 保留原来的 Tag 行；`virtual={false}` 保持「全部渲染」。
- `Quality.tsx:201-207`（改进建议）：迁移成 `Listy`，`rowKey={(item, index) => `${index}:${item}`}`
  （建议文本可重复、没有 id，用下标复合键；这是 Listy 公开 API 的参数，不是被弃用的 List 行下标），`virtual={false}`。
- `Quality.tsx:980-996`（规则名单）：迁移成 `Listy`，`rowKey={(row) => row.key}`（行对象自带 `key` 业务键），`virtual={false}`。
- 测试同步：`Quality.healthgate.test.tsx:176` 的行选择器 `.ant-list-item` → `.ant-listy-item`
  （Listy 的行容器类名是 `${prefixCls}-item`，antd 传 `ant-listy`）。判据未变（仍按 label 找行、读标签后的名字）。

## 3. Timeline `items.children`

全仓 grep `Timeline` 只命中 `components/VersionTimeline.tsx`；它在 t460 已改用 `content`，没有 `items.children` 残留。

## 4. 注入反证（还原 SHA 一致）

把规则名单的 `items={gateRuleRows}` 注入成 `items={gateRuleRows.slice(0, 1)}` ⇒ 四支健康闸用例精确变红：

```
× failed 那一档：verdict、passed=false、健康分与等级照回显，skipped 里是 pass_rate
× warned 那一档把 passed = true 明写出来（「放行」不等于「干净」）
× passed 那一档渲染成功色文案，三个判负名单都是（无）
× block_on_warning 那一档：verdict=failed 而 failed_rules 空，名字住在 warned 行
AssertionError: 名单里没有「没参与判决（skipped）」这一行: expected undefined to be truthy
```

还原后 `Quality.tsx` SHA256 与改前一致：

```
479145C5D1C57A20F73EBEC1148508BDF8E39183425EB7F80A254B31CB411A81
```

## 5. 门禁

| 命令（`augmentor/web`） | 结果 |
|---|---|
| `npx tsc --noEmit` | EXIT=0 |
| `npx eslint . --max-warnings 0` | EXIT=0 |
| `npx vitest run`（全量） | EXIT=0：**545 passed** |
| `npm run build` | EXIT=0（3878 modules，built in 1.16s） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（失效 0） |

## 6. 未做 / 边界

- 没有把 5 处展示型下标行键硬改成会撞的复合键（见 §1）。
- 没有动 `rowKey="index"` 的两处业务字段。
- 未碰 `.local.keys`，未 git add/commit/push。
