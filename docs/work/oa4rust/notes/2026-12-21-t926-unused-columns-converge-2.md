# t926 — unused_columns 续：form_v2_lookup desktop 宽投影收敛

- 日期：2026-12-21
- 任务：t926（unused_columns 续，一次一个 crate，本次自然只落在 `processplatform_assemble_surface` 一个 crate）
- 前序：t920（`2026-12-21-oa4rust-t920-4841df9f-unused-columns-converge.md`，preview_surface 收窄，unused_columns 65→63）

## 一、选题与旁证

从 t920 note 的 A 组（`unused_columns` 未被消费的 select 列）里挑一组收敛。全部 A 组 handler 都在 `processplatform_assemble_surface` crate，满足「只动一个 crate」。

选中 `form_v2_lookup_workorworkcompleted_workOrWorkCompleted`（`form.rs:123`）：

- 改前 SQL：`SELECT xid, xname, xapplication, "xapplicationName", "xcreatorPerson", "xcreateTime", "xupdateTime" FROM PP_E_FORM WHERE xid = $1`（7 列）
- 响应只用 `IdTimeRow::from_row`（`dto/idtime.rs:23-35`），只读 `xid`/`xcreateTime`/`xupdateTime` 三键；`xname`/`xapplication`/`xapplicationName`/`xcreatorPerson` 四列从不进响应。
- **强旁证**：`form.rs` 共 9 处 `PP_E_FORM` 查询，其余 8 处（`:15/:38/:146/:169/:192/:215/:238/:261/:284`）早已是窄投影 `SELECT xid, "xcreateTime", "xupdateTime" FROM PP_E_FORM WHERE xid = $1`；只有 `:123` 这一处是宽投影。mobile 版（`:139-159`）与 `form_v2_id`（`:162`）同形同 DTO，已窄。

## 二、改动（3 处）

1. `form.rs:123` 宽投影收窄为 `SELECT xid, "xcreateTime", "xupdateTime" FROM PP_E_FORM WHERE xid = $1`，加 t926 说明注释。
2. `dto/idtime.rs` 新增契约测试 `dto_contract_form_v2_lookup_desktop_select_is_narrow`：用 `function_body` 定位函数体 → `rfind("SELECT ")` 取最后一条 `PP_E_FORM` 投影（避开函数体内前面 `x_work`/`x_process_definition`/`x_cms_form` 三条 SELECT）→ `select_aliases` 断言别名恰好是 `[xid, xcreateTime, xupdateTime]`。
3. `dto/idtime.rs:226` 的 `form.rs` 窄投影计数期望 `9 → 10`（`dto_contract_narrow_projections_across_families_match_select` 用该计数断言）。

## 三、RED → GREEN → 注入反证

- **RED**（SQL 仍宽）：`dto_contract_form_v2_lookup_desktop_select_is_narrow` FAILED，`left=[xid,xname,xapplication,xapplicationName,xcreatorPerson,xcreateTime,xupdateTime]` / `right=[xid,xcreateTime,xupdateTime]`，EXIT=101。
- **GREEN**（收窄后）：`cargo test -p processplatform_assemble_surface dto::idtime` EXIT=0；契约测试通过。
- **注入反证**：把 `form.rs` 投影改回 7 列宽版 → 契约精确 FAILED（同样 left/right），EXIT=101；还原后 `form.rs` SHA256 前后一致 `844f638fa73f906a058a1908e5cc1b18ffcbecb695b19422fa763fc429f2b20d`，`SHA_MATCH=True`。证明测试确实钉住投影宽度、可被证伪。

## 四、快照

- `field_inventory_snapshot.py --write`：`unused_columns 63 → 59`（预期下降 4，正好等于删掉的 4 列）；handlers=685/selects=539/serialized_keys=81/unparsed=174。
- `field_inventory_snapshot.py --check`：OK（EXIT=0）。
- `row_type_audit.py --check`：OK（3 条基线误报，EXIT=0）。
- `entity_nullability_audit.py --check`：OK（3 条基线不一致，EXIT=0）。

## 五、门禁（容器 `oa4rust-t115-rust`，rust:1.100-bookworm）

| 门禁 | 结果 |
|---|---|
| `cargo fmt --check` | EXIT=0 |
| `cargo check --workspace --all-targets` | EXIT=0（3m54s） |
| `cargo test -p processplatform_assemble_surface` | 全绿：`788 passed`（lib）+ `1+2+1+2+1 passed`（6 个集成测试），0 failed，12 ignored |
| `field_inventory / row_type / entity_nullability --check` | 均 EXIT=0（见四） |
| `node scripts/check-docs-integrity.mjs` | EXIT=0（58 solutions / 0 失效 / 0 临时产物） |

测试环境说明：仓库内多个 `_real_db` 单测与 `attachment_list_work_gate` 集成测试依赖 `DATABASE_URL` 指向**已迁移**的库。本机 Windows 的 cargo test 因 printpdf MinGW「export ordinal too large」无法编译，改用容器；容器内起一次性 PG（`postgres:16-alpine`，宿主端口 55493，容器名 `t926-verify-pg`），用 `cargo run --bin oa4rust -- --migrate-only` 应用 126 条迁移后再跑，全绿。用完已 `docker rm -f t926-verify-pg`。无 PG 时这些 real_db 测试走 skip（788 passed）；空库未迁移时它们报 `E42P01 relation "pp_c_taskcompleted" does not exist` —— 均属环境依赖，与本改动无关。

## 六、纪律

- 只动 `processplatform_assemble_surface` 一个 crate 的源码 + 一份快照 + 本 note。
- 未碰 `.local_keys`、未 git add/commit/push、未动其它子项目。
