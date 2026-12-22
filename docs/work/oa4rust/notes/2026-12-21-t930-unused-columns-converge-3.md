# t930 — unused_columns 第三轮收敛：record/data/work 宽投影

- 日期：2026-12-21
- 任务：t930（unused_columns 续，一次一个 crate，只落在 `processplatform_assemble_surface`）
- 前序：t920（`2026-12-21-oa4rust-t920-4841df9f-unused-columns-converge.md`，unused_columns 65→63）、t926（`2026-12-21-t926-unused-columns-converge-2.md`，form.rs 宽投影 63→59）
- 本轮：unused_columns **59 → 46**（净下降 13，以快照为准）

## 一、口径与归属判据

`field_inventory_snapshot.py` 口径：`unused_columns = select_columns - (serialized_keys ∪ row_columns ∪ consumed_keys)`。

- `serialized_keys`：响应 DTO 序列化出来的键；`row_columns`：DTO 通过 `row.get("x")` 读的列；`consumed_keys`：只登记 INSERT 消费，**不解析 WHERE**。
- 因此分两类：
  - **A 类（真冗余）**：列不进响应、`row` 不读、也不是任何 WHERE/INSERT 消费 → 可删。本轮收敛的全是 A 类。
  - **B 类（假阳性）**：列是 WHERE 过滤列（如 `rec.xjob = $1`、`rec.xwork = $1`），工具不解析 WHERE 故记为 unused，但删掉会破坏过滤 → **必须保留**。
- `parse_select` 会递归合并内层派生表/子查询的所有投影列；`SELECT 1`（无别名）跳过、`SELECT 1 AS one` 算一列。

## 二、改动（6 处 SQL 收敛点 + 3 条契约测试）

全部在 `processplatform_assemble_surface` crate：

| # | 文件 / 函数 | 改前 | 改后 | 依据 |
|---|---|---|---|---|
| 1 | `record.rs` `record_id_manage`（`:16`） | 内层投影含 `AS xjob`、`AS xtitle` | 删这两列，只留 `xid`/`xcreateTime`/`xupdateTime` | 响应 `IdTimeRow` 三键，不读 xjob/xtitle |
| 2 | `record.rs` `record_job_job_manage`（`:168`） | 同上 | 同上 | 同上 |
| 3 | `record.rs` `record_list_job_job`（`:39`） | 外层含 `xtitle`、`xwork` | 删 `xtitle`/`xwork`，**保留 xjob** | `xjob` 是 `WHERE rec.xjob = $1` 过滤列（B 类）；xtitle/xwork 不进响应 |
| 4 | `record.rs` `record_list_job_job_paging_page_size_size`（`:62`） | 同上 | 同上 | 同上 |
| 5 | `record.rs` `record_list_workorworkcompleted_workOrWorkCompleted`（`:88`） | 外层含 `xjob` | 删 `xjob`，**保留 xtitle/xwork** | `xwork` 是 `WHERE rec.xwork = $1` 过滤列（B 类） |
| 6 | `record.rs` `record_list_workorworkcompleted_workOrWorkCompleted_paging_page_size_size_core`（`:113`） | 同上 | 同上 | 同上 |
| 7 | `data.rs` `data_work_id`（`:638`） | `SELECT 1 AS one FROM PP_C_WORK ... UNION ALL SELECT 1 AS one FROM x_data ...` | 两处都去掉 `AS one` → `SELECT 1` | 存在性检查只看行是否存在，列值从不进响应；`AS one` 被工具记为 unused |
| 8 | `work.rs` `work_u2_v3_retract` SQL1 | `SELECT xid, xjob FROM "pp_c_task" WHERE xid = ANY($1)` | `SELECT xjob FROM "pp_c_task" ...` | 只消费 xid 集合与 xjob，xid 从入参数组比对得到 |
| 9 | `work.rs` `work_u2_v3_retract` SQL2 | `SELECT id FROM "pp_c_taskcompleted" WHERE xid = ANY($1)` | `SELECT 1 FROM "pp_c_taskcompleted" ...` | 只做 `tc.is_none()` 存在性判断，id 不进响应 |

> 上表 1–6 是 record 族 6 个 handler（2 个按 id 查 + 2 个按 job 查 + 2 个按 work 查），7 是 data 1 个、8/9 是 work 1 个函数的两条 SQL；unused_columns 净下降以快照为准（59→46）。
> 备注：`record_id_manage`/`record_job_job_manage` 内层仍保留 `LEFT JOIN x_work w`，因 `w.title` 在删列前参与 `xtitle` 回退；删列后该 JOIN 的投影已不需要，但 JOIN 本身不入 unused_columns 统计，本轮按最小改动不删（不属本轮收敛目标）。

