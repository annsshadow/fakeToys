# fakeToys 仓库现状盘点（2026-12-14）

1. 顶层 5 个子项目 + 文档站 + 大量本地工具目录；仓库干净（`git status --porcelain` 0 条），8561 个 tracked 文件，`.gitignore` 649 行。
2. oa4rust 体量最大（backend 目录 89.8 GB，主要是 `target-*` 构建产物；node_modules 658 MB；vendor 456 MB），README 声称 97 crate / 652 `.rs`。
3. laiyipao 以 Go Fiber + PostgreSQL 为后端，admin（Vue3）与 miniapp（uni-app H5）为前端，README 声称 397 `.go` / 50 表。
4. augmentor 为 FastAPI + React，README 声称 81 端点 / 10737 单测，pytest 覆盖率门禁 99。
5. auto-checkin 为 Express + Playwright 签到面板（3 站点 / 9 棘轮）；llm-lab 为纯 Python 教学项目（11 讲义 / 95 用例）。
6. 文档量巨大：laiyipao 447 篇、oa4rust 128 篇、cross 46 篇、augmentor 8 篇（plans/audits/notes/ops），另有 solutions 63 篇。
7. `docs/work/cross/ops/2026-11-14-001-current-state.md` 在 2026-11-15 宣称“真实仍开着的待办 0”，但 2026-11-16 的 open-value backlog 与 2026-12-07/09 的 oa4rust 文档又登记了多项开放事项，二者口径不一致。
8. 代码中的 TODO 类标记很少：`git grep` 全仓 145 行，其中 88 行在 `.md`；真正可执行的遗留标记集中在 oa4rust parity harness（参考语料不可得）与少量测试夹具。
9. Hindsight 在本工作区被禁用（`Hindsight memory is disabled for this workspace.`），第 4 项只能以文档中的倡议代替。
10. 仓库卫生负担主要来自 9 个 CI workflow（oa4rust-ci 29.5 KB、laiyipao-ci 22.3 KB）和根目录本地工具目录（`.tools` 3.07 GB、`.agents` 435.6 MB、`.git` 481.6 MB）。

---

## 一、子项目现状表

| 子项目 | 规模（实测） | 技术栈 | 构建 / 测试入口 | README 声称指标 |
|---|---|---|---|---|
| oa4rust | backend 目录 89,778 MB（含 `target-*`）、node_modules 658 MB、vendor 456 MB、frontend 19 MB、mobile 21 MB | Rust Axum + SeaORM + utoipa；PC Vue3 + Vite；移动 uni-app | 根 `oa4rust/package.json`：`test`=vitest run、`test:contracts`、`test:mobile`、`test:e2e`、`typecheck`、`lint`(biome)；`oa4rust/backend/Cargo.toml` workspace；pnpm workspace 含 `frontend/apps/*`、`frontend/packages/*`、`mobile` | 97 crate · 652 `.rs`；shared crate 行覆盖 95.01%（根 README 指标节） |
| laiyipao | 100.5 MB；`.go` 586、`.ts` 436、`.vue` 38、`.sql` 32 | Go Fiber v3 + pgx + goose；admin Vue3/Vite；miniapp uni-app 3.0.0-5030420261029002 + vue 3.4.21 + vite 6.4.5 | `laiyipao/server/go.mod`（go 1.26.12）；admin/miniapp 各自 `package.json`（vite + vitest） | 397 `.go` · 50 表；H5 1264 passed / 2 skipped（根 README 指标节） |
| augmentor | 19.7 MB；`.py` 768、`.tsx` 38 | Python FastAPI + React 19.3.1 + antd 6.7.2 + Vite 8.4.1 | `augmentor/pytest.ini`（`--cov-branch --cov-fail-under=99`）；web `package.json`（vitest） | 81 REST 端点 · 10737 单测；实测 10737 passed / 2 skipped、覆盖率 99.37%（根 README 指标节） |
| auto-checkin | 195.8 MB；无扩展名 1615、`.png` 148、`.log` 100、`.old` 71、`.ts` 41 | Node Express 5.3.0 + Playwright 1.65.1 + node-cron | `auto-checkin/package.json`：`test`=tsx --test、`test:ratchet`=coverage-ratchet | 3 站点 · 9 棘轮 |
| llm-lab | 0.3 MB；`.py` 42 | Python（numpy / 可选 torch）教学双轨 | `llm-lab/pyproject.toml`：pytest `testpaths=tests`；ruff 行宽 100 | 11 讲义 · 95 用例；无 torch 时 62 passed / 10 skipped（子项目 README） |

