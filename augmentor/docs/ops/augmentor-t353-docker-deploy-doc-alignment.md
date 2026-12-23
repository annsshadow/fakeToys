# augmentor t353：Docker 部署文档口径对齐与 0 字节遗留清理

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t353（timeline tree-3cdad65818f4113b，承接 t343 Medium-1） |
| attempt | b032539a-e9fd-4611-a73a-7bb8aa6d24ac |
| 执行主体 | sec-doc-audit（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | `9961a3edf461ce192c18aaf4611e368ac2e55fbd`（提交时 `git rev-parse HEAD`） |
| 判定 | 完成：文档与 compose 真实行为一致，compose 默认与产品代码未动；静态核对通过 |

## §2 依据与范围

t343 审计 Medium-1：`augmentor/deploy/README.md:39` 原先让用户在 `.env` 填 `AUGMENTOR_API_KEY` 后直接 `docker compose up`，但 `augmentor/docker/docker-compose.yml:38` 的注入行是注释（:36-37 写明 t164 起不能传空串、默认不传，需要时取消下一行注释），`.env` 的值不会进容器；同 README 的新注又说容器部署必须填它。`augmentor/docker/.env.example:28-30` 的旧注释「留空时仅放行回环写」没有说明 compose 默认不注入，也未区分「未设置」与「设成空串」。

写域：`augmentor/deploy/README.md`、`augmentor/docker/.env.example`、本台账与仓库根 0 字节未跟踪文件 `OPTIMIZATION_LOOP.md`。未改 `docker-compose.yml`、`Dockerfile`、产品代码、测试或其他项目文件。

## §3 改动

- `augmentor/deploy/README.md:39-40`：步骤 B 改为在 `.env` 填模型密钥与 `API_PORT`；写鉴权口令须在 `.env` 填好后再取消 `docker-compose.yml:38` 的注释，并明说 compose 默认不把它注入容器。
- `augmentor/deploy/README.md:48-49`：在「容器部署必须填」的说明后补充「compose 默认不注入，填好 `.env` 后还要取消 `docker-compose.yml:38` 的注释；不要改成空串默认（t164 起空串会被当作配置错误、进程不起）」。
- `augmentor/docker/.env.example:29-30`：注释改为「未设置时服务端仅放行回环写（设了就不能是空串）」并加一行「compose 默认不注入本变量，需取消其中该变量那行注释」；`:31` 的键值行保持为空模板，CRLF 行尾保留。
- 删除仓库根 0 字节未跟踪文件 `OPTIMIZATION_LOOP.md`（`git ls-files --error-unmatch` 报未跟踪，`git status --porcelain` 原为 `??`；删除后不存在、无需入库）。
- 同类表述排查：`augmentor/docker/` 下只有 `Dockerfile` 与 `docker-compose.yml`（无独立 README）；`augmentor/README.md` 无 compose 部署步骤；其余提到该变量的 `augmentor/docs/ops/augmentor-t164-*.md`、`augmentor-t316-*.md` 与优化账本均为历史记录/守卫说明，不构成新部署指引，未改。

## §4 验证

- 静态核对（Python 断言 + `nl -ba`/`grep`）：`augmentor/docker/docker-compose.yml:35-38` 仍为注释、未改；README:39-40 与 :48-49 均明确「取消 docker-compose.yml:38 的注释」；`.env.example:29-30` 已注明默认不注入与空串不可用。
- `git diff --quiet -- augmentor/docker/docker-compose.yml augmentor/docker/Dockerfile` ⇒ EXIT 0（compose 与 Dockerfile 零改动）。
- `git diff --check -- augmentor/deploy/README.md augmentor/docker/.env.example` ⇒ EXIT 0。
- `test ! -e OPTIMIZATION_LOOP.md` ⇒ EXIT 0；`git ls-files --error-unmatch OPTIMIZATION_LOOP.md` 在删除前报未跟踪。
- 仅文档/模板注释改动，未运行测试或 Docker；未启动浏览器、未启动 dev server。

## §5 结果与遗留风险

**结果**：按 compose 的真实行为（默认不注入、需要时取消注释、空串不可用）修正了部署步骤、必填说明和 `.env.example` 注释；默认仍安全且未改 compose 语义。根目录 0 字节遗留已清除。

**遗留风险 / 待办归属**（t343 Low，仅登记，本任务不改其他项目）：

- `augmentor/docs/ops/augmentor-t316-container-binding-guard.md:39`「全量（待填）」：属 aug-owner（该文件尚未跟踪、他人进行中）。
- `README.md:242`（仓库根）全量 11076 passed 与 `augmentor/docs/ops/augmentor-t251-auth-remainders.md` 的 11119 passed 不一致：属 augmentor 维护者，需一次当前全量复跑定值（t364 已把该计数改为不随版本漂移的表述，复跑定值仍归维护者）。
- 8 份 laiyipao 台账缺独立「结果」节及元数据不全（t308/t311/t312/t317/t319/t324/t337/t341）、其他元数据不全的 augmentor/oa4rust 台账：属对应项目台账作者补齐。
- Docker 清理缺口（`scripts/pg-service/action.yml` 的 `ci-pg-<run>-<job>` 容器无 trap 清理；`ai-platform-ci.yml` 未 `--rm`、`ai-platform-cd.yml` 无 logout 且全局 prune）：属 CI/脚本维护者；当前 CI 均为托管 runner，仅自托管时累积。
- 文档只能引导用户取消注释：compose 里启用后仍需部署者自行保证值非空且不入库；若将来改为 `:?` 显式必填或默认注入，需同步 `augmentor/tests/integration/test_security_config.py` 的守卫与文档，本任务按约束未做。
