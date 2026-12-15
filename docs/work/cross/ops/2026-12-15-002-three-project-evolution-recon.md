# 三线多端进化与测试覆盖侦察（只读，2026-12-15）

- 类型：**只读侦察 / 据实结论**（不改业务代码、不跑重负载测试、不连服务器、不提交）
- 任务：AgentTeams `later-laiyipao-sprint` / t9（later-scout）
- 用户方向来源：m05064（主线推进 oa4rust + laiyipao + augmentor 三线并进；每子项目多端同步改进；测试覆盖率拉满；每完成一轮大验证部署测试服对应位置）
- 审计基准：仓库 `main`，侦察时 HEAD `25ba86f9`（R660 迭代中，后台 55434 全包正在跑，本侦察未与之抢资源）
- 约束：真值脱敏（域名一律 `<YOUR_TEST_DOMAIN>`），不读 `.local.keys` / `config.env` 等真值文件，不回显密钥/口令/真域名；覆盖率基线一律**读现有报告**，不重跑全量
- 用途：供 captain 编排下一轮"三线多端同步改进"批次；本文只给据实判断与建议，不替 captain 拍板

---

## 0. TL;DR

1. **三线确实都是多端结构，且自动化程度不一**：laiyipao 三端 + augmentor 双端已进 CI 常规闸门；oa4rust 前端（desktop/mobile）进 CI，但 **Rust 后端覆盖率门禁只在手动 `workflow_dispatch` 触发**，桌面端虽配了覆盖率阈值却在 CI 只跑 `pnpm test`、**未跑 `pnpm test:coverage`**。
2. **覆盖率基线高低分化明显**：augmentor 后端 99.49% line（门槛 99，最高）；oa4rust 桌面/mobile 97–99%（门槛薄、保持好）；laiyipao miniapp 91.77% / admin 无留存报告；laiyipao Go 后端 83%（旧基线 10-28）；**augmentor web 组件层完全没有覆盖统计**（只统计 services 层，门槛 70）——这是最大的结构性缺口。
3. **两个"临时下调未恢复"是重点风险**：laiyipao admin 从 92/86/91/94 下调到 79/78/84/82，miniapp 从 94/89/93/95 下调到 89/82/84/90（均为 2026-11-01 为过依赖升级 PR 临时下调，配置注释明写"补测后必须逐步拉回原值"）。这是**加测试即可安全回收**的覆盖率债，不动产品行为。
4. **部署通道三线齐备且同构**：统一测试域名子路径 + SSH `oa4rust-test` 别名直连 + scp + nginx location include；laiyipao 有完整 systemd + 静态目录手册，oa4rust 走 systemd(3010)+web 原子替换，augmentor 走 docker compose(:8000 同源)。**augmentor 历史状态=本地交付完备、远程卡 GitHub Secrets 超会话边界，当前不在四目标主线**。
5. **本侦察未跑任何测试、未连任何服务器**；所有数字来自现有报告与配置读取，时间戳已标注，可能落后于当前 HEAD。

---

## 1. 三子项目多端结构清单

### 1.1 oa4rust（Vue 前端多端 + Rust 后端）

