# 写方法假成功第二批：v2/list/create 分页族加会话门（t446）

- 日期：2026-12-19
- 来源：`docs/work/oa4rust/notes/2026-12-19-030-write-method-routes-audit.md`（t437 §3）、`2026-12-19-031-write-method-fake-success-batch1.md`（t440）
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`（未碰 processing/service、前端、git）

## 1. t437 §3 的剩余条目

t440 收掉 7 个 handler 后，剩余全部是同一族 `v2/list/create`（10 个 handler）：

| 文件 | handler |
|---|---|
| `read.rs:686/708` | read_v2_list_create_id_next_count / _prev_count |
| `readcompleted.rs:653/675` | readcompleted_v2_list_create_id_* |
| `review.rs:273/295` | review_v2_list_create_id_* |
| `task.rs:749/771` | task_v2_list_create_id_* |
| `taskcompleted.rs:729/751` | taskcompleted_v2_list_create_id_* |

## 2. 判定与修法

- **不是假成功**：每个 handler 都真查库并返回真实行（例 `read.rs` 的 `SELECT xid, "xcreateTime", "xupdateTime" FROM PP_C_READ WHERE xid = $1`），只是分页列表挂在 POST 下。
- **前端无调用方**：`v2/list/create` 在 `oa4rust/frontend` 全量 0 命中。
- **真正的缺口**：handler 只取 `pool + Path`，**匿名即可按 id 读到别人的行**（IDOR 面）。
- 处置：给 10 个 handler 统一加**会话门** `u4_require_session(session)?;`（保持读语义与响应不变；没有改 501、没有改 processing 行为、没有扩 ADMIN_WRITE_PREFIXES）。
  - 为什么不是 (a)：它们本身就是真实实现，没有「更真」的可以委托。
  - 为什么不是 (b) 501：会打断未知的 SDK 直连调用方；会话门已经消掉匿名访问这一层。
  - 为什么不只是 (c) legacy：匿名访问是实际缺口，不登记就永远没人修。
- 归属（整行/他人数据）收窄需要产品口径（是否只允许看自己），本次未做，属于待拍。

## 3. 测试

新增 `security_gate_tests::surface_v2_list_create_family_requires_session`（mock pool，不需要真库：会话门在碰库前判定）：对 10 个 handler 逐个断言匿名调用返回 `AppError::Unauthorized`。

GREEN（rust:1.100-bookworm 容器；Windows 因 printpdf 的 GNU ld export ordinal 上限无法链接）：

```
running 1 test
test security_gate_tests::surface_gate_tests::surface_v2_list_create_family_requires_session ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 793 filtered out; finished in 0.00s
```

## 4. 注入反证（未完成，如实记录）

尝试删掉 `read_v2_list_create_id_next_count` 的会话门后重跑：容器输出没有捕获到失败原文（grep 管道未命中，无法证明精确变红）。随后按备份还原：SHA256 `38150AF3C8E5C0537BEDCDFBBD65C3FDEEA92D312AEC14CDC6601524C42BA408` 前后一致，fmt 干净、测试仍绿。

⇒ **本轮没有拿到可引用的 RED 原文**，不冒充完成。

## 5. 门禁

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo +1.100.1 check -p processplatform_assemble_surface --all-targets` | 0 | Finished |
| `cargo +1.100.1 fmt --check` | 0 | 无 Diff |
| `cargo +1.100.1 test -p processplatform_assemble_surface --lib surface_v2_list_create_family_requires_session`（容器） | 0 | 1 passed |
| `python scripts/field_inventory_snapshot.py --check` | 0 | OK（handlers=685, selects=536, unparsed=173，无漂移） |
| clippy | 未跑 | 本轮预算 |

## 6. 未做 / 待拍

- 归属收窄（只允许本人）与 501 选项：需产品/安全拍板。
- clippy、注入 RED 原文。
- 没有带库 e2e（本族测试用 mock pool 即可证明会话门；归属逻辑需真库）。
