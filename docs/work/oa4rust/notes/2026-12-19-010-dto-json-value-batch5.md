# P1-1 C3 字段吞噬第五批：换 crate 到 attendance_assemble_control（t363）

- 日期：2026-12-18
- 任务：t363（C3 第五批；前四批在 processplatform_assemble_surface / cms_assemble_control）
- 范围：`oa4rust/backend/crates/attendance_assemble_control`、
  `oa4rust/backend/field_inventory.attendance_assemble_control.snapshot.json`、
  `.github/workflows/oa4rust-ci.yml`
- 不改：其它 crate、生成器、parity

## 1. 字段清单的 --crate 推导与 cms 快照生成方式

`oa4rust/backend/scripts/field_inventory_snapshot.py` 的 `--crate` 在未显式给
`--source`/`--snapshot` 时推导出 `crates/<crate>/src` 与
`field_inventory.<crate>.snapshot.json`（先找 `scripts/`，再找 backend 根目录）。
cms 快照就是 `field_inventory_snapshot.py --write --crate cms_assemble_control` 生成的，
CI 在 `oa4rust-ci.yml` 用显式 `--source/--snapshot/--crate` 参数跑 `--check`/`--self-test`。

attendance 此前**没有**快照。本批生成
`field_inventory.attendance_assemble_control.snapshot.json` 并在 `oa4rust-ci.yml` 补上对应的
`--check`/`--self-test` 步骤（quality job；该 job 是 always_on，不需要改 paths 过滤器）。
`python scripts/ci-workflow-gate.py` → exit 0（12 workflow）。

## 2. 收敛

`attendancedetail_filter_list`（`crates/attendance_assemble_control/src/lib.rs:1405`）：

- 主查询 `SELECT id, person_id, date, status, creator` 的 **creator 从未被消费** → 收窄为
  `SELECT id, person_id, date, status`（4 列，与既有 `AttendanceDetailRow` 精确对应）。
- 响应的 8 键里前 4 键是行字段，改用既有 `AttendanceDetailRow::from_row(row)`（复用，不新建 DTO）；
  后 4 键是计算字段（personName 姓名解析、checkInTime/checkOutTime 归一分钟、workHours 差值），
  原样计算并按 legacy 顺序 `Map::insert` 追加到 DTO 序列化结果之后。
- 键集与顺序：`id, personId, date, status, personName, checkInTime, checkOutTime, workHours`
  （与手写 map 逐键一致）。NULL 语义：4 个行字段 `Option<String>` → `""`（DTO 既有语义，
  未改）；workHours 无打卡时是 `null`（保留）。

## 3. 契约测试

`dto/attendance_detail_row.rs` 的 `FUNCS` 从 11 增到 12（加入 `attendancedetail_filter_list`），
复用既有三条契约（键↔SELECT 别名、from_row 列、NULL 语义）。

RED（把 `personId` 的 serde rename 临时改成 `person_id`，随后还原、SHA256 一致）：
```
thread '...dto_contract_attendance_detail_fields_match_select' panicked at .../dto/contract.rs:272
DTO 字段 "person_id" 在 SELECT 投影中找不到对应别名；SELECT 归一化别名 = ["date", "id", "personId", "status"]
failures:
    dto::attendance_detail_row::dto_contract_tests::dto_contract_attendance_detail_fields_match_select
```
GREEN（容器内，Windows 因 printpdf 链接上限无法跑测试）：
`cargo test --release -p attendance_assemble_control --lib dto_contract_`
→ `test result: ok. 51 passed; 0 failed; 198 filtered out`

## 4. 快照数字（attendance 的首份快照）

`field-inventory: OK (handlers=191, selects=148, serialized_keys=133, unbacked_keys=187, unused_columns=115, unparsed=66)`

`attendancedetail_filter_list` 的条目：

| 字段 | 值 |
|---|---|
| select_columns | check_in_type, create_time, date, id, n, person_id, record_date_string, status, user_id |
| row_columns | date, id, name, person_id, status, unique_id |
| serialized_keys | checkInTime, checkOutTime, date, id, personId, personName, status, workHours |
| unused_columns | check_in_type, create_time, n, record_date_string, user_id |
| unbacked_keys | checkInTime, checkOutTime, personName, workHours |

说明：该 handler 有 3 条查询（明细分页、COUNT、打卡记录），工具按 handler 汇总，于是后两条
查询的列被记成 unused（工具粒度问题，不是真实浪费）；4 个计算键没有列来源，照实记 unbacked，
**没有**为减少它编造来源。

## 5. 命令与退出码

| 命令 | exit |
|---|---|
| `cargo +1.100.1 check -p attendance_assemble_control --all-targets` | 0 |
| `cargo +1.100.1 fmt -p attendance_assemble_control -- --check` | 0 |
| 容器内 `cargo test --release -p attendance_assemble_control --lib dto_contract_` | 0（51 passed） |
| `python scripts/field_inventory_snapshot.py --check`（surface） | 0 |
| `python scripts/field_inventory_snapshot.py --check --crate attendance_assemble_control` | 0 |
| `python scripts/field_inventory_snapshot.py --self-test --crate attendance_assemble_control` | 0 |
| `python scripts/ci-workflow-gate.py` / `--self-test` | 0 / 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

未 git add/commit/push；未碰 `.local.keys`。