| 端 | 目录 / manifest | 关键脚本 | 现有覆盖率基线 | 基线时间戳 |
|---|---|---|---|---|
| 桌面/H5 前端 | `oa4rust/frontend/apps/desktop/package.json`（`@oa4rust/desktop`） | `build`/`typecheck`；测试走仓库根 `pnpm test` | 根 vitest：lines **99.28%** / branches **86.39%**（`coverage/lcov.info`，含 desktop views/contracts/utils + sdk + apis） | 2026-11-06 |
| mobile（H5/App/微信小程序） | `oa4rust/mobile/package.json`（`@oa4rust/mobile`，uni-app，Vue **3.4.21**） | `test`/`test:coverage`/`build:h5`/`build:mp-weixin`/`build:app`/`typecheck` | stmts **99.58%**（`coverage-mobile/coverage-final.json`）；CI 注释称 99.76% stmts / 100% lines | 2026-11-19 |
| 后端（Rust） | `oa4rust/backend/Cargo.toml`（workspace，edition 2024 / rust-version 1.85） | `cargo test --workspace --lib`、`cargo test -p parity --lib` 等（CI 分 job） | 无常规留存覆盖率；`shared` crate 行覆盖 **93.28%**（容器口径，手动 ratchet） | 2026-10-29 口径 |
| SDK 包 | `frontend/packages/sdk`（`@oa4rust/sdk`） | `build`/`typecheck`，**无 test 脚本** | 并入根 vitest（sdk floor lines/functions 80%、branches 50%） | — |
| UI 包 | `frontend/packages/ui`（`@oa4rust/ui`） | `build`/`test`（`vitest run src`）/`typecheck`，**无 coverage 脚本** | 21 个测试文件，无独立覆盖率报告 | — |
| APIS 包 | `frontend/packages/apis` | `build`/`typecheck`，**无 test 脚本**（生成型契约测试在根） | `apis/src/index.ts` floor 90%（生成包装器豁免线） | — |
| LOCALES 包 | `frontend/packages/locales` | `build`/`typecheck`，**无 test 脚本** | 无覆盖率统计 | — |

- 测试文件规模：desktop 232、mobile 133、ui 21、根 tests 9、后端 crates 19（`*.test.ts` / `*.spec.ts` / `test_*.rs` 口径）。
- 根 vitest 全局阈值：`statements 97 / branches 84`（棘轮，余量极薄）；mobile 阈值 `statements 99 / branches 91 / functions 99 / lines 99`。
- 结构豁免均有注释理由（uni-app 入口 `main.ts`、纯类型声明、barrel re-export、生成包装器）；这是**已审计过的合理豁免**，不建议回退。

### 1.2 laiyipao（Go 后端 + admin 管理端 + miniapp H5）

| 端 | 目录 / manifest | 关键脚本 | 现有覆盖率基线 | 基线时间戳 |
|---|---|---|---|---|
| 后端 | `laiyipao/server/go.mod`（Go **1.26.12**） | `go test ./... -coverprofile` + `node scripts/coverage-gate.mjs`（阈值 **85%**，按 `scripts/coverage-scope.list` 限定口径） | `coverage-go.out` 原始块覆盖 **83.16%**（3749/4508）；CI 口径因排除无测试的 cmd 工具而不同 | 2026-10-28（旧） |
| admin（运营后台/文档站） | `laiyipao/admin/package.json`（`laiyipao-admin`，Vue3） | `test`/`test:coverage`/`type-check`/`build` | **无 coverage 报告留存**；阈值已临时下调至 statements **79**/branches 78/functions 84/lines 82（原 92/86/91/94） | 阈值下调 2026-11-01 |
| miniapp（H5/小程序） | `laiyipao/miniapp/package.json`（`laiyipao-miniapp`，uni-app，Vue **3.4.21**） | `test`/`test:coverage`/`type-check`/`build:h5`/`a11y:check`/`size:check` | clover：stmts **91.77%** / branches **82.45%** / methods **90.07%**（`coverage/clover.xml`）；阈值已临时下调至 89/82/84/90（原 94/89/93/95） | 报告 2026-12-14；阈值下调 2026-11-01 |

- 测试文件规模：admin 85、miniapp 276。
- **miniapp 与 oa4rust mobile 都钉 Vue 3.4.21**（uni-app 兼容口径），与桌面端 Vue 3.5.x 分裂；历史上 Vue 3.5 导致 uni-app H5 白屏（见 no-do 清单），不得直接升 mobile/miniapp Vue。
- laiyipao 是仓库内**首个建三端 CI 闸门**的子项目（2026-09-28 前仅本地手工门禁）；CI 头部注释明确 `paths` 过滤已移除以支持 required check。

### 1.3 augmentor（Python 后端 + React Web）

