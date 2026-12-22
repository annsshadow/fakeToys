# DTO 收敛本轮：无满足门槛的族（如实记录，不改代码）

- 日期：2026-12-20（工作树取证时间 2026-12-19）
- 任务：t587（DTO 收敛下一族）
- 结论：**本轮没有收敛任何族**。全仓重扫后，所有 ≥3 处的多键族都不满足门槛（逐条理由见 §2），
  近候选逐条读码后被门槛挡下（§3）。未改任何产品代码。

## 1. 扫描口径

对 74 个 crate 逐个跑字段清单，再按 `(键集, row.get 列集)` 分组统计 `Map::from_iter`；
门槛沿用 t565/t573：

1. 同形 ≥3 处；
2. 映射逐字相同（或语义逐字相同，只有接收者名不同）；
3. SELECT 列全消费（裸 SQL 族）/ 等价口径（SeaORM 族）；
4. 同族 NULL 读法一致；
5. 无计算值、无入参回显。

## 2. ≥3 处多键族的排名与判定（Top）

| 族 | 处数 | 判定 |
|---|--:|---|
| organization `{id,name,unitId,type,creator,createTime}` | 6 | 已收敛（GroupRow），剩余是有意保留的 NULL 语义例外 |
| organization `{id,name,level,sort,creator,createTime}` | 4 | 形状不稳定：`level/sort` 在不同 handler 里分别是字符串与数字 |
| organization `{id,name,unitId,creator,createTime}` | 3 | 已收敛（permissionsetting 的 NULL 读法仍不一致：一处裸读、两处 Option） |
| jpush_core_entity `{id,userId,platform,token}` | 3 | 映射不逐字相同：一处 `try_get("", "platform")`、一处 `m.platform.clone()`、一处来自局部变量的回显 |
| general `{id,name,flag,status,draft}` | 3 | 入参回显 + 计算值（发票上传回执） |
| file_assemble_control `{id,name,uploaded}` | 3 | 入参回显（上传回执） |
| file_assemble_control `{id,name,html,contentType}` | 3 | 同一 handler 内的三个分支（docx/xlsx/pptx），且同函数的降级分支键集不同（`content` 而非 `html`）；`contentType` 在三支里恒为 `"text/html"` 常量 |
| correlation_core_entity `{id,sourceType,sourceId,targetType,targetId,weight}` | 3 | 两处来自 Model，第三处来自局部变量（创建回显）；且全仓已有 `CorrelationRow`，命名也要避让 |
| cms_express `{id,name,appId}` | 3 | 混合面：一处 SeaORM `xapp_id`，两处其它来源；实体另有未映射列 |
| attendance `{id,name,created}` | 3 | 写回执（入参回显 + 计算值） |

## 3. 本轮逐条读码核验的近候选（都被门槛挡下）

- **file_core_entity**：上一单（t580，note 072）已收敛 6 键摘要行；剩余 5 处 `Map::from_iter` 都是
  `{count,data}` 包装，没有第二个行族。
- **correlation_core_entity**：唯一规整的 6 键族如上，第三处是回显 ⇒ 不满足「≥3 处逐字相同」。
- **jpush_core_entity**：三处形状各不相同，且第三处是回显。
- **file_assemble_control 预览族**：3 处同形只在同一 handler 的三个分支里，降级分支键集不同；
  收敛收益是一个 DTO 覆盖一个函数内的三支，且 `contentType` 是常量列 —— 价值低且有「计算值」干扰，
  故不硬做。
- **organization permissionsetting**：按要求，除非能安全统一 NULL 读法否则继续排除；
  统一会把裸读的 NULL panic 改成 `""`，属改行为 ⇒ 排除。

## 4. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `field_inventory_snapshot.py --check`（surface / cms / mcp） | 0 / 0 / 0（未改代码，计数不变） |
| `node scripts/check-docs-integrity.mjs` | 0 |

（本轮没有改动任何 crate，因此没有「受影响 crate 的定向 cargo test」可跑；
上一次同类全量测试在上一个 DTO 任务里已带一次性 PG 跑过。）

## 5. 建议（供拍板）

这五轮（t532/t543/t552/t558/t565/t573/t580）已经把「≥3 处 + 逐字相同 + 列全消费 + NULL 一致 +
无计算值/回显」的族挖尽。后续要么：

1. 接受更低的门槛（例如 reuse ≥2 但投影可收窄，像 t408 的班次族），要么
2. 接受「同一 handler 内多分支同形」的族（如预览族），要么
3. 把这条线标记为收尾，转向别的方向。

本轮按「宁缺毋滥」不做 1/2 的自动降级 —— 那需要 captain 拍板。