契约测试（3 条，均为纯逻辑 `include_str!` + `function_body` 定位，不依赖库）：

- `dto/contract.rs` `dto_contract_retract_unused_projection_columns_are_gone`：钉住 work.rs 存在性检查不得回到 `SELECT xid, xjob` / `SELECT id`，且 `SELECT xjob FROM "pp_c_task" WHERE xid = ANY($1)` 语义保留。
- `dto/data.rs` `dto_contract_data_work_id_existence_select_has_no_alias`：钉住不含 `AS one`、含 `SELECT 1 FROM PP_C_WORK`。
- `dto/record.rs` `dto_contract_record_unused_projection_columns_are_gone`：`T930_CASES` 6 组，逐 handler 断言不含 `AS {col}`；对 WHERE 消费列（xjob/xwork）刻意不列入 gone 集合。
- `dto/idtime.rs`：窄投影计数 `("../record.rs"), 2 → 4`（删冗余列后 record.rs 出现 4 处三键窄投影）。

## 三、RED → GREEN → 注入反证（两条）

- **GREEN**：`cargo test -p processplatform_assemble_surface --lib` → `test result: ok. 791 passed; 0 failed; 12 ignored; 0 measured; 0 filtered out; finished in 1.48s`，EXIT=0。
- **注入反证 1（work.rs）**：把 `SELECT xjob FROM "pp_c_task" WHERE xid = ANY($1)` 改回 `SELECT xid, xjob FROM ...` → `dto_contract_retract_unused_projection_columns_are_gone` 精确 FAILED（`0 passed; 1 failed; 802 filtered out`），panic at `dto/contract.rs:558:5`。还原后字节级 SHA256 前后一致 `6A865480792FD3330DB84D9E7C67FB3F9027C3E7EC4688056DA24F5A61BC5404`（SHA_MATCH=YES）。
- **注入反证 2（record.rs）**：在 2 处 `SELECT r.id AS xid, COALESCE(to_char(r.create_time` 后插入 `'' AS xtitle,` → `dto_contract_record_unused_projection_columns_are_gone` 精确 FAILED（`0 passed; 1 failed; 802 filtered out`），panic at `dto/record.rs:119:17`。还原后字节级 SHA256 前后一致 `B005BA2A51E3D1A1FDDA3DA0B0315B6CF0D29BA2BD3700800403C6DAC8BDA3C9`（SHA_MATCH=YES）。
- 两条反证证明契约测试确实钉住投影宽度/列集合、可被证伪，且还原零漂移。

## 四、快照

- `field_inventory_snapshot.py --check`：`field-inventory: OK (handlers=685, selects=539, serialized_keys=81, unbacked_keys=97, unused_columns=46, unparsed=174)`，EXIT=0。
- unused_columns 由前序 t926 的 59 降至 46（本轮 13 列），其余计数不漂移。

## 五、门禁（容器 `oa4rust-t115-rust`，rust:1.100-bookworm）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --check` | EXIT=0 |
| `cargo check --workspace --all-targets` | EXIT=0（3m03s） |
| `cargo test -p processplatform_assemble_surface --lib` | 791 passed / 0 failed / 12 ignored，EXIT=0 |
| `field_inventory_snapshot.py --check` | OK（EXIT=0，unused_columns=46） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 solutions / 0 失效 / 0 临时产物） |

测试环境说明：Windows 宿主 cargo test 因 printpdf MinGW「export ordinal too large: 78491」链接上限无法编译（既有环境限制，与本改动无关），故改用容器；容器用 `bash -c`（非 login，`bash -lc` 会重置 PATH 报 cargo not found）与 `CARGO_NET_OFFLINE=true`。本轮 3 条契约测试均为纯逻辑，不需要 `DATABASE_URL`。

## 六、纪律

- 只动 `processplatform_assemble_surface` 一个 crate 的源码 + 一份快照 + 本 note。
- 未碰 `.local_keys`、未 git add/commit/push、未动其它子项目。
- 工作树中其它 crate（`cms_assemble_control`、`processplatform_service_processing`）与 `laiyipao/.../admin_shop_int_truncation_test.go` 的改动属他人并发，未介入。