| 端 | 目录 / manifest | 关键脚本 | 现有覆盖率基线 | 基线时间戳 |
|---|---|---|---|---|
| 后端（Python 包） | `augmentor/`（`augmentor` + `api` + `cli`，`pytest.ini`） | `pytest`（`--cov-fail-under=99`，`--cov-branch`，81 REST 端点） | `coverage.xml`：line-rate **99.49%** / branch-rate **98.8%**（16138/16221 lines） | 2026-12-15 00:17 |
| Web 前端 | `augmentor/web/package.json`（`ai-augmentor-web`，React **19** + Ant Design 6） | `test`/`test:coverage`/`build`/`typecheck`/`lint`/`format:check` | **只统计 `src/services/**`**，阈值 70/70/70/70；无 coverage-final 留存（仅 html） | 配置口径，无新报告 |
| 部署 | `augmentor/deploy/`（nginx 模板）+ `augmentor/docker/`（Dockerfile + compose） | 无测试脚本 | — | — |

- 测试文件规模：后端 `tests/` 476（`test_*.py`），web `src/` 29（`.test/.spec.ts(x)`）。
- **web 覆盖率配置注释明确承认**："只统计服务层：组件层目前没有测试，纳入统计会得到一个虚低的全项目数字"——即 11 个功能页的组件层**完全无覆盖统计**，且门槛只有 70，是三线中最低。

---

## 2. 测试覆盖缺口据实评估

### 2.1 三类缺口

**（A）有 coverage 脚本但基线低 / 阈值被下调：**
- laiyipao **admin**：阈值 92→79（语句），且**无 coverage 报告文件留存**，下调源于 96–100 轮新增视图/API 封装未同步补测（`vitest.config.ts` 注释）。属可回收债。
- laiyipao **miniapp**：阈值 94→89，clover 实测 91.77% stmts（已高于当前阈值但低于原值），`me.vue`/`client.ts` 新增分支未补测。属可回收债。
- laiyipao **server Go**：`coverage-go.out` 83.16%（10-28 旧基线），CI gate 85% 用不同口径（`coverage-scope.list`）；基线陈旧，需重采才有据。
- augmentor **web**：门槛 70（三线最低），且组件层不纳入统计。

**（B）完全无覆盖统计的端：**
- oa4rust `packages/locales`、`packages/apis`、`packages/sdk`、`packages/ui` 无独立 coverage 脚本（部分连 test 都没有）；
- augmentor web 组件层（`src/**` 除 services）无统计；
- oa4rust Rust 后端无常规覆盖率产物（仅手动 shared ratchet）。

**（C）测试脚本存在但 CI 未跑 coverage：**
- **oa4rust 桌面端**：根 `vitest.config.ts` 配了 97/84 覆盖率阈值，`oa4rust-web.yml` 却只跑 `pnpm test` + `pnpm test:mobile:coverage`，**没有 `pnpm test:coverage`** → 桌面覆盖率门禁在 CI 形同虚设。
- **oa4rust shared Rust 覆盖率**：`.github/workflows/oa4rust-ci.yml` 的 `shared-coverage` job 是 `workflow_dispatch`-only（手动），注释说明因插桩吃不到 sccache、每次推送加 10+ 分钟而设；常规 PR 不跑。

### 2.2 Top10 可安全落地的覆盖率提升点（加测试，不改产品行为）

按"安全（纯加测试）+ 收益（回收下调阈值/补真空）+ 可验证（现有门槛可判）"排序：

