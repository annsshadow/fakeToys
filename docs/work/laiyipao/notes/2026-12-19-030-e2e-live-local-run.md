# 2026-12-19 e2e-live 本地实跑：通过率、失败归类、进 CI 缺口

- 任务：t430（attempt 1）
- 范围：本地起一次性 PG + Go server 实跑 laiyipao e2e-live；只修阻塞性环境问题，不放宽断言；产 note；清理容器；不碰 `.local.keys`、不动 git。

## 1. 真实入口

- **端到端验收脚本**：`laiyipao/scripts/e2e.ps1`（355 行，自包含：建库→迁移+seed→编译启动 server→17 步 HTTP 验收→停 server）。这才是 laiyipao 的"e2e-live"事实入口。
- **Playwright 套件**：`laiyipao/miniapp/e2e/critical-flow.spec.ts`（1 个用例，需 H5 dev server + 账号登录）——但 `miniapp/package.json` 无 `test:e2e` 脚本、无 `@playwright/test` 依赖，本地未跑过，非本次目标。
- **CI 现状**：`.github/workflows/laiyipao-ci.yml` 无 e2e-live job；`scripts/workflow-gate-contract.yml:45` 把 `e2e-live` 列为 oa4rust-web 的 optional job。即 e2e-live 至今未进任何 CI。

## 2. 实跑环境与结果

- 一次性容器：`docker run -d --name lyp-t430-pg -e POSTGRES_HOST_AUTH_METHOD=trust -p 55440:5432 postgres:16-alpine`（跑完已 `docker rm -f` 清理）。
- 本机无 psql，用临时 shim（`$env:TEMP`，转发 `docker exec lyp-t430-pg psql`，丢弃 `-h/-p`）让 e2e.ps1 原样运行；shim 不在仓库内。
- **通过率：17 步中 15 步通过，2 步失败（均为测试过时/假阳性，非产品 bug）。**

| 步骤 | 结果 | 说明 |
|---|---|---|
| 0 建库 / 1 迁移+seed / 2 编译启动+healthz | ✅ | 22 敌人/42 技能/100 关/800 波次 |
| 3 游客登录 / 4 配置 / 5 钱包 / 6 构筑评分 | ✅ | 关卡=100、反应=7、地形关=25 |
| 7 开局凭证 | ✅ | 扣体力 30→24 |
| 8 重放拒绝 / 9 超量击杀 | ✅ | 均 HTTP 422（防重放/防作弊生效） |
| **10 星级重算** | ❌ | 脚本 `if ($r3.stars -ne 1) Bad`，实得 0 星 → 见 §3.1 |
| 10b 关卡门禁 / 11 签到任务商城兑换 / 12 专精 | ✅ | 未解锁关 403、每层 4 选 2 生效 |
| **13 防线保存** | ⚠️ | 服务端 400「技能 2 未解锁」，但脚本打 OK → 见 §3.2（假阳性） |
| 14 管理端登录看板 / 15 验真 I-6 / 16 技能升级 / 17 未认证拒绝 | ✅ | 验真 matched 正确/错误各一、升级扣费 100、未认证 401 |

## 3. 失败归类（均有证据，非产品 bug）

### 3.1 Step 10「星级未被正确重算」= 测试过时 + flaky
- 脚本 `e2e.ps1:203`：`if ($r3.stars -ne 1) { Bad "星级未被正确重算" }` 硬编码期望 1 星。
- 服务端 `domain/battle.go:711-720 computeStars()` 按 `score >= target` 逐档累加；seed 每次随机（两次实跑 seed 分别为 `6135…`/`4291…`），客户端上报 `score = star_targets[0]` 但 shadow 模式下服务端**重算引擎得分**，实得分数可能低于一星门槛 → 0 星。
- `service/battle_service_test.go:120` 明确「低分胜利 stars 可为 0，但行必须存在且 clears 记账」——0 星是设计内合法行为。
- 结论：断言把「随机 seed 下的具体星数」当判据，是过时且 flaky 的写法；真正判据应是「客户端谎报 3 星被 clamped」（日志显示 `已修正=True`，这部分其实是对的）。**不修断言**（任务禁止为绿放宽）。

