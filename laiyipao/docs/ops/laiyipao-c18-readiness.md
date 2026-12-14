# C18 单实例 / SLO / CD 准备（laiyipao）

> 对应 roadmap `docs/work/cross/research/2026-12-14-next-evolution/09-roadmap-final.md` §2/§4 的 C18：
> 「laiyipao 单实例假设解除 + 结算 SLO/压测 + 告警/CD（触发式）」。
> roadmap 明确标注**触发条件未到**（DAU 上千或需要滚动发布），当前单实例够用，
> 提前做完整多副本改造属于过度工程。因此本次只落地**最小可验证的准备件**，
> 不改变任何生产默认行为，不引入真值。

## 0. C18 现状与判定

- 现有架构把进程内状态当全局真相：`middleware.go` 的 perIP/global 限流计数、
  看板缓存、结算统计都只在单进程有效；双实例会让限流额度变成 N×副本、
  缓存分裂、结算可能双主写库。
- `cmd/loadtest` 只压单 URL；`METRICS_ENABLED` 默认关；部署手册只有手抄 scp 序列，
  无 CD 门禁。
- 结论：先补三件**本地可跑、零真值**的准备件，等触发条件到了再做真正的
  单实例假设解除与滚动发布。

## 1. 单实例启动锁（默认关闭的显式守卫）

- 代码：`server/cmd/api/single_instance.go` + `single_instance_unix.go`（flock）+
  `single_instance_windows.go`（明确返回"不支持"，不静默假成功）。
- 接入：`cmd/api/main.go` 在 `store.Open` **之前**调用 `acquireInstanceLock()`；
  抢不到锁即 fail fast，不在错误状态下起来。锁随进程存活（defer 释放），
  崩溃时 OS 自动回收，无需人工清理陈旧锁。
- 开关：`SINGLE_INSTANCE_LOCK`（环境变量，绝对文件路径）。**未设置 = 不启用**，
  行为与今天完全一致。仓库内不写真实锁路径，值由部署环境注入；
  文档示例用占位符 `/var/lock/<YOUR_SERVICE_NAME>.lock`。
- 为什么是可选守卫而不是强制单实例：roadmap 判定触发条件未到，强制锁会改变
  现有部署行为；显式开启把拓扑责任留给部署方，同时给误启第二实例上一道闸。

## 2. SLO 指标探针 / 守卫（check-slo.mjs）

- 背景：`server/scripts/slo_baseline.json` 的 `meta.what`/`meta.note` 早已写明
  "守卫=check-slo.mjs（预算线 + 漂移>20% 复核线）"，但脚本一直缺席 ——
  基线表引用了不存在的守卫。本次补上。
- 输入：`cmd/playertest -json` 的真实输出（result[]：label/p95_ms/p50_ms/p99_ms/
  qps/err_rate/budget_ms），脚本不编造任何观测值。
- 判据：
  - **预算线**：每条路径 `p95_ms <= budget_ms` 且 `err_rate == 0`，超线 = FAIL；
  - **漂移复核线**：实测 p95 相对基线偏差 > 20% = REVIEW（变好超 20% 也复核，
    防止口径变化被当成性能提升）；
  - **缺样本 / 零样本 = MISSING = FAIL**（延续 `metrics_baseline.go` 的
    "缺样本绝不降级为 ok"纪律，堵住 playertest 空样本假绿）；
  - 基线未登记路径 = EXTRA，防止多测接口却无人认领。
- `--update` 用实测刷新基线，但 p95 上调 > +5% 必须 `--force` 并说明理由
  （与 slo_baseline.json 的 meta.note 一致）。
- 配套守卫测试 `check-slo.test.mjs`（"守卫的守卫"，同 coverage-gate.test.mjs 惯例），
  10 项覆盖：达标/超预算/错误率/漂移/缺样本/零样本/基线外路径/更新/强制更新。

## 3. CD dry-run 脚本（cd-dry-run.mjs）

- 位置：`laiyipao/scripts/cd-dry-run.mjs`；零副作用，不连服务器、不上传、不重启、
  不读取 `.local.keys` 内容、不打印任何密钥/域名/口令。
- 检查 7 项发布前置条件：
  1. 后端三个交叉编译产物齐全；
  2. 前端 admin/H5 dist 齐全；
  3. systemd/nginx 配置模板齐全；
  4. `.local.keys` 存在且被 `.gitignore` 拦截（只看存在性与忽略规则，不读内容）；
  5. 单实例守卫仅从 env 读锁路径（仓库内无真实路径）；
  6. SLO 守卫脚本齐备；
  7. 入库部署模板无硬编码口令/真实 IP（回环 127.x 与 0.0.0.0 允许，符合仓库规则）。
- 退出码：0 = 前置条件全满足可进入人工上传；1 = 有阻塞项；2 = 参数错误。
- 边界：这是"准备"门禁，不是自动 CD。真正的滚动发布（单实例锁切换 + 多副本协调）
  属于 roadmap 触发条件到达后的工作，不在本次范围。

## 4. 验证记录（本次实跑）

| 验证 | 环境 | 结果 |
|---|---|---|
| `go vet ./cmd/api` | Windows / go1.26.3 | PASS（exit 0） |
| `GOOS=linux go build ./cmd/api` | 交叉编译 | PASS（Linux amd64 二进制生成成功并清理） |
| 单实例 4 项测试（含双实例互斥/释放后重加） | Docker alpine:3（真实 Linux flock） | 4/4 PASS，exit 0 |
| `node scripts/check-slo.test.mjs` | Node v24.20.0 | 10/10 PASS |
| `node scripts/check-slo.mjs <真基线夹具>` | 真 slo_baseline.json + playertest 格式夹具 | 8/8 路径 PASS，exit 0 |
| `node scripts/check-slo.mjs <空报告>` | 缺样本负例 | exit 1（正确 fail loud） |
| `node laiyipao/scripts/cd-dry-run.mjs` | 当前工作树 | 7/7 PASS，exit 0 |
| `node laiyipao/scripts/cd-dry-run.mjs --json` | 当前工作树 | PASS（结构化输出正常） |

说明：cmd/api 另有一个依赖 PostgreSQL 的 `TestBuildAppRoutesAreUp` 在验证中
**SKIP**（容器内 127.0.0.1:5432 无数据库），这是既有的环境依赖测试，非本次改动引入，
也不属于 C18 范围；单实例锁测试本身不依赖数据库，已全部真实执行。

## 5. 触发条件与后续（roadmap Later，本次不做）

- 触发：DAU 上千或需要滚动发布。
- 届时工作：解除进程内限流/缓存/聚合的单点假设（外置 Redis/共享存储）、
  结算去重与双主防护、多副本下的 SLO 聚合探针、真正的滚动发布编排
  （含单实例锁的交接策略）。
- 当前所有开关默认关闭、所有值为占位符，触发条件到达前不影响生产。

## 6. 阻塞项

无。三件准备件均本地跑通；数据库依赖测试 SKIP 是既有环境限制，不阻塞本次交付。
