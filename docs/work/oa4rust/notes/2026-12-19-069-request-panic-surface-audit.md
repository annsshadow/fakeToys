# 请求路径 panic 面审计：handler 内 unwrap / 索引 / 解析（t603）

- 日期：2026-12-20
- 范围：`oa4rust/backend/crates/*/src` 里被真实路由挂载的 handler
- 结论：**未发现可由请求数据触发的 panic；零代码改动**（本 note 之外未写仓库）。

## 1. 方法（脚本，可复现）

1. 从真实路由表 `mcp_server/src/generated_routes.rs` 取全部 handler（**2437** 个）。
2. 对每个 handler 做括号配对取函数体，扫描 `unwrap()/expect(/unreachable!/panic!/parse().unwrap()/[n]/[ident]`。
3. 剔除常量类：`lock()/read()/write()/borrow()` 的 unwrap、`unwrap_or*`、`HeaderValue::from_static`、`Regex::new`，以及上下文里含 `to_value` 的 serde 序列化 expect。
4. 剩下 32 条逐条读上下文判定。

统计：原始候选 **261 个 handler / 281 处**，其中 `expect(` 255、`[0]` 9、`.unwrap()` 8、`nodes[*]` 5、`[1..3]` 4。

## 2. 判定表（32 条非序列化候选）

| 类别 | 例子（handler → file:line） | 判定 |
|---|---|---|
| DTO 序列化 expect（22 条） | `custom_list` organization_core_entity:367、`dict_update` general_core_entity:284、`attendanceadmin_id` attendance_assemble_control:536 … | **安全**：`serde_json::to_value(<plain DTO>)` 对纯字段结构不会失败；失败即 panic 也跟请求数据无关 |
| check-then-unwrap（2 条） | `serialnumber_u2_create` serialnumber.rs:196（先判 `serial.is_none()`）、`workcompleted_u2_shift_time` workcompleted.rs:680（先判 `adjust.is_none()`） | **安全**：守卫先于 unwrap；缺参走 `ActionResult::error` 而非 panic |
| 索引来自自建索引集（1 个 handler，5 处） | `departments_tree` u2_org.rs:1586 `nodes[i] / nodes[c] / nodes[p]` | **安全**：`i/c` 来自 `0..nodes.len()`，`p` 来自已存在 id 的索引表 |
| 固定长度数组索引（1 个 handler，4 处） | `empowerlog_create` endpoints_attr.rs:537 `required[0..3]` | **安全**：`required` 是固定 4 项的局部数组 |
| 响应构造 unwrap（2 条） | `anonymous_file_id_download` file_assemble_control:818（Response builder）、`complex_top` file:198（`to_value(&response).unwrap().as_object().unwrap()`） | **不属请求输入面**：前者 header 值来自库里的文件名，后者来自内部 response 形状；若为 None 是数据/实现问题，不是恶意请求构造。如实记录，不改 |

## 3. 「parse().unwrap() / 路径参数解析」

全扫描里**没有** `Path<...>` / `Query<...>` 参数上的 `parse().unwrap()`（axum 的类型提取失败会返回 400，不会 panic）。也没有发现由请求数组长度决定的切片索引。

## 4. 限制

- 审计是词法 + 人工上下文判定，不是 Rust 的 panic 数据流分析；宏展开的 handler 体不在覆盖内（见 note 066/067 的同类限制）。
- 未跑 fuzz；判据是「构造边界请求能否 panic」，本轮以源码证据 + 既有测试为准。

## 5. 门禁

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 check --workspace --all-targets` | 见任务回报 |
| `cargo +1.100.1 clippy --workspace --all-targets -- -D warnings` | 见任务回报 |
| `cargo +1.100.1 fmt --check` | 见任务回报 |
| `node scripts/check-docs-integrity.mjs` | 见任务回报 |

未碰 `.local.keys`，未 git add/commit/push。
