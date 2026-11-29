# R645 message 两 consumed 端点身份盲写真修复审计

## 结论

沿用 R643b（t342）甄别判级 P2，本轮为真修复，非新判级、不预支 P1、不降级。
两个端点在 `message_assemble_communicate/src/lib.rs` 同一文件，单次实现同时修完：
`consume_type_type_mockputtopost`（:461）与 `instant_currentperson_consumed_mockputtopost`（:2085）。
原实现仅 `require_session(session)?` 丢弃会话身份，`UPDATE ... SET consumed=true WHERE id=ANY($1)` 无属主谓词，
任意登录者可凭消息 id 跨人篡改他人已读态。修复后逐条取属主 + `require_owner` 门，越权返回 403。

## 锚点（修复前原文）

- `consume_type_type_mockputtopost` :467 `require_session(session)?;` 丢弃身份；:486 `UPDATE x_message SET consumed = true WHERE id = ANY($1)` 无归属谓词。
- `instant_currentperson_consumed_mockputtopost` :2090 `require_session(session)?;` 丢弃身份；:2107 `UPDATE x_message_instant SET consumed = true WHERE id = ANY($1)` 无归属谓词。
- 兄弟正确门 `consume_id_type_type` :505-547：:513 `let Some(sess) = session.as_deref() else { Unauthorized }`，:518-525 取 sender，:530 `require_owner`，:532-538 带归属 UPDATE。
- 属主列证据：x_message 以 `sender` 为 owner（lib.rs:2858-2866 注释）；x_message_instant 以 `person` 为 owner（DDL 063 补列 + INSERT 用法）。
- `shared::middleware::require_owner`（rbac.rs:582-590）：admin 放行；`trim().to_lowercase()` 归一化身份比对；否则 `Forbidden`；fail-closed。
- 路由（routes.rs）：`POST /api/message/assemble/communicate/consume/type/{type}/mockputtopost`、`POST /api/message/assemble/communicate/instant/currentperson/consumed/mockputtopost`。

## 修复内容

1. 两 handler 保留会话：`let Some(sess) = session.as_deref() else { return Err(AppError::Unauthorized); }`，不再丢弃。
2. 首个 UPDATE 前逐条校验：
   - x_message：`SELECT coalesce(nullif(trim(sender), ''), '') AS owner FROM x_message WHERE id = $1`，空/不存在属主 fail-closed。
   - x_message_instant：`SELECT coalesce(nullif(trim(person), ''), '') AS owner FROM x_message_instant WHERE id = $1`，同语义。
   - 每条 `shared::middleware::require_owner(&pool, sess, &owner).await?`，任一越权即 403，全部通过后才执行批量 UPDATE。
3. 原 UPDATE 语句保持不变（先授权后写的顺序门），批量语义与 o2server WrapNumber/WrapBoolean 回传一致。
4. SQL 与回传结构零改；路由、前端、其他 handler 零改。

## 真测试证据（独占 scratch PG，oneshot 直调 pub router）

契约：`tests/r645_message_consumed_owner_fix_contract.rs`（implementation 契约，入库）。
scratch 库经 `shared::migrate::run_migrations` 建表，seed alice/bob/admin + admin 角色 + 两端点 bob/alice 属主行。
连接串使用本地回环与占位口令 `<TEST_HOST>`，无真值入库。

- RED（修复前）：跨人 alice 凭 bob 的 x_message id 请求 → 断言 403 实际 **200 OK** `{"data":{"value":1},"type":"success"}`，已真改库；`test result: FAILED. 0 passed; 1 failed`，EXIT=101。缺陷坐实。
- GREEN（修复后）：五臂全通过，`1 passed; 0 failed`，EXIT=0：
  - 臂① 跨人改 x_message consumed → 403 且 DB 未改；
  - 臂② 跨人改 x_message_instant consumed → 403 且 DB 未改；
  - 臂③ 本人改 → 200 且 consumed 真落库（两表各验）；
  - 臂④ 匿名无会话 → 401 且未写库（两表各验）；
  - 臂⑤ admin 跨人 → 200 且落库（`require_owner` 语义放行，两表各验）；
  - 臂⑥ 源码守卫：两 handler 均含会话保留、取属主、`require_owner`、属主列 SELECT。

## 验证矩阵

| 项 | 命令 | 结果 |
| --- | --- | --- |
| V1 定点 | `cargo test -p message_assemble_communicate --test r645_message_consumed_owner_fix_contract -- --test-threads=1` | EXIT=0，1 passed |
| V2 包级 | `cargo test -p message_assemble_communicate -- --test-threads=1` | EXIT=101，113 passed / 4 failed（写域外基线，见下） |
| V3 fmt | `cargo fmt --check -p message_assemble_communicate` | EXIT=0 |
| V3 clippy | `cargo clippy -p message_assemble_communicate -- -D warnings` | EXIT=0 |

### V2 失败 disclosure（Fail Loud，非本次引入）

包级 4 个失败全部在写域外既有测试，与本次两 handler 无关：
- `security_gate_tests.rs:274` b22_get_writes_gate_lands：scratch 缺表 `relation "x_message_consume" does not exist`（E42P01）。
- `security_gate_tests.rs:620` receive_list_caps_unread_at_200：同一缺表 E42P01。
- `tests.rs:703` r7_mass_create_writes_session_creator：scratch 缺表 `relation "auth_role" does not exist`（E42P01）。
- `tests_generated.rs:1828` r318_m1_custom_create_default_sender_is_self_visible：断言 `left: 500 right: 200`（custom_create 路径，非本次两 consumed handler）。
以上为 scratch 库隔离导致的既有基线失败，不属本轮写域，未据此判失败亦未隐藏。

## 行为变化

- 跨人凭 id 改他人已读态：`200 OK`（原，越权成功）→ `403 Forbidden`（修复后）。
- 本人/管理员改已读态：维持 `200` 且真落库（无回归）。
- 匿名调用：`401`（handler 层），未写库。
- 生产全局认证中间件端到端未验；匿名 401 结论限 handler 层 oneshot，据实披露。

## 完整性指纹（SHA-256，口径分列）

- docSha（本文档全文 sha256）：以提交后 `ops_stat` revision 为准；文档自引用不可内证，故不在此写死。
- runnerSha（契约 `tests/r645_message_consumed_owner_fix_contract.rs` sha256）：22994a2aff245b1ee6612d5631174760b2a8eb8f89e80d00cee3a9073bafb179。
- libSha（审计对象 `src/lib.rs` 修复后 sha256）：fa2414cff1aa986a2565b4293d0891a9334b31bee1e02585bfd8ba20db2f344a。

## 范围外 / 线索移交

同族其他身份盲写端点本轮未触碰；如需甄别另立轮次。路由与前端零改。