补充：`oa4rust/package.json` 的 pnpm overrides 带安全理由并明确禁止覆盖 vue 3.4.21 家族（uni-app H5 运行时 TypeError）；`oa4rust/backend/Cargo.toml` 依赖 shared、search、mcp_server、auth、ldap、personal、message、calendar 等 crate。

## 二、未闭环事项台账

口径：只列文档中仍标开放/待外部事实/待确认的条目；状态取文档原文，不做优先级判断。行的“来源”为 `path:line`，无行号者说明文档只到节级。

| 来源 | 事项 | 状态 | 日期 |
|---|---|---|---|
| `docs/work/cross/ops/2026-11-16-001-open-value-backlog.md:41` | A1 第三方回调（钉钉/政务钉钉/企微 sync、regist、callback）无真验签 | 开放 | 2026-11-16 |
| 同上 `:42` | A2 `row_to_json` NUMERIC 静默丢列 | 开放 | 2026-11-16 |
| 同上 `:43` | A3 GET 写面 2 条 K1 匿名（`qiyeweixin_update_person_detail`、`program_init` secret/set/cancel） | 开放 | 2026-11-16 |
| 同上 `:44` | A4 651 条只读挂写方法收口 | 开放 | 2026-11-16 |
| 同上 `:45` | A5 `GATE_RE` 的 `require_actor` 冗余词 / 门证据不剥注释 | 开放 | 2026-11-16 |
| 同上 `:53` | B3 `auth_person` 8 处 id≠uid | pending | 2026-11-16 |
| 同上 `:54` | B4 分桶预案 / SLO 周期复核 / 慢日志毫秒精度 / trace-pull 聚合 | 触发条件未到 | 2026-11-16 |
| 同上 `:56` | B6 laiyipao 文档站 P6-12 余项（侧边栏目录、搜索、深链、gems/skins/recipes 展示、关卡地形与 BOSS 字段） | 开放 | 2026-11-16 |
| 同上 `:67` | C1 `burn_cloud` 火区会改 `replay_hash`，需产品接受重放性损失并重跑 100 关基线 | 待产品决策 | 2026-11-16 |
| 同上 `:68` | C2 oa4rust 路由补齐 ~73 条（OA-P0-1） | 待 Java 契约参照 + 产品决策 | 2026-11-16 |
| 同上 `:69` | C3 真机视觉验收（laiyipao / 双端 UI） | 待真机与人工标定 | 2026-11-16 |
| 同上 `:70` | C4 `A267` 的 `quality_distribution` 需要 `scores` 来源 | 明确边界，待来源 | 2026-11-16 |
| 同上 `:71` | C5 多 worker / 多实例部署后重评 A355/A376/A384 | 待部署形态变化 | 2026-11-16 |
| `docs/work/oa4rust/plans/2026-12-09-001-oa4rust-full-lifecycle-closure-master-plan.md`（frontmatter + §断裂点） | F1 ContentDocumentsView 调未定义 `listCanView`；F2 `/queryview/search` 无 handler；F3 团队归属用全量名册；F4 抄送/收藏/浏览闭环待核；F5 PP_C_TASK 只读快照且 count 实为 touch；F6 `x_message_consume` 只读、consumer 按组非按人；F7 硬编码 im 组、待办无 person 过滤；F8 attendance 静默 null | `status: plan-for-implementation`（rev1） | 2026-12-08 |
| `docs/work/oa4rust/plans/2026-12-07-001-oa4rust-three-end-refactor-roadmap.md`（§1.1–1.2） | Blocker B1 内容文件上传假闭环；B2 审批后列表不刷新；B3 审核列表 document 域 vs 详情 article 域；B4 不得删 `/api/log/list`；High H1–H12 | 审计路线图，未实施 | 2026-12-07 |
| `docs/work/oa4rust/notes/2026-12-07-001-oa4rust-ia-next-targets.md`（§最高优先） | 后端字段吞噬：handler SELECT 17–22 列只序列化 3 字段（TOP 目标） | 开放 | 2026-12-07 |
| `docs/work/oa4rust/audits/2026-12-09-001-enterprise-final.md`（§收尾） | t2 生命周期审计报告未入库 | 待确认 | 2026-12-09 |
| `docs/work/augmentor/plans/2026-11-08-002-audit-augmentor-fullstack-optimization-plan.md:3` | augmentor 全栈优化计划 | `status: active` | 2026-11-08 |
| `docs/work/augmentor/plans/2026-11-08-004-feat-enterprise-ai-platform-plan.md`（收官注记） | `capabilities.py` 与 `CAPABILITY_MATRIX.md` 未建，转交 `2026-09-21-001` Phase 2 | 该计划 `status: completed`；被转交计划在 docs 中不存在 → 待确认 | 2026-10-14 / 2026-12-11 |
| `docs/work/laiyipao/audits/2026-11-29-035-round124-mastery-node-state-report.md`（§1） | 第四态 ai-recommended 节点级口径（SPEC O1 观察项） | 不在本轮范围 | 2026-11-29 |
| `docs/work/cross/ops/2026-11-12-001-remaining-ledger-inventory.md`（§） | laiyipao 15 条已知边界（要凭证 / 要拍板 / 要真机）；augmentor 27 笔 M 级（A267…A385）；oa4rust P0-2/P1-1/P1-3/P2-1 | 历史台账，部分转 open-value backlog | 2026-11-12 |
| `docs/work/cross/ops/2026-11-14-001-current-state.md:58`、`:167` | 该文档称“真实仍开着的待办 0” | 与上列 2026-11-16 起条目口径冲突 | 2026-11-15 |

