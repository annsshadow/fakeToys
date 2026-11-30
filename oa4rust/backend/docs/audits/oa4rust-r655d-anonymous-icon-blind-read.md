# R655d 匿名头像盲读甄别（P1）

- 轮次/任务：R655d / t391（验证型甄别·零源码改）
- 甄别对象：`crates/personal/src/icon.rs` 的 `icon::get`（两条路由均指向它）
- 判级结论：**P1（维持候选，独立裁决后不升不降）**
- 说明：本轮仅新增本审计文档，未改任何源码/配置/测试；临时探针仅用于取证，不入库。

## 1. 缺陷描述

`icon::get` 是无 Session 参数的公开 handler，SQL 按 path 段的 `unique_id / name / id` 三键枚举 `auth_person.icon`，回显头像 base64 与 `exists`。两条路由均挂载它：

- `crates/personal/src/lib.rs:209` `.route("/api/person/icon/{person}", get(icon::get))`
- `crates/personal/src/lib.rs:396` `.route("/api/organization/assemble/personal/icon/{person}", get(icon::get))`

其中匿名路径 `/api/organization/assemble/personal/icon/{person}` 同时满足两把匿名放行锁，生产全栈链下无需任何凭据即可读取任意在册用户的头像数据。与 R655b 已判 P2 的 `avatar::get_icon`/`person_get_icon`（需登录）本质不同。

## 2. 源码锚点（逐行核实）

- `crates/personal/src/icon.rs:25` `pub async fn get(pool: Extension<Pool>, Path(person): Path<String>) -> Result<Json<ActionResult<Value>>, AppError>`：无 Session 参数；注释 :21-24 自称"公开接口，无需认证，支持按 unique_id/name/id 查询"。
- :32-35 SQL `SELECT icon FROM auth_person WHERE (unique_id = $1 OR name = $1 OR id = $1) AND locked = false AND deleted_at IS NULL`，仅绑 `&[&person]`，无任何归属/身份谓词。
- :40-48 `Some(r)` 分支 `icon_str = icon.unwrap_or_default(); exists = !icon_str.is_empty()`，回显 `{"icon": icon_str, "exists": exists}`；:50 `None` 返 `ActionResult::error("用户不存在")`。
- 兄弟写接口 upload@:58-63 需 `SessionManager`+`resolve_current_person_unique`，读写不对称。
- 匿名豁免：`crates/shared/src/middleware/constants.rs:86` 将 `/api/organization/assemble/personal/icon/{person}` 列入 `AUTH_EXEMPT_PATHS`；路径别名 `contract_alias.rs:60` 映射该路径→`/api/person/icon/{person}`。

## 3. 匿名可达性：双锁证据链（逐行核实，两把锁都开）

1. **豁免通配命中**：`middleware/security.rs:91-104` `path_matches` 对 `{param}` 段按通配匹配任意单段；:143-158 `is_auth_exempt` 将含 `{person}` 的模式归入 wildcard，任意 person 值均命中豁免（不在 blocked 排除表）。
2. **注册表 Public**：`middleware/rbac.rs:218` `register_prefix("/api/person/icon", Public)`、:240-243 `register_prefix("/api/organization/assemble/personal/icon", Public)`；:499-504 `is_registry_public` 取该级别；:777-782 测试断言 `get_permission("/api/person/icon/u-1") == Some(Public)`。
3. **双锁早退放行**：`middleware/token.rs:151-153` `if is_auth_exempt(&path) && (init_window || (!secret_hit && is_registry_public(&path))) { return next.run(request).await; }`——不插 Session、不校验凭据；:157-159 非豁免路径无凭据才 401。
4. **生产挂载**：`backend/src/lib.rs:222-247` `app.layer(... auth_middleware)` + `authorize_middleware`，:105 `.merge(personal::router(...))`；`main.rs:312-315` 同构。`authorize_middleware` 对 Public 亦放行（rbac.rs:538-544）。
5. **匹配精确性**：令牌路径为段级通配（非精确字符串），故 `{person}` 可为任意 unique_id/name/id；豁免只对这一条路径成立，属"设计性公开"误标。