| # | 端 | 提升点 | 为什么安全 / 可验证 |
|---|---|---|---|
| 1 | laiyipao admin | 为 `src/api/**` 新增封装、`views/**` 新增视图（防线/公告/商城/重算台账等 96–100 轮新增）补 `tests/**` 用例 | 配置注释点明这些正是下调原因；补测后按 ratchet 逐步把 79→92 拉回，每步 CI 可判 |
| 2 | laiyipao miniapp | 为 `me.vue`、`client.ts` 新增分支补用例，回收 89/82/84/90 → 原 94/89/93/95 | 同上，注释已指明缺口文件；clover 现有 91.77% 说明可达 |
| 3 | oa4rust 桌面 | 在 `oa4rust-web.yml` 增加 `pnpm test:coverage` 一步 | **只改 CI 配置不改产品**；阈值 97/84 已存在，接线即让门禁真正生效（先确认当前实测 ≥97/84，否则先补测） |
| 4 | augmentor web | 为 `src/services/**` 之外的**关键纯函数/工具模块**补测并把它们纳入 coverage include，门槛从 70 逐步抬 | 组件层依赖 antd 挂载很重（配置注释详述 flake 史），优先补 services 外的纯逻辑而非硬上组件测试，避免无意义断言 |
| 5 | augmentor web | 重跑一次 `npm run test:coverage` 生成新的 `coverage-final.json` 留存 | 当前只有 html、无 JSON；补基线产物便于 ratchet（不重负载时可单独跑 web，不与 R660 抢） |
| 6 | laiyipao server Go | 重采 `coverage-go.out`（当前 10-28 旧基线），按 `coverage-scope.list` 口径核对是否仍 ≥85% | 纯度量刷新；若低于门槛再定位缺测包，避免拿旧数误判 |
| 7 | oa4rust `packages/ui` | 加 `test:coverage` 脚本 + 一份覆盖率报告（现有 21 个测试文件作底） | 只加脚本与报告，不改组件；把唯一"有 test 无 coverage"的前端包纳入度量 |
| 8 | oa4rust `packages/sdk` / `apis` | 为无 test 脚本的包补 1–2 个真实契约用例（如 sdk 的 widget/theme/router 纯函数） | 已并入根 vitest 且有 floor；补独立脚本只是显式化，断言须对应真实行为 |
| 9 | oa4rust Rust 后端 | 为 `shared` 之外的高风险 crate 补 1 个 `cargo test -p <crate> --lib` 常规定位（不启插桩） | 避开 sccache 昂贵的插桩门禁；先让更多 crate 进常规 test job，覆盖率插桩仍留手动 |
| 10 | laiyipao admin/miniapp | 补 `type-check:test` 已存在但 admin 无 coverage 留存的产物固化（CI 上传 coverage artifact） | 与 #1/#2 配套，确保下调回收有数据可追，避免"门禁绿但无证据" |

> 排除项（**不建议为覆盖率硬做**）：uni-app 入口 `main.ts`、纯类型声明、barrel re-export、生成型一行包装器——这些在配置里已有注释理由豁免，写断言只会产出无意义测试。
> 排除项：硬上 augmentor web 组件层挂载测试——历史已证明 flake 高、墙钟长，收益/成本比差。

---

## 3. 测试服部署通道现状（脱敏）

> 域名统一 `<YOUR_TEST_DOMAIN>`；真值只在部署机 `config.env` / 本地 `.local.keys`（`chmod 600`，`.gitignore` 拦截），本侦察**未读取也未回显**。服务器路径 `/usr/local/...` 为部署约定（README 原文即如此），非个人环境信息。

### 3.1 laiyipao（手册最完整）
- 通道：SSH 别名 `oa4rust-test` 直连 + scp 上传 + nginx location 片段 include 进 `ccy.conf`（与测试环境同服 oa4rust 共用）。
- 后端：systemd 服务 `laiyipao.service`，`ExecStart=/usr/local/laiyipao/bin/lyp-server-amd64`，监听 `0.0.0.0:9020`，`EnvironmentFile=/usr/local/laiyipao/etc/config.env`（600）。
- 静态目录：`/usr/local/laiyipao/{bin,admin,h5,etc,logs}`；admin→`admin/`，miniapp H5→`h5/`。
- nginx：`/laiyipao-api/` → `proxy_pass http://127.0.0.1:9020/`；`/laiyipao-admin/`、`/laiyipao-h5/` → alias 静态目录。
- 冒烟端点：`GET /healthz`（`laiyipao/scripts/e2e.ps1` 用 `$base/healthz` 判 `$h.ok`）；admin `http://<YOUR_TEST_DOMAIN>/laiyipao-admin/`，H5 `.../laiyipao-h5/`，API `https://<YOUR_TEST_DOMAIN>/laiyipao-api/`。
- 回滚：文档化（bin/admin/h5/nginx 各有 `.old`/`.bak` 回退步骤）。

