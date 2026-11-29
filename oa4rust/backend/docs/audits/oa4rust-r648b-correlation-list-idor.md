# R648b correlation_service_processing list_correlations 身份盲读甄别

## 结论
可达真缺陷 1 项：**P2** — 任意登录用户只需把路径 `{personId}` 换成他人 ID，即可读取该人全量身份关联（含 `targetId`/`creator`）。会话存在是门槛，但身份不参与授权。

## 锚点（真父 HEAD 6853162f0e 逐行读实）
- `oa4rust/backend/crates/correlation_service_processing/src/lib.rs:112-124` `list_correlations(pool: Extension<Pool>, Path(person_id): Path<String>)` 签名无 session；:116-124 SQL `SELECT id, person_id, target_id, "type", creator, create_time FROM x_correlation WHERE person_id = $1 ORDER BY create_time DESC`，`$1` 即路径任意 person_id，无归属谓词；:126-162 回传 id/personId/targetId/type/creator/createTime，:164-169 legacy_success 全量。
- 兄弟正确范本（同文件）:172-181 `CORRELATION_READ_OWNER_PREDICATE = (NULLIF(BTRIM(person_id),'')=$2 OR NULLIF(BTRIM(creator),'')=$2 OR EXISTS admin)`，`$2`=会话 person_unique；:184-200 `get_correlation` 有 `Option<Session>`、:191 `let Some(Extension(sess))` 否则 Unauthorized、:197 `WHERE id=$1 AND 谓词`。**同表详情读有归属门，列表读无门，确属遗漏。**
- 写端点 :260/:293/:327/:354 与 u2.rs 写族全 require_admin；person_id 经兄弟谓词确认为真实隔离键（非 R646a 无语义字段）。
- 可达：路由 lib.rs:407 `GET /api/correlation/service/processing/list/{personId}`；主路由 `backend/src/lib.rs:164` merge，:227-230 auth_middleware（匿名 401）。SDK `frontend/packages/apis/src/index.ts:371 serviceList(personId)` 真传该参数；`ProcessWork.vue:2780` 仅冒烟探针 `list/0`（可见性有限，据实披露）。

## 台账避重
- `2026-10-14-security-audit-round4.md:2114-2116` 记 "correlation 读侧 IDOR 未动：list_correlations(...)、get_link、get_correlation ... 身份关联表可读是情报面，下一批同题收"：`get_correlation` 已在批次 7 修复（`security_gate_tests_idor_b7.rs`），唯 `list_correlations` 遗漏。该行为宽泛风险行、未复核，本次据实披露并作专项甄别。
- `docs/ops/current-state.md` 对 `list_correlations/service/processing/list/correlation.*盲读` grep 0 命中；:5641/:5643 R615/R616 覆盖 `correlation_core_entity::delete_by_id`（另一 crate/另一表 `x_corr_c_correlation`），audits 目录仅 r615b/r616b delete IDOR 两篇，无 list_correlations 专项。增量价值成立。

## oneshot 真测（独占 PG， evidences in gitignored test-results）
自建 PostgreSQL:16（<TEST_HOST>:<PORT>，口令由环境变量注入，不入库），直调 pub handler：`cargo test -p correlation_service_processing --test r648b_correlation_list_idor_audit -- --nocapture` → EXIT 0，2 passed / 0 failed。决定性输出：
- `R648B_ARM1_CROSS_PERSON_READ=1 count=2 target_id_leaked=1 creator_leaked=1`：alice 会话仅换路径 personId=bob → 读到 bob 两条关联，含 targetId/creator 真回显。
- `R648B_ARM2_SIBLING_GET_FORBIDDEN=1`：同 id 走兄弟 `get_correlation`（带 alice 会话）→ Forbidden，坐实 person_id 为真隔离键。
- `R648B_ARM3_OWNER_AND_ADMIN_GET_OK=1` / `R648B_ARM4_OWNER_LIST_OK=1`：本人/admin 读本人关联、本人 list 正常（反臂，非全端点皆坏）。
- `R648B_SOURCE_GUARD=list_no_session=1 where_person_id_only=1 sibling_predicate_present=1`：list 无 session / WHERE person_id=$1 无归属谓词 / 兄弟谓词常量存在。
- `R648B_UNAUTH_APP_LAYER=401`：裸请求经 router+auth_middleware oneshot → 401（据实说明：生产匿名经全局中间件拦截）。

## 行为变化与危害
修复前：登录用户枚举/获知他人 personId 即可拉取其全部身份关联映射（targetId/creator），构成跨人情报面；写侧有 admin 门，读侧详情有归属门，唯列表遗漏。修复后（建议）：`list_correlations` 接收 `Option<Session>`，套用 `CORRELATION_READ_OWNER_PREDICATE`（person_id=会话人 OR creator=会话人 OR admin），空归属 fail-closed。

## 三分裁决
- 可达真缺陷 P2 ×1：换路径跨人读全量关联，person_id 经兄弟谓词确认真隔离键、前端 SDK 真传该参数；需登录+需知目标 personId+纯读无写+非凭据泄露 → 不判 P0/P1；前端主要冒烟探针可见性有限但端点可达回显完整 → 不降 P3。
- 不可达 L1：0。
- 正常 3 类：匿名 401（auth_middleware）；本人/admin 读本人关联正常；published/公开类不适用（本端点全局数据按 person 隔离，属主/admin 经兄弟门可读）。

## 校验口径（据实分列）
- docSha：按本文件最终字节计算（提交后回填）。
- runnerSha：`a2d598faa530cf4bf1e5f07b651c1a8f4398fe6bdaeef233d10fbd3dd72d4aa5` = `sha256(JSON.stringify(meta))`，meta 含 task/round/handler/head/fixture_sha/log_sha/verdict/leak，口径与文档字节 sha 不同、不可由文档复算。
- 夹具 sha `aa797021bbf100b0a04929c69f6867a7299a98ff0a1df6ecbc71cfffd132b23b`、oneshot 日志 sha `aff5f4416963d25d7eb124d574f1b97fd56612a1c040b0a4a1f63ab6deeb65b2`，均已移入 gitignored `oa4rust/test-results/`，源码树零残留。
- 零真值：连接串/口令/域名/IP/测试身份 ID 均以占位符表示，LEAK=0。未跑 GUI（纯后端 oneshot 甄别，据实披露）。