## 4. 真测试（自建独占 PG，全栈 create_app + oneshot，0 真值占位）

- 环境：独占 PostgreSQL 容器（端口占位 `<PORT>`，连接串 `postgres://<USER>:<PASS>@<TEST_HOST>:<PORT>/<DB>`，仅运行时 env 注入，仓库 0 真值）；resh_scratch` 用 migrate 建表，seed 三行（bob 头像置占位 canary、empty 头像空串）。
- 方法：`oa4rust::create_app(pool, SessionManager::with_pool, RateLimiter::new)` 挂真实中间件链，`shared::testing::send_request`（tower oneshot）以 `token = None` 发匿名 GET。
- 结果（**1 passed / 0 failed，EXIT 0**）：
  - ARM1 匿名 GET `/api/organization/assemble/personal/icon/<bob唯一标识>` → **200 success**，`data.icon` 回显头像 canary base64、`data.exists=true`（决定性）。
  - ARM2 匿名旧径 `/api/person/icon/<bob唯一标识>` → **200 success**，同回显（第二条路由同样可达）。
  - ARM3 三键枚举：`unique_id`/`name`/`id` 三种取值匿名请求均 **200** 回显同一头像 canary（批量枚举成立）。
  - ARM4 不存在用户 → 200 `type=error` 信封"用户不存在"（语义澄清，非 exists=false）。
  - ARM4b 存在但 icon 空 → 200 `data.exists=false, data.icon=""`（exists 语义坐实）。
  - ARM5 对照 `/api/personal/detail/<bob>` 匿名 → **401 Unauthorized**（证明匿名放行仅限该公开路径，非全局失效）。
  - 源码守卫：handler 无 Session / 三键 SQL 且无归属谓词 / 回显 icon，全部通过。

## 5. 三分判级

- **支持 P1**：①匿名零凭据即可读（双锁全开，生产全栈真测试 200）；②三键（unique_id/name/id）可枚举，可批量 harvest 在册用户头像；③两条路由均指向同一 handler，攻击面翻倍；④头像属可识别个人数据（PII），批量采集可用于画像/撞库辅助。
- **反方缓解**：①`icon` 默认空串、`exists=false` 时无数据；②SQL 限定 `locked=false AND deleted_at IS NULL`（仅未锁未删用户）；③头像非凭据类高敏数据（不含密码/令牌）；④前端未见跨人消费链（不影响端点被直接请求）。
- **裁决：维持 P1**。缓解项只缩小单条记录的价值，不改变"匿名 + 三键枚举 + 批量可读 PII"的可规模化利用本质；与 R655b（需登录 P2）相比多了零凭据前提，危害上台阶。若后续确认头像为强敏（含身份照片）可再评 P0 相关风险，本轮不硬凑升级。

## 6. 修复建议（本轮不实施）

将 `icon::get` 从 `AUTH_EXEMPT_PATHS` 与 Public 注册表移除并改为需会话 + 自服务归属（仅 `session.person_unique` 命中）或显式授权；保留真正公开场景的独立只读脱敏接口。

## 7. 证据口径与脱敏

- docSha 口径：**本文档提交版整体字节 SHA-256（`ops_stat` revision）**；因无法自写入自身 SHA，以提交后复算为准。
- runnerSha（临时探针 `tests/r655d_anon_icon_probe.rs`，据 meta 分列，不入库）：`7a3ed355e3184e1f3736450ce59d0db3b8a1a28db424ec07b60d788738dafb2c`。
- 全文 0 真值：主机名/端口/账号/口令/数据库名均以 `<TEST_HOST>`/`<PORT>`/`<USER>`/`<PASS>`/`<DB>` 占位；canary 为占位字串非真实数据；LEAK=0。
- **Fail Loud**：未跑 GUI（以全栈 oneshot 真实中间件链探针替代）；前端跨人消费链未坐实（不影响后端端点匿名可达结论）；临时探针与 PG 容器用后即清。
