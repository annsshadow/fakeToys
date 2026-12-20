# 登录用户枚举修复：统一 200 通用信封 + dummy bcrypt（t659）

- 日期：2026-12-20（工作树取证时间：2026-12-19）
- 范围：`oa4rust/backend/crates/auth/src/lib.rs` + 本 note（并追加更新 note 079 的结论表）。
- 前序：t656 续审确认了枚举面（note 079）。

## 1. 缺陷（修复前）

| 分支 | 状态码 | 是否跑 bcrypt | 响应体 |
|---|---|---|---|
| 用户不存在（`query_one` 失败被 `map_err(|_| AppError::Unauthorized)`） | **401** | **否**（快速返回） | 错误信封（与其它分支不同） |
| 口令错误 | 200 | 是（60–100ms） | `{...,"error":"invalid credentials"}` |
| 账户锁定 | 200 | 否 | 同上通用文案 |

⇒ 「401 vs 200」与响应耗时都能区分账号是否存在。

## 2. 修复

1. `query_one` → **`query_opt`**：
   - 真 DB 错误 → `AppError::internal_with_source(...)`（**500**，不再伪装成 401）；
   - 无行 → 对固定 dummy 哈希跑一次 `password::verify_password_async`（与正常路径同 cost），再返回通用信封。
2. `dummy_password_hash()`：`OnceLock` 懒生成 `{bcrypt}` + `bcrypt::hash(..., BCRYPT_COST)`，首次未命中多付一次 bcrypt，之后与正常校验同开销。
3. 新增 `invalid_credentials_response()` 作为**唯一失败出口**，空凭据 / 锁定 / 用户不存在 / 口令错误四个分支全部改用它 ⇒ 状态码与响应体**由构造保证相同**。

## 3. 测试（auth crate，不依赖数据库）

- `t659_enumeration_tests::dummy_password_hash_really_runs_bcrypt`：dummy 哈希必须是 `{bcrypt}$2...` 形态、对任意口令不匹配、且 `bcrypt::verify` 耗时 ≥5ms（证明真的跑 bcrypt，不是秒过的假哈希）。
- `t659_enumeration_tests::invalid_credentials_envelope_is_uniform`：统一出口必须是 **200**（不是 401）、含 `invalid credentials`、不带 data。

## 4. 注入反证

把统一出口改回旧的 401：

```
before BB7E03E79A3DBCD0D29B319EC077FBB1E584B414488B4D13E1E6A486838E1B0C
test ...invalid_credentials_envelope_is_uniform ... FAILED
assertion `left == right` failed: 必须 200，不是 401
test result: FAILED. 1 passed; 1 failed        INJECTED=101
after  BB7E03E79A3DBCD0D29B319EC077FBB1E584B414488B4D13E1E6A486838E1B0C
sha256_equal=True；还原后 2 passed            RESTORED=0
```

## 5. 门禁退出码

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo +1.100.1 fmt --check` | 0 | 无 Diff |
| `cargo +1.100.1 check --workspace --all-targets` | 0 | Finished 46.13s |
| `cargo +1.100.1 clippy -p auth --all-targets -- -D warnings` | 0 | 无告警 |
| `cargo +1.100.1 test -p auth --lib` | 0 | 114 passed / 3 ignored |
| `node scripts/check-docs-integrity.mjs` | 0 | 失效 0 |

## 6. 未验证

- 没有带库跑「不存在用户 vs 错误口令」的真实 HTTP 对比：本轮用**结构性证据**（四个分支共用同一出口函数）代替；带库 e2e 可在下一轮补。