说明：`docs/shared/solutions` 63 篇为已沉淀解法记录，grep 未发现开放标记；仅 3 篇有 status 字段（2 篇 `superseded`、1 篇 `completed`），其余无状态字段 → 待确认是否需统一。

## 三、代码 TODO 热点

原始普查（`git grep -n -I -E 'TODO|FIXME|HACK|XXX|DEPRECATED'`）：全仓 145 行；按扩展名 `.md` 84、`.ts` 24、`.rs` 11、`.py` 5、`.yaml` 5、`.go` 4、`.js` 3、`.vue` 3。按路径首段：docs 78、oa4rust 45、laiyipao 14、augmentor 6、auto-checkin 1、llm-lab 0。

去掉变量名（`TODO_PATH`、`REAL_TODOS`、`TODO_STATUS_TONES`）、占位符（`LYP-2026-XXXX`）、测试哨兵（`GATE-HACK`、`\uXXXX`）与 Go 标准库 `context.TODO()` 后，真正有语义的标记只有：

| 位置 | 内容 | 判定 |
|---|---|---|
| `oa4rust/backend/tests/parity/mod.rs:33` | `// TODO(stub): reference corpus not yet captured in this environment.` | 环境依赖（参考栈不可得） |
| `oa4rust/backend/tests/parity_runner.rs:16`、`:20`、`:42`、`:227`、`:244` | external TODO：参考语料缺失时干净 skip | 环境依赖，非代码缺陷 |
| `oa4rust/backend/crates/processplatform_assemble_surface/tests/R210.manageListPagination.contract.test.ts:4`、`:52`、`:112` | 描述“9 处 FIXME(O10) manage list 占位错乱” | 历史说明：`git grep 'FIXME(O10)'` 在 src 中 0 命中 → 已修复 |
| `oa4rust/backend/crates/shared/src/middleware/constants.rs:450` | `ADMIN_WRITE_DEPRECATED_PREFIXES` 常量 | 有意的废弃前缀清单，非 TODO |
| `laiyipao/server/internal/service/ctx_audit_test.go:27`、`resolve_user_ctx_test.go:135`、`:150` | `context.TODO()` / 守卫断言 | 非标记 |
| `augmentor/tests/unit/test_validation.py:641`–`:646` | “TODO”作为 forbidden pattern 测试夹具 | 非标记 |
| `auto-checkin/package-lock.json:1701` | base64 哈希中含 `XXX` | 误报，实际 0 |

热点文件（含误报）：`oa4rust/frontend/apps/desktop/src/views/R47.workbenchTodoFields.contract.test.ts`（8）、`oa4rust/backend/tests/parity_runner.rs`（5）、`augmentor/tests/unit/test_validation.py`（4）、`laiyipao/admin/tests/r5Mapping.contract.test.ts`（4）。结论：仓库没有堆积成片的 TODO 注释；主要“未闭环”载体是文档台账，而不是代码标记。

## 四、进行中倡议清单

Hindsight 在本工作区禁用，无法用 `hindsight_list_pages`/`hindsight_read_page` 提取；以下从文档 frontmatter 与正文归纳。标注“已在做、不要重复提议”的方向为：不要重新提议从零做这些方向，应先读对应文档确认进度。