### 3.2 oa4rust
- 通道：SSH `oa4rust-test` 直连 + scp + nginx location include（不走 GitHub Actions CD）。
- 后端：systemd，Linux ELF 监听 **3010**（3000 是 grafana，非本服务），`/usr/local/oa4rust/oa4rust`；Docker 离线交叉编译产物（118MB ELF）。
- 静态目录：`/usr/local/oa4rust/web/`，原子替换 + `web.bak-rNNN-*` 备份（台账多次实证）。
- nginx 前缀：`/oa4rust/`、`/oa4rust-h5/`、`/oa4rust-api/`、`/oa4rust-ws/`；**仓库内无权威 nginx 定义**（台账 13.1 标注"上线前需部署侧确认前缀反代口径"）——这是与 laiyipao 手册相比的**文档缺口**。
- 特有运维注意：登录 429 由 `OA4RUST_AUTH_RATE_LIMIT` / `OA4RUST_GENERAL_RATE_LIMIT` 环境覆盖处理（真值在部署机 EnvironmentFile，不入库）。

### 3.3 augmentor（历史记忆：已交付但不在四目标主线）
- 通道：`augmentor/deploy/README.md` 定义 nginx 子路径 + docker compose；**历史状态**（台账 §31.3/§33.3/§36.3/1200 行）：本地交付完备（`/api/health` 返回 `status ok / version 3.0.0`，根页 / /docs /openapi.json 均 200，匿名 POST 404，监听回环），**远程部署卡 GitHub Secrets `DEPLOY_*`（gh CLI 不可用）超会话边界**，此后作为"目标二 §99 已交付"维持，当前四目标迭代未再纳入。
- 后端：docker compose，容器 `:8000` 同源提供前端，健康检查 `GET /api/health`（注意健康路由是 `/api/health` 而非 `/health`）。
- 静态目录：前端 `dist` 可由 nginx 直接服务（`/augmentor/` alias `<远端前端目录>/augmentor/`）或容器根路径同源反代。
- nginx：`/augmentor-api/` → `proxy_pass http://127.0.0.1:8000/`；`/augmentor` 301 → `/augmentor/`。
- 鉴权：无传统登录，写操作走 `X-API-Key` 头（值由 `AUGMENTOR_API_KEY` 注入；前端仅内存保存，不落 localStorage）。
- **部署状态结论**：模板与本地链路齐备，但远程上线历史受 Secrets 阻塞；若纳入本轮"每轮部署测试服"，需 captain 确认部署凭证/通道已解锁，否则只能做到本地交付。

---

## 4. 下一轮"三线多端同步改进"最小可执行批次建议

> 原则：每线 1–2 个可验证增量 + 1 个覆盖率提升 + 明确部署前置；**不与 R660 全包抢资源**，纯加测试/CI 接线优先；每条都给 RED→GREEN 或门禁可判的验收口径。

### 批次 A（低风险、纯测试/CI，建议优先）
- **laiyipao**：补 admin 新增视图/API 封装用例（Top10 #1）+ 重采 Go coverage（#6）。验收：admin 阈值 79→81 起阶梯回升且 CI 绿；Go 报告时间戳刷新并 ≥85% 口径。部署前置：admin 静态产物需重新 `build:only` 并 scp 到 `/usr/local/laiyipao/admin`（可下一轮统一）。
- **oa4rust**：`oa4rust-web.yml` 增加 `pnpm test:coverage`（Top10 #3，先确认实测 ≥97/84）。验收：CI 新增桌面覆盖率门禁且绿。部署前置：无（纯 CI 变更，无需部署）。
- **augmentor**：web 补一次 `test:coverage` 产物留存（#5）+ 为 services 外纯逻辑补少量真实测试（#4）。验收：`coverage-final.json` 生成、门槛不降、无新 flake。部署前置：远程 Secrets 解锁（否则仅本地交付）。

### 批次 B（需 captain 拍板后）
- laiyipao miniapp 补 `me.vue`/`client.ts` 用例并拉回阈值（#2）；oa4rust `ui`/`sdk`/`apis` 独立 coverage 脚本（#7/#8）；augmentor web 组件层测试的可行性评估（暂不直接做，先量化成本）。

