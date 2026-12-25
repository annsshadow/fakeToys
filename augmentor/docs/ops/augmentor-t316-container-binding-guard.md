# augmentor t316：容器绑定守卫收紧与设计保留

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t316（timeline tree-3cdad65818f4113b） |
| attempt | 32a453c4-441d-49e1-9fc1-8c7924d2a5f0 |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | `c61917d879b040c85d7ea591ec0f27234734714f`（提交时 `git rev-parse HEAD`） |
| 判定 | 三点全部落地：compose 守卫不再空转绿、Dockerfile 字面断言有变异反证、设计保留入账；定向 15 passed，修复后定向 36 passed / 1 skipped，全量第三方红见 §4 逐条归因 |

## §2 依据与范围

t314 验收卡（经 t316 任务描述转达）对 `TestContainerBinding` 的三点：

1. **compose 守卫空转绿**：`docker/docker-compose.yml` 里唯一含 `AUGMENTOR_API_KEY` 的行是注释（:38），逐行循环一次都断言不到；要么此文件没有 deploy 服务时显式 skip 并打印原因（不得算通过），要么断言目标服务/端口真实存在。
2. **Dockerfile 支不钉字面值**：原断言只要求 `--host` 存在且没有 `127.0.0.1`，把 CMD 改成 `--host ::`（IPv6 通配）也绿；应收紧到字面断言，并加一条变异反证。含 IPv6 通配时必须改写基准并说明。
3. **跨主机本机开发源不比端口/协议**是设计保留：在 t251 台账验收节显式记录理由与残余风险，不改行为。

写域：`augmentor/**`。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动

- `tests/integration/test_security_config.py`：
  - 新增模块级 `_assert_compose_binding(path)`（t316①）：`yaml.safe_load` 解析 compose；**没有 `api` 服务时 `pytest.skip` 并打印原因**（显式跳过，不算通过）；有服务则断言 `api` 的 `ports` 里确实发布了容器 `8000`（uvicorn 的监听处）；对非注释的 `AUGMENTOR_API_KEY` 行断言不得带空串默认值 `${AUGMENTOR_API_KEY:-}`；出厂「整行注释」状态下要求保留一行可取消注释的注入示例（否则密钥行为既无约束也无指引）。
  - `TestContainerBinding::test_dockerfile_cmd_binds_all_interfaces_but_demands_the_key`（t316②）：把 exec 形式的 `CMD [...]` 解析成 argv，`--host` 的值必须**字面等于** `0.0.0.0`。消息与注释写明 IPv6 通配 `::` 为何不算：docker 默认只发布 IPv4 端口映射，`--host ::` 会让发布端口不可达；将来若真要双栈，必须同时改这里的基准、端口发布方式与 Dockerfile 注释。
  - 新增 `test_compose_guard_skips_explicitly_without_a_service`：用临时 compose 文件（只有注释与 `name:`）反证 skip 分支确实触发（`pytest.raises(pytest.skip.Exception)`），证明「无服务」不是静默通过。
  - 原来的 `test_compose_does_not_default_to_an_empty_key` 并入 `test_compose_api_service_exists_and_never_defaults_to_an_empty_key`。
- `docs/ops/augmentor-t251-auth-remainders.md` §5（t316③）：追加「设计保留」条目，写明跨主机本机开发源不比端口/协议的理由（两端都是本机名、写请求仍来自用户自己的机器、同机进程权限更高；锁死端口会让 vite 换端口就改配置）与残余风险（本机任意端口的页面可发起跨源写，仍受 Host/Origin 主机名约束；要收紧就把开发源加进 `web.cors_origins`，白名单分支做 scheme+host+port 全等）。不改任何行为。
- **附带修复（全量门禁当场撞出的两只旧红，与本任务改动无关）**：
  - `tests/unit/test_repo_secrets_guard.py:57`（t292 新增）与 `tests/test_secrets_leak.py:86`（t279 新增）：两处 `git ls-files -z` 子进程没传 `encoding=`，被 `test_subprocess_text_decoding.py` 的字节模式登记表判为未登记。按规则 A 显式 `encoding="utf-8", errors="surrogateescape"`（与原来逐段 `.decode("utf-8", "surrogateescape")` 同一具名编解码器，路径字节仍可往返），不登记白名单。
  - 测试面规模钉 `test_scanned_corpus_scale`：语料现量 (137, 521) 对钉住的 (137, 519)。+2 来自 t279 的 `tests/test_secrets_leak.py` 与 t292 的 `tests/unit/test_repo_secrets_guard.py` 两支测试文件（`git log --diff-filter=A` 现量），按「改数不改判据」钉到 521 并写明归因。

## §4 验证