### 3.2 Step 13 防线保存 = 测试过时 + 假阳性
- 脚本 `e2e.ps1:258-259` 硬编码 `skills:[1,2,3,4]`，但新号只解锁基础技能（技能 2 未解锁）。
- 服务端返回 `400 bad_input「输入非法: 技能 2 未解锁」` 是**正确防作弊**（`service/concurrency_test.go:491` 用例「未解锁的技能 → SaveDefenseInput Skills{9999}」拒绝）。
- 假阳性：`$ErrorActionPreference='Stop'` 下该 400 抛异常使脚本**整体崩溃退出**（首跑 Step 14-17 未执行）；改成 `Continue` 做诊断时，`Ok "防线已保存：id=$($save.defense.id)…"` 不检查 `$save` 是否为空，打印了 `id= 战力= 快照哈希=` 的空值仍标 OK。两种模式都掩盖了真实失败。
- 结论：测试数据硬编码过时 + 断言不检查返回值。非产品 bug。

## 4. 阻塞性环境问题（已修）

- **症状**：设 `PGPORT=55440` 但不设 `DATABASE_URL` 时，`e2e.ps1` Step 1 的 `go run ./cmd/seed` 报 `FATAL ping database … 127.0.0.1:5432 connection refused`，种子阶段停摆。
- **根因**：`DATABASE_URL` 原在 `e2e.ps1:82`（Step 2 编译启动服务端前）才设置，Step 1 的 seed 吃 `config.go` 默认 `127.0.0.1:5432`。与脚本文件头「端口可用环境变量覆盖」的承诺矛盾。
- **修复**（`laiyipao/scripts/e2e.ps1`，最小改动）：把 `DATABASE_URL` 的设置提前到数据库参数确定处（Step 0 之前），Step 2 删除重复设置、直接继承。不放宽任何断言。
- **RED→GREEN**：
  - RED（修复前，m046xx 实测）：`PGPORT=55440` 不设 `DATABASE_URL` → Step 1 `FATAL: ping database … 5432 … refused`，`!! 种子写入失败`，exit 1。
  - GREEN（修复后）：`PGPORT=55440` 不设 `DATABASE_URL` → `=== 1. 迁移 + 种子数据 ===` / `OK 数据库就绪`，seed 自动连到 55440。完整 17 步仍执行（唯一失败仍是 §3.1 的过时断言，exit 1 与本次修复无关）。
- 脚本语法：`Parser::ParseFile` 无错误（PARSE_OK）。

## 5. 能否进 CI：缺口与建议形态

**当前不能直接进 CI。** 缺：

1. **psql 客户端**：CI runner 需装 `postgresql-client`（本机无 psql，靠 shim；CI 不能靠 shim）。
2. **PG 服务**：需 `services: postgres:16-alpine` + `POSTGRES_HOST_AUTH_METHOD=trust`；脚本现用 `PGPORT` 覆盖端口（本次已修 seed 的连接串前置）。
3. **过时断言必须先修**，否则 CI 恒红：
   - Step 10 改判据为「谎报 3 星被 clamped」而非具体星数（或固定 seed 消除 flaky）；
   - Step 13 用已解锁技能 id（或从 `/config` 动态取）、并让 `Ok` 检查返回值/HTTP 状态。
4. **时长**：实测单次约 3 分钟（seed 全量 + 17 步含多次 15-20s 超时窗口），可接受但应设 job timeout ≥ 10m。
5. **flaky 点**：Step 10 的随机 seed 导致星级波动（见 §3.1），是首要 flaky 源，修断言时一并固定。

**建议 CI 形态**：独立 `e2e-live` job（可 gated，不必 always_on），主干 + 每日定时各一次；`services: postgres:16-alpine`；装 psql；`PGPORT` 指向 service 端口；先修 §3 两处过时断言再启用；设 ≥10m timeout。

## 6. 门禁与清理

| 项 | 命令 | 结果 |
|---|---|---|
| 脚本语法 | `[Parser]::ParseFile` | PARSE_OK（0 错误） |
| 文档完整性 | `node scripts/check-docs-integrity.mjs` | 失效 0、`.tmp-*` 0、规模指标 5 项，EXIT=0 |
| 一次性容器 | `docker rm -f lyp-t430-pg` | 已删除 |
| 临时文件 | 宽容副本 `e2e-t430-temp.ps1`、psql shim | 均在跑完即删；shim 在 `$env:TEMP`，未入仓 |
| git | 未 add/commit/push | 仅 `e2e.ps1` 一处最小修复 + 本 note |

## 7. 未修项（如实记录，非本任务授权范围）

- Step 10 / Step 13 的过时断言：属"为绿而放宽断言"的边界，任务明令不修；已在 §3 给出证据与修法，建议后续单独任务处理。
- Playwright `critical-flow.spec.ts` 未跑（无 test:e2e、需 H5 dev server+账号），其选择器 `placeholder='账号'` 与 `login.vue:42` 的 `placeholder="用户名"` 不符，疑似过时——留给后续任务。
