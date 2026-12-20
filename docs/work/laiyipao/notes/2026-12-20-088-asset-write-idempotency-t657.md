# t657 玩家写资产端点幂等键（升级技能 / 熔炼 / 洗练）

- 日期：2026-12-20
- 范围：`laiyipao/server/`、`docs/work/laiyipao/notes/`
- 任务：t657（attempt 2，来源 t652 盘点推荐第 1 项）

## 结论

给三条玩家写资产端点接上**可选**幂等键：带 `Idempotency-Key` → 24h 窗口内同 key + 同请求 → 重放第一次响应、业务只执行一次；不带 → 老路径零影响（连发两次仍各执行一次）。重复扣费 / 重复扣券 / 重复熔炼是玩家资产损失，这是接入幂等键的直接动机。

**关键决策：复用现有 `admin_idempotency_keys` + `RunIdempotent`，不新建第四套表。** 取证发现仓库已有完整幂等设施（迁移 00027，R86 管理端三写接口 + R135 购买在用），表名是历史命名、机制与调用方无关。新建表会引入两套清理/冲突语义漂移，且 `RunIdempotent` 的同事务查重/执行/记录语义正是本需求。

## 实现

### 服务端幂等方法（新文件 `internal/service/asset_idempotency.go`）

- `UpgradeSkillIdem(ctx, userID, skillID, key, reqHash)`：fn 内 `LoadBuildSnapshotFullOn` → `computePower(beforePower)` → `upgradeSkillTx` → `ComputePowerAfterSkillUpgrade(afterPower)` → `walletInTx`，返回体字段与 handler 老路径逐一对齐（skill_id/level/wallet/power_before/after/power_method/snapshot）。
- `SynthesizeSkillsIdem(ctx, userID, aID, bID, key, reqHash)`：前置校验 + lo/hi 抹平同原方法，fn 内 `synthesizeSkillsTx` → `loadBuildSnapshotFullOn`。
- `WashGemIdem(ctx, userID, gemID, key, reqHash)`：fn 内 `washGemTx(ownTx=false)` → `gemViewInTx`。
- 辅助 `walletInTx` / `tokenBalanceInTx`：tx 内读钱包与 token 余额（energy 按 `LoadWalletReadOnly` 公式投影、不写库），保证 fn 返回体完整可逐字节重放。
- endpoint 编入 uid 做键空间隔离：`player.skill.upgrade:<uid>` / `player.skill.synthesize:<uid>` / `player.gem.wash:<uid>`。
- 只缓存成功；业务失败事务回滚、不留幂等记录（重试干净重来）。

### 共享幂等原语修复（`internal/service/idempotency.go`）—— 本轮发现的真实并发缺陷

- **现象**：`TestSynthesizeSkillsIdemConcurrentExactlyOnce` 20 并发同 key，出现 1 成功 + 部分「材料技能未全部拥有」ErrBadInput，违反「恰好一次 + 其余同结果」。
- **根因**：`RunIdempotent` 原有并发去重只覆盖「INSERT 撞 PK（对方已提交）→ 重查重放」路径。但 fn 内在并发下可能先读到被对方改变的业务前置状态（材料已被另一个请求删掉）而失败 → 事务回滚 → 走不到 INSERT 撞 PK 那步 → 直接上抛 ErrBadInput。
- **修复**：fn 业务失败时，若是可安全重放的业务错误（`isBusinessError`：`ErrBadInput` / `ErrNotFound` / `ErrForbidden`），调用 `replayCommittedResponse` 在 READ COMMITTED 下有限次轮询（20×10ms）重查对方已提交的成功响应并按 `request_hash` 校验后重放。基础设施故障（连接断/超时）不上抛别人结果糊弄，查不到记录如实返回原错误。同 key 换体（hash 不符）绝不重放。
- 这是对所有 `RunIdempotent` 调用方（管理端发币/公告/兑换码 + 购买 + 本轮三端点）通用的正确性修复，非为熔炼特判。

### handler 接入（`internal/httpapi/routes.go`）