- **定向**：`python -m pytest -q --no-cov tests/integration/test_security_config.py` ⇒ **15 passed**。
- **关联族**：`test_security_config.py` + `test_vuln_audit_l277.py` + `test_api_security.py` + `test_serve_config_wiring_l97.py` ⇒ **149 passed**。
- **变异反证（t316②）**：临时把 `docker/Dockerfile` 的 CMD 改成 `--host ::` ⇒ 守卫红（`assert '::' == '0.0.0.0'`，1 failed）；还原后 1 passed，且还原后文件字节与原文一致（读取比较 true）。
- **变异反证（t316①）**：临时把 compose 端口发布改成 `:9000` ⇒ 守卫红（`assert any(p.endswith(":8000"))`，1 failed）；还原后 1 passed，字节一致。
- **全量（第一次）**：2 failed / 11122 passed / 3 skipped / EXIT 1（1037.61s）⇒ 两只旧红（子进程字节模式未登记 ×2、语料规模钉）与本任务改动无关，按 §3 附带修复后单跑 ⇒ 12 passed / 1 skipped。
- **全量（第二次）**：作废。运行期间其他成员正在改 `Settings.tsx`、`deploy/README.md`、`docker/.env.example` 与提交 t353 台账，日志只落 EXIT 1、`lastfailed` 里 34 条经复跑均不再失败，不作为证据。
- **全量（第三次，JUnit XML 取证，14:39:19 起 1016.90s）**：`tests=11127, failures=6, errors=1, skipped=3`，EXIT 1。逐条归因，**没有一条落在本任务改动上**：
  - `test_secrets_leak`（1）与 `test_comment_refs_a184`（5）：全部指向 t353 台账第 26 行反引号里的 docker 子目录 README（不存在）与第 43 行的 augmentor README 第 242 行（落点不是代码），以及 t108 台账第 55 行的 api.ts 第 610 行（被后续提交 `27163cde3` 改动行号后失效）；`runtime_ns`、`scratch+scratch_missing` 两个棘轮计数也由这些他人文档抬高。本任务台账与 t251 台账在 a184 census 里贡献 0 条死引用。
  - `test_upload_ceiling_l87`（`{'Settings.tsx': 1}`）与 `test_config_gates_l82` 的 teardown ERROR：当时 `Settings.tsx` 正被 t350 改到一半、a184 失败留下探针文件；t350 提交 `c2180dce4` 后复跑这两族 ⇒ 通过。
  - 3 skipped 均为环境性显式跳过（`.local.keys` 不在仓库、导出开关未开、工作树根无真实 data/），不算通过。
- **修复后定向复跑**：`test_security_config.py` + `test_subprocess_text_decoding.py` + `test_repo_secrets_guard.py` + `test_secrets_leak.py` + `test_export_census_…_l177.py` ⇒ **36 passed, 1 skipped**（skip 为 `.local.keys` 缺失）；守卫族 `test_comment_refs_a184.py` + `test_doc_line_refs_l79.py` + `test_line_ref_content_audit_l342.py` + `test_dot_claim_l342.py` + `test_upload_ceiling_l87.py` + `test_config_gates_l82.py` + `test_ledger_hash_reachability_l270.py` ⇒ **479 passed, 5 failed**，5 条失败仍全部是上面 t353 / t108 文档的引用与棘轮计数，非本任务文件。

## §5 结果与遗留风险

**结果**：compose 守卫从「空转绿」变成带真实断言的守卫，且无服务时的 skip 分支本身有反证；Dockerfile `--host` 钉到字面 `0.0.0.0`，`::` 变异被守卫抓住；第三点作为设计保留写入 t251 台账，理由与残余风险都有据可查。

**遗留风险**

- 守卫只钉 IPv4 基准：若将来容器运行时确实需要双栈，`--host ::` 会被守卫拦下，必须同时改基准、端口发布与 Dockerfile 注释（有意如此，防半改）。
- compose 的密钥行为目前是「整行注释」：一旦有人在 compose 里启用密钥，守卫只保证不出现空串默认值，不保证值非空（值来自部署环境）。
- 设计保留本身的风险（本机任意端口开发源）见 `docs/ops/augmentor-t251-auth-remainders.md` §5。
- **全量门禁当前仍红，但红在他人文档**：t353 台账第 26 行与第 43 行的两处死引用、t108 台账第 55 行的死行（t128 后续提交 `27163cde3` 改动 api.ts 行号所致），以及被它们抬高的 a184 棘轮计数；归属 t353（sec-doc-audit）与 t128 后续改动，需由对应负责人改写引用后复跑 a184。本任务未改他人台账与守卫常数，避免掩盖问题。
