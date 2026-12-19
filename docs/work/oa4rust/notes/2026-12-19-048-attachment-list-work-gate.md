# 附件列表端点补会话/归属门（t491）

- 日期：2026-12-19
- 任务：t491（来源：t490 note §3 记录的既有缺口）
- 范围：`oa4rust/backend/crates/processplatform_assemble_surface`
  （`src/attachment.rs`、`src/tests_u2.rs`、新 `tests/attachment_list_work_gate.rs`）

## 1. 复现（先红，带库）

`attachment_u2_list_work_work_id` 旧签名只有 `(pool, Path(work))`：无会话、无归属校验。
带库探针（旧实现，匿名调用）实测响应原文：

```
无会话必须 401（当前实现直接列出附件元数据）：
{"data":[{"application":null,"completed":false,"createTime":null,"extension":null,"id":null,
  "job":null,"lastUpdatePerson":null,"length":null,"name":"secret.txt","person":null,
  "process":null,"site":null,"type":null,"updateTime":null,"work":"t491-work",
  "workCompleted":null}],"type":"success","date":"2026-12-19 08:52:08","spent":0,
  "size":0,"count":1,"position":0}
```

即任何人只要知道 work id，就能拿到该 work 的附件元数据（文件名等）。

## 2. 修法（对齐既有口径，不新造规则）

同 work 的其它读端点（worklog、work 详情）用的是 `u4_work_read_access`
（`guards.rs:130`：admin ∪ `x_work.creator` ∪ 当前 `x_task.person`）。附件列表直接复用：

```rust
pub async fn attachment_u2_list_work_work_id(
    pool: Extension<Pool>,
    session: Option<Extension<shared::session::Session>>,
    axum::extract::Path(work): axum::extract::Path<String>,
) -> Result<Json<ActionResult<Value>>, AppError> {
    // t491：与同 work 的其它读端点同口径：无会话 401、无关会话 403。
    let session = u4_require_session(session)?;
    let client = shared::db::acquire(&pool).await?;
    u4_work_read_access(&pool.0, &client, &session, &work).await?;
    drop(client);
    u2_att_list_work_with_files(&pool, &work).await
}
```

状态码与同族一致：无会话 401 `Unauthorized`；无权限 403 `Forbidden`。

## 3. 测试（`tests/attachment_list_work_gate.rs`，带库）

- ① 无会话 → `Err(Unauthorized)`；
- ② 无关会话 `t491-stranger` → `Err(Forbidden)`；
- ③ 发起人 `t491-creator`（x_work.creator）→ 200 且返回 `secret.txt`；
- ④ 当前办理人 `t491-handler`（x_task.person）→ 200 且返回 `secret.txt`。

**GREEN**：`test attachment_list_work_requires_session_and_work_access ... ok`（1 passed）。

**注入反证**：把门临时换成 `let _ = session;` 后
`panicked ... 无会话必须 401：None`（FAILED）；还原后
`restored_sha256=942E9C0D8CE34DA8EC672ED9742902791611D79308B3902E6BFF10D17C33EE5A matches_original=True`。

## 4. 同 crate 其它 attachment 端点（只列，不扩面）

- **同类（按业务 id 列附件）仍未加门**：`attachment_u2_list_job_job`（:10）、
  `attachment_u2_list_workcompleted_work_completed_id`（:26）、
  `attachment_u2_list_workorworkcompleted_flag`（:34）。
  它们拿到的是 job / workcompleted / flag，而现有 `u4_work_read_access` 只接受 work id
  ⇒ 要对齐必须先定「job→work、workcompleted→work」的映射规则，属任务里说的「新造规则」，
  本轮不做，留待拍板。中间件层它们仍需会话（`/processplatform/...` 是 Authenticated 档）。
- 其余附件端点（按 id 下载/预览/上传/复制等）不是「按 work 列元数据」这一类，各有各的门/用途，
  本轮不扩面。

## 5. 既有测试的同步（都是被新契约直接影响的守卫）

| 文件 / 用例 | 改动 |
|---|---|
| `src/tests_u2.rs::u2_attachment_list_routes_reachable` | `/attachment/list/work/work-1` 现在是**先过会话门** → 期望从 503 改为 401（另两族仍 503）；注释写明 |
| `src/tests_u2.rs::t194_attachment_work_list_merges_x_file_rows_real_db` | 原来只种附件/文件/表单数据，没有 x_work 行 → 新门下 403。改为给三条 work 建 `creator=owner` 的 x_work 行（`ON CONFLICT DO UPDATE`），并在首尾清理里加 `DELETE FROM x_work WHERE id LIKE 't194-%'`。用例本身的断言（x_file 合并/去重/忽略不存在 id）一字未改 |

全量复跑：lib **784 passed / 10 ignored**，集成 1/2/1/2/1 全 ok，0 failed。

## 6. 门禁（exit code）

| 命令 | 结果 |
|---|---|
| `cargo +1.100.1 test -p processplatform_assemble_surface`（Linux 容器 + 一次性 PG 55466，已删） | 0 |
| `cargo +1.100.1 fmt --check` | 0 |
| `node scripts/check-docs-integrity.mjs` | 0 |

## 7. 限制

- 只修了「work id 可直接判定」的这一支；job/workcompleted/flag 三支需要映射规则，未做。
- 未在浏览器里点过；测试是 handler 级 + 路由可达性级。