| 倡议 | 依据 | 状态 |
|---|---|---|
| oa4rust 三端全生命周期闭环（七维递归审计，R0→R4+，连续 3 轮零发现才收敛） | `docs/work/oa4rust/plans/2026-12-09-001-oa4rust-full-lifecycle-closure-master-plan.md` frontmatter | `plan-for-implementation`，2026-12-08 rev1 |
| oa4rust IA 业务重建百轮 | `docs/work/oa4rust/audits/2026-12-07-001-oa4rust-ia-100rounds-baseline.md`（R66–R86 台账，分支 `ia-business-rebuild-100r`） | 进行中（文档证据） |
| oa4rust 后端字段吞噬 / IA 下一目标 | `docs/work/oa4rust/notes/2026-12-07-001-oa4rust-ia-next-targets.md` | 已列 Top10，未实施 |
| oa4rust 三端重构路线图（Blocker/High/Medium/Low） | `docs/work/oa4rust/plans/2026-12-07-001-oa4rust-three-end-refactor-roadmap.md` | 审计成稿 |
| augmentor 全栈优化 | `docs/work/augmentor/plans/2026-11-08-002-audit-augmentor-fullstack-optimization-plan.md:3` | `status: active` |
| laiyipao 逐轮审计（round1–124） | `docs/work/laiyipao/audits/` 447 篇；`2026-11-29-035-round124-mastery-node-state-report.md` verdict=PASS | 轮次制进行中 |
| open-value backlog 批 A/B/C | `docs/work/cross/ops/2026-11-16-001-open-value-backlog.md` | 开放（A 安全残留、B 待排、C 待外部事实） |
| laiyipao 文档站 P6-12 余项 | 同上 `:56` | 开放 |

已定决策/已结案（来自台账）：cross current-state 于 2026-11-15 结案 augmentor Backlog A 27/27、laiyipao 15 条已知边界、oa4rust 交接 §4 6 条；技术债 TD-1/TD-2 已修复，TD-3（chromadb 服务端漏洞）已接受（嵌入式不可达）。已知坑：pnpm 不得覆盖 vue 3.4.21 家族（uni-app H5 运行时 TypeError）；laiyipao 小程序端已移除但 oa4rust mobile 的 mp-weixin 构建仍在。

## 五、仓库卫生

- CI：`.github/workflows/` 9 个文件 —— `oa4rust-ci.yml`（29,504 B）、`laiyipao-ci.yml`（22,341 B）、`ai-platform-ci.yml`（11,034 B）、`ai-platform-cd.yml`（6,838 B）、`oa4rust-supply-chain.yml`（4,255 B）、`oa4rust-web.yml`（3,883 B）、`warnings-gate.yml`（3,110 B）、`docs.yml`（2,872 B）、`auto-checkin-ci.yml`（2,405 B）。多数在 push/PR 触发，supply-chain 另有 schedule。门禁维护面大（两个超大 workflow）。
- `scripts/`：10 个脚本（`check-warnings.mjs` 26,620 B、`multi-instance-check.mjs` 11,506 B、`seed_java.py` 12,126 B、`check-slo.mjs`、`trace-pull.mjs`、`assert-no-warnings.sh`、`check-license-headers.mjs`、`add-license-headers.sh`、`rust-env.sh`）+ `tests/` + `__pycache__/`。
- 根目录杂物（只记录，不清理）：`coverage.xml` 3.07 MB（未跟踪，`.gitignore:168` 拦截）；`node_modules/` 36.4 MB / 428 文件（`.gitignore:27`）；`.venv-docs/` 87.3 MB / 19,310 文件（`.gitignore:287`）；`%SystemDrive%/` 0.9 MB / 3 文件（`.gitignore:740`，内容为 Windows Caches 数据库）；`site/` 7.0 MB（`.gitignore:288`）；`.pytest_cache/` 1.3 MB；`.playwright-cli/`；`data/` 与 `_x/` 为空目录。
- 本地工具目录：`.tools/` 3,069.7 MB（158,679 文件）、`.agents/` 435.6 MB、`.git/` 481.6 MB、`.agent-teams/` 35.4 MB、`.dsh-ops/` 1.4 MB、`.workbuddy/` 0.4 MB、`.workbuddy-ai/`、`.trae/`、`.zcode/`。
- 工作树状态：`git status --porcelain` 0 条；HEAD `f159b062e`；8561 个 tracked 文件；`.gitignore` 649 行。

## 六、最近约 200 条提交主题分布（git log -200）

