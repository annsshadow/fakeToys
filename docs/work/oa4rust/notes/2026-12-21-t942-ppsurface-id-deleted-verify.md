# t941 pp_assemble_surface IdDeletedRow 契约容器内验证（t942）

- 日期：2026-12-21
- 背景：t941 在 `processplatform_assemble_surface` 替换 4 处 `id,deleted`（attachment 常量 `true` ×2、attachment/snap `n > 0` ×2）并写了契约，但本机测试二进制链接失败（printpdf MinGW `export ordinal too large: 78491` 已知问题），无法 GREEN/注入。本轮在 t930 用过的容器里补 GREEN + 注入臂。
- 纪律：不改产品代码（仅注入-还原），未碰 `.local.keys`，未做 git 操作。

## 1. 环境

| 项 | 值 |
|---|---|
| 容器 | `oa4rust-t115-rust`（**Up 2 days**，仍可用） |
| 镜像 | `rust:1.100-bookworm` |
| 挂载 | `D:/WORKSPACE/fakeToys` → `/workspace`（RW，bind） |
| cargo | `/usr/local/cargo/bin/cargo` → `cargo 1.100.1 (3acc79c0c 2026-11-05)` |
| 离线 | `CARGO_NET_OFFLINE=true`，`bash -c`（非 login；`bash -lc` 会重置 PATH 报 cargo not found） |
| 命令前缀 | `docker exec oa4rust-t115-rust bash -c 'cd /workspace/oa4rust/backend && CARGO_NET_OFFLINE=true /usr/local/cargo/bin/cargo test -p processplatform_assemble_surface --lib id_deleted'` |

契约测试名（4 个，`dto::id_deleted_row::dto_contract_tests::*`）：
`id_deleted_row_serializes_exactly_two_keys` / `id_deleted_row_false_stays_bool` / `id_deleted_row_used_once_per_site` / `id_deleted_row_literal_passes_handler_values`。过滤器 `id_deleted` 精确命中这 4 个。

## 2. GREEN（基线）

```
running 4 tests
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_used_once_per_site ... ok
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_false_stays_bool ... ok
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_serializes_exactly_two_keys ... ok
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_literal_passes_handler_values ... ok
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 803 filtered out; finished in 0.02s
```

- 退出码：**0**（GREEN）。
- stderr：`Compiling processplatform_service_processing` / `Compiling processplatform_assemble_surface` → `Finished test profile … in 1m 35s`（首次容器编译）。

## 3. 注入臂（把第一处 deleted 改错 → 契约精确红）

- 注入点：`attachment.rs:182`，第一处常量 `true`：`IdDeletedRow { id, deleted: true }` → `IdDeletedRow { id, deleted: false }`（带 DELETE 语句上下文，确保只改这一处）。
- 注入后原文：

```
running 4 tests
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_used_once_per_site ... ok
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_false_stays_bool ... ok
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_serializes_exactly_two_keys ... ok
test dto::id_deleted_row::dto_contract_tests::id_deleted_row_literal_passes_handler_values ... FAILED
thread 'dto::id_deleted_row::dto_contract_tests::id_deleted_row_literal_passes_handler_values' panicked at crates/processplatform_assemble_surface/src/dto/id_deleted_row.rs:92:30:
attachment.rs: IdDeletedRow 字面量形状不认识：id, deleted: false
test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 803 filtered out; finished in 0.03s
error: test failed, to rerun pass `-p processplatform_assemble_surface --lib`
```

- 退出码：**1**（精确红；仅目标契约失败，其余 3 个仍 ok）。证明 `id_deleted_row_literal_passes_handler_values` 确实钉住「常量 true×2 / n>0×2」的字面量形态、可被证伪。

## 4. 还原 + 零漂移

- 还原 `attachment.rs:182` 为 `deleted: true` 后：
  - 注入前 SHA256 `A0068569A39EBE5D46BA9A93363ED43A7C5276305E7C1FE628FF826FBDAAE4EC`
  - 还原后 SHA256 `A0068569A39EBE5D46BA9A93363ED43A7C5276305E7C1FE628FF826FBDAAE4EC`
  - **SHA_MATCH=True**（字节级一致，零漂移）。
- 还原后重跑同一命令：`running 4 tests` → **4 passed; 0 failed; 803 filtered out; finished in 0.02s**，退出码 **0**（恢复 GREEN）。

## 5. 结论

t941 在 `processplatform_assemble_surface` 的 IdDeletedRow 契约，容器 `oa4rust-t115-rust`（`rust:1.100-bookworm`）内 **GREEN 4/4 已实测**，并完成 **注入臂精确红 + SHA256 还原零漂移 + 还原后重跑 GREEN**。t941 note §2「本机无法执行、待 CI 验证」的缺口已由本轮补齐：契约有效且可证伪。本机 printpdf MinGW 链接问题依旧（既有环境问题），本轮不改代码、不动其它文件。