### 部署同步的最小前置清单（每轮大验证后）
1. 确认目标端产物构建成功（desktop `vite build` / miniapp `build:h5` / admin `build:only` / augmentor web `build:check` / server Go `go build` / oa4rust ELF）。
2. 确认测试服通道可用（SSH 别名、nginx include 锚点、备份可回滚）；**域名/口令只从部署机读取，不入库**。
3. 冒烟：laiyipao `/healthz`、augmentor `/api/health`、oa4rust 前端首页 + API 域；真浏览器验证按既有 e2e 口径。
4. oa4rust 需补齐"仓库内 nginx 前缀权威定义"文档缺口（台账 13.1），否则每轮部署口径靠口述，不可复核。

---

## 5. 证据命令汇总（只读，可复跑）

```bash
# 结构
ls oa4rust/frontend/apps oa4rust/frontend/packages oa4rust/mobile oa4rust/backend
ls laiyipao/server laiyipao/admin laiyipao/miniapp
ls augmentor/api augmentor/web augmentor/deploy augmentor/docker

# 脚本与阈值
cat oa4rust/package.json oa4rust/mobile/package.json
cat laiyipao/admin/package.json laiyipao/miniapp/package.json augmentor/web/package.json
grep -n 'thresholds' -A8 oa4rust/vitest.config.ts oa4rust/mobile/vitest.config.ts \
  laiyipao/admin/vitest.config.ts laiyipao/miniapp/vitest.config.ts augmentor/web/vitest.config.ts

# 覆盖率基线（读现有报告，不重跑）
python -c "import re; ..." oa4rust/coverage/lcov.info        # lines 99.28% / branches 86.39%
python -c "import json; ..." oa4rust/mobile/coverage-mobile/coverage-final.json  # 99.58%
python -c "import json; ..." laiyipao/miniapp/coverage/coverage-final.json      # 89.54%
grep -o '<metrics[^/]*/>' laiyipao/miniapp/coverage/clover.xml                  # stmts 91.77%
head -2 augmentor/coverage.xml                                                  # line 99.49% / branch 98.8%
awk 'NR>1{n++;c+=$NF>0}END{print c,n,c/n*100}' laiyipao/server/coverage-go.out  # 83.16%

# CI 是否跑 coverage
grep -niE 'test:coverage|coverage-gate|cargo test|pytest' .github/workflows/oa4rust-web.yml \
  .github/workflows/laiyipao-ci.yml .github/workflows/ai-platform-ci.yml .github/workflows/oa4rust-ci.yml

# 部署（脱敏）
cat laiyipao/deploy/README.md augmentor/deploy/README.md
grep -nE 'location|proxy_pass|alias|listen' laiyipao/deploy/nginx/laiyipao-test.conf \
  augmentor/deploy/nginx/augmentor-test.conf | sed -E 's/[A-Za-z0-9.-]+\.(com|cn|net|io)/<YOUR_TEST_DOMAIN>/g'
cat laiyipao/deploy/systemd/laiyipao.service
```

---

## 6. 诚实边界

- 所有数字来自现有报告/配置读取，附时间戳；**未运行任何测试/构建/部署**，故不宣称当前 HEAD 的真实覆盖率等于基线值（尤其 laiyipao admin 无报告、Go 基线为 10-28）。
- 覆盖率汇总用脚本读 lcov/clover/coverage-final.json/Go coverprofile，口径与各自 CI gate 可能不同（如 Go 的 `coverage-scope.list` 限定口径），文中已分别标注，不可直接横向比较。
- augmentor 部署"已交付/远程卡 Secrets"结论来自历史台账记忆（§33.3/§36.3/1200 行），**本轮未连服务器复核**；是否真正可部署需 captain 核实当前凭证状态。
- "临时下调未恢复"的判断依据是 `vitest.config.ts` 注释本身（原文写明"补测后必须逐步拉回原值"），不是本侦察的主观推断。
- 真值脱敏：未读 `.local.keys` / `config.env` / `remote-config.env`，文中所有域名为 `<YOUR_TEST_DOMAIN>`。
- 本侦察不改任何业务文件、不提交 git；唯一写入为本文（域 A：`docs/work/cross/ops/2026-12-15-002-three-project-evolution-recon.md`）。编排权在 captain。
