# R656 P1 真修复审计：匿名头像盲读 icon::get 会话身份门 + 双锁收敛

- 轮次：R656（台账 §655 后）
- 判级：P1（沿用 R655d/t391「匿名头像盲读」甄别结论，非新判级）
- 基线 HEAD：`6c290ccdb4fe5c45ed908272cd1a0d69fc1afd4e`
- 分支：`opt1000/oa4rust-pc-ai-refactor`
- 类型：真修复（两层），写域精确 6 文件，零外溢

## 1. 漏洞根因（读码定稿）

handler `oa4rust/backend/crates/personal/src/icon.rs` 的 `get`：

- 原签名仅 `Extension<Pool>` + `Path<String>`，无 Session/HeaderMap，匿名可达。
- 原 SQL `SELECT icon FROM auth_person WHERE (unique_id=$1 OR name=$1 OR id=$1) AND locked=false AND deleted_at IS NULL`，仅按路径参数三键枚举，无归属谓词。
- `Some(r)` 分支无条件回显 `icon` base64 + `exists`。

匿名双锁链（两把锁同时打开，全栈早退放行、不插 Session）：

- `constants.rs:86` 将 `/api/organization/assemble/personal/icon/{person}` 列入 `AUTH_EXEMPT_PATHS`；`constants.rs:503` 将 `/api/person/icon` 列入 `AUTH_EXEMPT_PREFIXES`。
- `rbac.rs:218` 与 `:240-243` 将两条 icon 读路径注册为 `PermissionLevel::Public`。
- `token.rs:151-153` 双锁早退：`is_auth_exempt && is_registry_public → next.run(request)`，无凭据不返回 401。
- 生产 `backend/src/lib.rs:222-247` 真实挂载 `auth_middleware` + `authorize_middleware`；两路由 `personal/src/lib.rs:209` / `:396` 均指向 `icon::get`。

R655d/t391 全栈探针已坐实：匿名零凭据可读任意在册用户头像 base64，三键可枚举批量 harvest，判 P1。

## 2. 修复（两层，缺一不可）

第一层 handler 身份门（`icon.rs`，决定性）：

- 签名加 `Extension<SessionManager>` + `HeaderMap`。
- `extract_token_from_headers` + `validate_session`：无 token / 失效 → `AppError::Unauthorized`（401）。
- SQL 改 `SELECT icon, id, unique_id`，保留三键枚举语义与 `locked=false AND deleted_at IS NULL` 谓词。
- `Some(r)` 分支取 `target_unique`/`target_id`：`session.person_unique` 与两者均不等且非 admin → `AppError::Forbidden`（403），fail-closed，不回显 canary。
- 三键查询语义保留；本人读自己、admin 读他人均放行。

第二层双锁精确配对收敛（`constants.rs` + `rbac.rs`，消除匿名设计标记）：

- 删 `constants.rs:86` 别名通配豁免与 `:503` `/api/person/icon` 前缀豁免。
- `rbac.rs:218`/`:240-243` 两处 `Public` → `Authenticated`；同步测试断言函数 `defaults_person_password_requires_auth_but_icon_is_public` → `defaults_person_password_and_icon_require_auth`，期望 `Public` → `Authenticated`。
- 豁免⟺Public 成对改，避免 `exempt_authorize_parity` 失配。

surgical 保持不动：`constants.rs:87/:88`（`/api/organization/assemble/personal/person/icon` 写路由别名）与 `rbac.rs:244-247`；自服务 GET/PUT `/api/person/icon`（无 `{person}`）、`/api/person/icon/upload` 写路由；前端零改。

## 3. 决定性 RED → GREEN（HEAD 全程未变）

- 独占 PG 容器，端口 `<PORT>`，连接串 `postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/<DB>`（占位，0 真值）。
- 探针：`oa4rust/backend/tests/r656_anon_icon_owner_fix_contract.rs`，全栈 `create_app` 挂真实中间件链 + `send_request` oneshot，seed 三用户（本人 / 他人头像 canary `R656_BOB_ICON_CANARY_BASE64` / admin）。
- 七臂：匿名旧径 401、匿名别名 401、跨人三键 403 且无 canary、本人 200 回显本人头像、admin 200 回显 canary、别名跨人 403、源码守卫。
- GREEN（修复版）：`cargo test --test r656_anon_icon_owner_fix_contract` → 1 passed / 0 failed，`REAL_EXIT=0`。
- RED（写真父 HEAD 源码）：`git stash` 保存修复版 → checkout 写真父 → 同一探针 `FAILED`，`tests/r656_anon_icon_owner_fix_contract.rs:94` 断言：`ARM1 匿名旧径须401 body={"count":0,"data":{"exists":true,"icon":"R656_BOB_ICON_CANARY_BASE64"},...} left:200 right:401`，`RED_EXIT=101`。
- 恢复（`git stash pop`）→ 复跑 GREEN 1 passed / 0 failed `GREEN_EXIT=0`。修复版 SHA 恢复后核对一致。

## 4. 三 verify（据实，Fail Loud）

- V1 定点契约：`cargo test --test r656_anon_icon_owner_fix_contract` → EXIT0（RED/GREEN replay 已两次 GREEN）。
- V2 包级 `cargo test -p personal -p shared` → `V2_EXIT=101`，30 passed / 8 failed。8 个失败均为写域外 personal 既有测试并行 DB fixture 竞争：`E23505 duplicate key pg_type_typname_nsp_index (auth_person)` 与 `E23502 null value in column "id" of relation "auth_person_role"`（`crates/personal/src/tests.rs:519/:687`）。非本次引入；定点契约与 shared 测试全绿，未静默跳过。
- V3 `cargo fmt --check` + `clippy -D warnings`：写域精确口径 `rustfmt --edition 2021 --check`（icon.rs/constants.rs/rbac.rs/契约）→ `FMT_EXIT=0`；`cargo clippy -p shared --lib -- -D warnings` → `CLIPPY_EXIT=0`。写域外预存 `clippy -p personal -p shared --all-targets` 因依赖 `crates/auth/src/lib.rs:529 redundant closure`（既有 lint）`EXIT=101`，非本次引入，据实披露。
- 未跑 GUI（后端真修复，全栈 oneshot 全栈链替代），据实披露。

## 5. SHA 口径（复算）

- 源码 SHA（三源码分别，提交版 `ops_stat revision`）：
  - `icon.rs`：`0cf10099c82349e9f8c3454bae5332953f1980e1b6d82f9511f90243b34c53fb`
  - `constants.rs`：`bd437bcc7b51284edba23b3fa47b0985df56b2976f313902892b34916f6ae99a`
  - `rbac.rs`：`4060a7a44f8a1bcf4decf4c20e1957a48963e4537449d3c4613becf5c7619776`
- runnerSha（契约 `tests/r656_anon_icon_owner_fix_contract.rs`，8092 字节）：`02480d302f1e3f91ab2f0de4847fb800c384771d6f28934f0ec1c52598e5eb7a`。
- docSha 口径 = 本文件提交版本体字节 SHA256（`ops_stat revision`），自引用以提交版为准，具体值见交付报告复算。

## 6. 脱敏与清理

- 全文 0 真值：主机名/端口/账号/口令/DB 名用 `<TEST_HOST>`/`<PORT>`/`<USER>`/`<PASS>`/`<DB>` 占位，头像 canary 为占位串。`LEAK=0`。
- 交付后：独占 PG 容器即清，HEAD 全程未变，无临时探针残留（契约入库），工作树仅写域 6 文件 + 他人 6 未跟踪目录。