时间范围 2026-12-10 → 2026-12-14，其中 merge 提交 44 条。按 Conventional Commits 前缀：`fix` 111、`feat` 30、`chore` 22、`docs` 13、`test` 10、无前缀 9、`ci` 2、`style` 2、其他 1。按 scope：`desktop` 35、`oa4rust` 22、`mobile` 20、无 scope 16、`deps` 11、`file` 9、`attendance` 8、`process` 7、`org` 6、`message` 6、`approval` 5、`cms` 5、`deps-dev` 5、`workbench` 3、`ppsp` 3。主题以 oa4rust 前端（desktop/mobile）修复为主，其次是依赖与后端流程模块。

## 七、证据来源

- 命令：`git rev-parse --short HEAD`、`git log -200 --format=%s`、`git ls-files`、`git status --porcelain`、`git grep -n -I -E 'TODO|FIXME|HACK|XXX|DEPRECATED'`、`git check-ignore -v ...`、`Get-ChildItem -Recurse | Measure-Object Length -Sum`。
- 配置：`oa4rust/package.json`、`oa4rust/backend/Cargo.toml`、`laiyipao/server/go.mod`、`laiyipao/admin/package.json`、`laiyipao/miniapp/package.json`、`augmentor/pytest.ini`、`augmentor/web/package.json`、`auto-checkin/package.json`、`llm-lab/pyproject.toml`。
- 文档：`README.md` 及 5 个子项目 README；`docs/work/cross/ops/2026-11-14-001-current-state.md`、`2026-11-12-001-remaining-ledger-inventory.md`、`2026-11-16-001-open-value-backlog.md`；`docs/work/oa4rust/plans/2026-12-09-001-...master-plan.md`、`2026-12-07-001-...roadmap.md`、`docs/work/oa4rust/notes/2026-12-07-001-...next-targets.md`、`docs/work/oa4rust/audits/2026-12-09-001-enterprise-final.md`、`2026-12-07-001-...100rounds-baseline.md`；`docs/work/augmentor/plans/2026-11-08-002-...`、`2026-11-08-004-...`；`docs/work/laiyipao/audits/2026-11-29-035-round124-mastery-node-state-report.md`。
- 未使用：Hindsight（本工作区禁用）；未跑全量测试或构建（任务约束）。

---

## 补充核验（attempt 5）

方法：不重写原文，仅用独立命令/读码抽查既有论断；`[核对]`=命中、`[修正]`=数字不符并给出正确值、`[新增]`=原文未载但值得补证的细节。本轮共核验 15 条：核对 11 / 修正 2 / 新增 2。所有证据均为相对路径统计或命令输出，未写真值或环境定位信息。

