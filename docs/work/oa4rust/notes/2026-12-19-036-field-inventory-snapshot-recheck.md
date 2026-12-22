# 陈旧结论重核：字段清单快照（t336）与 SBOM 两笔（t281/t284）（t459）

- 日期：2026-12-19
- 结论：**无真缺陷，零改动**（本 note 之外未写仓库）。
- 说明：任务描述写 `scripts/field_inventory.py`，实际入口是 `oa4rust/backend/scripts/field_inventory_snapshot.py`（按内容锚点定位）。

## 1. t336：字段清单快照

- 当前制品：`oa4rust/backend/scripts/field_inventory.snapshot.json` sha256 =
  `a94ef6896dad85fb2587dfabeecff66e4b12a2979c3c31a613fd497f6ce998cd`（与任务给的 a94ef689 一致；旧结论绑定 0480494d）。
- 当前核实：`cd oa4rust/backend && python scripts/field_inventory_snapshot.py --check`
  → **EXIT=0**：`field-inventory: OK (handlers=685, selects=536, serialized_keys=81, unbacked_keys=97, unused_columns=65, unparsed=173)`。
- 生成器一致性（生成到临时文件后 diff，不改仓库）：
  `--write --snapshot %TEMP%\t459_regen.json` → 摘要完全相同；与入库件唯一差异是 `exemptions` 块
  （入库件有 4 条人工豁免，临时路径没有旧快照可继承）。这是 `--write` 的既有语义，不是漂移。
- **注入反证**：手工把快照里一个 handler 的 `unused_columns` 加 `__injected_column__` →
  ```
  field-inventory: DRIFT (1 处)  source=crates/processplatform_assemble_surface/src
    DRIFT anonymous_read_count_credential: unused_columns -[__injected_column__]
  INJECTED exit = 1
  ```
  还原后 sha256 与注入前完全一致（`a94ef689…`）。
- **判定：仍成立**（--check 绿、判据有效、制品与代码一致）。

## 2. t281 / t284：SBOM 制品身份

- 旧结论：t281 判 SBOM 真解析 + 确定性（当时 1701 组件）；t284 verdict=pass，绑定
  `sbom.cdx.json` sha256 `4D43A5D2A6BACEA5C59E2568E23BC05FF367CEF8B93D4D5FFEACBD49DB3AE81B`。
- 当前制品：`sbom.cdx.json` sha256 =
  `fcb6c35e348788815abbb54c36ca1a9c069499f206743909bf24227749682396`（后续任务补了 go.sum / miniapp lock 等输入并重生成，旧身份已过期）。
- 当前核实：`python scripts/security-baseline-tools.py sbom`（生成器会把结果写回入库路径；本实验前后比对，不一致会立即还原）：
  ```
  generator exit: 0
  before: fcb6c35e…
  after : fcb6c35e…
  regenerated == committed: True
  ```
  ⇒ 当前入库件就是生成器的确定性输出（同一输入逐字节一致），t281/t284 的**结论类型**（真解析 + 确定性 + 入库件与生成器一致）在当前字节上仍成立。
- **判定**：t281/t284 的旧**数字/制品身份**（1701 组件、4D43A5D2…）**不再适用**（已被后续改动取代）；其判据结论**仍成立**并重绑到 `fcb6c35e…`。

## 3. 门禁

| 命令 | 退出码 |
|---|---|
| `python scripts/field_inventory_snapshot.py --check` | 0 |
| `python scripts/security-baseline-tools.py sbom`（确定性：重生成==入库件） | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未碰 `.local.keys`，未 git add/commit/push。