- `upgradeSkill`(:705) / `synthesizeSkill`(:767) / `washGem`(:1014) 三处均先 `idemKey(c)`：有 key 走 Idem 方法 + `sendIdempotent`，无 key 走老路径。
- **指纹含 path id**（升级/洗练的 skill/gem id 不在 body 里）：`append([]byte(c.Params("id")+"|"), c.Body()...)`；熔炼 a/b 在 body，直接用 `HashRequestBody(c.Body())`。否则同 key 换技能会张冠李戴重放旧技能响应。

### 客户端（`miniapp/src/api/client.ts`）

- `washGem` / `upgradeSkill` / `synthesizeSkills` 三次意图分别生成 `newIdempotencyKey('gemwash'|'skillup'|'skillmerge')`，复用既有 `request` 的 `idempotencyKey` 选项（含 401 重试复用首请求 key 语义）。

## 测试

- service 层新文件 `internal/service/asset_idempotency_test.go`（9 个）：升级/熔炼/洗练各自的串行重放（资产只变一次、响应逐字节同）、20 并发恰好一次、不同 key 各执行一次；`TestUpgradeWithoutKeyRepeats` 是旧代码红锚点。
- handler 层新文件 `internal/httpapi/routes_asset_idempotency_e2e_test.go`（3 个）：带 key 连发两次升级只升一级且第二次重放、同 key 换技能 409（指纹含 path id）、无 key 两次升到 3 级（旧路径保留）。

### 注入反证（两条，均还原 SHA 一致）

1. **共享原语并发修复可证伪**：把 `if isBusinessError(err)` 改成 `if false && isBusinessError(err)` → `TestSynthesizeSkillsIdemConcurrentExactlyOnce` 3/3 FAIL（`asset_idempotency_test.go:346 worker N 失败：材料技能 1、2 未全部拥有`）。还原后 idempotency.go SHA256 `9B7466948F4827C227FBC7E234CBD565D3E531E35C78BAD6CEEC3AE23A7DB1F5` 前后一致。
2. **handler 指纹含 path id 可证伪**：把 upgrade 的 `fingerprint := append([]byte(c.Params("id")+"|"), c.Body()...)` 改成 `append([]byte(""), c.Body()...)` → `TestE2EAssetIdemUpgradeSameKeyDifferentSkillConflicts` FAIL（同 key 换技能应 409 实际 200，重放了 skill 1 的响应）。还原后 routes.go SHA256 `76DB6DD43C3C947C8C695D1B44CC6E0A744ACE61968808D6B13160D890E4EBD4` 前后一致。

## 门禁与测试输出

| 项 | 结果 |
|---|---|
| `go build ./...` | EXIT=0 |
| `go vet ./...` | EXIT=0 |
| `gofmt -l`（5 个改动文件） | 空输出，EXIT=0 |
| service 定向 `^(TestUpgradeSkillIdem\|TestWashGemIdem\|TestSynthesizeSkillsIdem\|TestUpgradeWithoutKeyRepeats)` | `ok ... 6.729s`（9 passed）EXIT=0 |
| handler 层 3 个 e2e | `ok ... 7.576s`（3 passed）EXIT=0 |
| httpapi 相关全集 `Idem\|Idempotency\|AssetIdem\|WashGem\|Synthesize\|Upgrade` | `ok ... 20.857s` EXIT=0 |
| service 相关全集 `Idem\|R86Idempotency` | `ok ... 9.208s` EXIT=0 |
| 前端 `vue-tsc --noEmit`（miniapp） | EXIT=0 |
| `node scripts/check-docs-integrity.mjs` | 58/58 solutions、失效 0，EXIT=0 |

测试环境：一次性 PG `docker postgres:16-alpine`（端口 55521，用完删除），`go run ./cmd/migrate`（42 迁移）+ `go run ./cmd/seed`（关卡 100/技能 42/配方 18 等）均 EXIT=0；`TEST_DATABASE_URL` 传一次性库。

## 未做 / 后续

- 未提交、未 push（按任务要求）。
- 迁移无新增（复用 00027），未动 `check_migration_order` 相关脚本（仓库未见独立脚本文件；迁移顺序由 `cmd/migrate` 自身保证，本轮未改迁移）。
- 未碰 `.local.keys` 及任何真值配置。