- [核对] 摘要第 4 点 / 一表 oa4rust 规模（backend 89,778 MB、node_modules 658 MB、vendor 456 MB） → `Get-ChildItem -Recurse | Measure-Object Length -Sum`：oa4rust\backend=89,777.8 MB/128,173 文件、oa4rust\node_modules=657.7 MB/49,730、oa4rust\vendor=456.2 MB/4,263，四舍五入与原文一致。
- [核对] 五节 CI 清单（9 个 workflow 及字节数） → `Get-ChildItem .github\workflows`：恰 9 个，`oa4rust-ci.yml`=29,504 B、`laiyipao-ci.yml`=22,341 B、`ai-platform-ci.yml`=11,034 B、`warnings-gate.yml`=3,110 B、`auto-checkin-ci.yml`=2,405 B，逐项吻合（摘要第 12 点）。
- [修正] 五节 "`scripts/`：10 个脚本" → 实测顶层文件 **9 个**（`add-license-headers.sh` 2,091 / `assert-no-warnings.sh` 1,663 / `check-license-headers.mjs` 1,678 / `check-slo.mjs` 4,787 / `check-warnings.mjs` 26,620 / `multi-instance-check.mjs` 11,506 / `rust-env.sh` 2,155 / `seed_java.py` 12,126 / `trace-pull.mjs` 3,096 B）+ `tests/` + `__pycache__/`；原文自身也只列了 9 个名字，"10 个"为笔误，应改为 9。
- [核对] 五节根目录卫生体积 → 命令输出：coverage.xml=3.07 MB、`.venv-docs`=87.3 MB/19,310 文件、根 `node_modules`=36.4 MB/428 文件、`%SystemDrive%`=0.9 MB/3 文件、`site`=7.0 MB/94 文件，全部命中。
- [核对] 五节本地工具目录体积 → 命令输出：`.tools`=3,069.7 MB/158,679 文件、`.agents`=435.6 MB/40,265 文件、`.git`=481.6 MB/7,325 文件，命中。
- [修正] 摘要第 3 点 / 五节 "git status --porcelain 0 条、.gitignore 649 行" → 复核实测 HEAD=`f159b062e` ✓、`git ls-files`=8,561 ✓；但 `.gitignore`=**756 行**（非 649）；`git status --porcelain` 当前 **1 条**（`?? docs/work/cross/research/2026-12-14-next-evolution/`，即本产物目录本身），原盘点"0 条"应为写入本文件前的时点状态，结论"仓库干净"仍成立。
- [核对] 摘要第 8 点文档数量（按 plans+audits+notes+ops 口径） → 命令输出：cross=46、oa4rust=128、laiyipao=447、augmentor=8；`docs/shared/solutions` 递归 `.md`=63，全部吻合。
- [核对] 摘要第 10 点 / 三节 TODO 普查 → `git grep -n -I -E 'TODO|FIXME|HACK|XXX|DEPRECATED'`：总计 **145 行**；按扩展名 `.md`=84 / `.ts`=24 / `.rs`=11 / `.py`=5 / `.yaml`=5 / `.go`=4 / `.js`=3 / `.vue`=3，逐项吻合；按路径首段 docs 合计 78（74+同名拆分 4）、oa4rust=45、laiyipao=14、augmentor=6、auto-checkin=1，与原文一致。
- [核对] 二节 open-value-backlog 台账 A1–A5 / B3 / B4 / B6 / C1–C5 → `docs/work/cross/ops/2026-11-16-001-open-value-backlog.md` 读码：:41–:45=A1–A5、:53=B3(pending)、:54=B4(触发条件未到)、:56=B6、:67–:71=C1–C5，行号与事项逐条吻合。
- [核对] 二节 / 四节 F1–F8 与 master-plan 状态 → `docs/work/oa4rust/plans/2026-12-09-001-oa4rust-full-lifecycle-closure-master-plan.md`：frontmatter :4 `status: plan-for-implementation`、:5 `date: 2026-12-08`、:6 `rev: 1` 与原文一致；§1.2 :38–:45 的 F1–F8 描述（listCanView 未定义、/queryview/search 无 handler、团队归属全量名册、PP_C_TASK 只读快照、x_message_consume 按组、硬编码 im、attendance 静默 null）逐条命中。
- [核对] 二节 / 四节 "后端字段吞噬为最高优先、SELECT 17–22 列只序列化 3 字段" → `docs/work/oa4rust/notes/2026-12-07-001-oa4rust-ia-next-targets.md:9`、`:15`、`:27`–`:30`（B-1/B-2=17 列、B-3/B-4=22 列，均仅输出 id/createTime/updateTime），命中。
- [核对] 摘要第 11 点 / 四节 / 七节 "Hindsight 本工作区禁用" → 本轮两次调用返回同一原文：`Hindsight memory is disabled for this workspace.`（`hindsight_list_pages` 与 `hindsight_diagnose`），命中。
- [核对] 六节 git log 主题分布 → `git log -200 --pretty=format:%s` 统计：merge=44（`git log -200 --merges`）、fix=111、feat=30、chore=22、docs=13、test=10、无前缀=9、ci=2、style=2、其余 1(attendance)；scope desktop=35、oa4rust=22、mobile=20、deps=11、file=9、attendance=8、process=7、org=6、message=6、approval=5、deps-dev=5、cms=5，无 scope=9+7=16，与原文完全一致。
- [新增] 六节时间范围细化 → `git log -200 --pretty=format:%ad --date=short`：非 merge 提交 newest=2026-12-14 / oldest=2026-12-10（与原文一致）；44 条 merge 的日期为 2026-11-15 → 2026-12-07，即 merge 集中在更早窗口，非 12-10~12-14。
- [新增] 摘要第 9 点 / 二节 "真实仍开着的待办 0" 的精确字面出处 → `git grep` 命中三处：`docs/work/cross/ops/2026-11-12-001-remaining-ledger-inventory.md:3`、`:504` 与 `docs/work/cross/ops/2026-11-16-001-open-value-backlog.md:28` 明写"真实仍开着的待办 0"；原文标注的 `2026-11-14-001-current-state.md:167` 实为该句的边界定义（"上一轮明确登记、真实仍开着的待办"与"有结论地开着的诚实声明"之区分），:58 为"台账终态"节，二者是口径源头而非字面出处，建议综合者引用时以三处字面命中为准。
