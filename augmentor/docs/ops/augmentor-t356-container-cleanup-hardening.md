# augmentor t356：CI 容器清理与 Docker 凭据收口

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t356（timeline tree-3cdad65818f4113b，承接 t343 Medium-2 与 t353 §5 遗留） |
| attempt | 690564ee-bc52-4a5c-90ed-232e45d1e965 |
| 执行主体 | sec-doc-audit（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | `4dc9b1e9e875b15dfc61fbdba2d41b6b3e4c5231`（台账首个提交 `c78cdfaf5` 的真实父提交；初稿采样时为 `ce25399fe`，随后并发提交 t354 落地，故作此校正） |
| 判定 | 完成：三处清理/凭据缺口已修，静态与本地模拟验证通过；未运行真实 CI/Docker |

## §2 依据与范围

t343 审计 Medium-2：`scripts/postgres-service/action.yml` 启动 `ci-postgres-<run>-<job>` 容器后无任何 trap，失败路径 `docker logs` 后直接 `exit 1`，容器留在 runner 上；`.github/workflows/ai-platform-ci.yml` 的 `docker run -d --name ai-ci` 无 `--rm`，健康检查失败时依赖 `ai-ci` 仍存活才能取日志，清理只在末尾 `if: always()` 步骤；`.github/workflows/ai-platform-cd.yml:181-184` 远端 `docker login` 写入的凭据不登出，且 `docker image prune -f` 是全量的、会连带删除同机其他项目镜像。

写域：`scripts/postgres-service/action.yml`、`.github/workflows/ai-platform-ci.yml`、`.github/workflows/ai-platform-cd.yml`、本台账。未改 `augmentor/Dockerfile`（publish-image 已给镜像加 `org.opencontainers.image.title` 等 label，CD 端可按 label 收窄 prune），未改产品代码、测试与其他项目文件。

## §3 改动

- `scripts/postgres-service/action.yml:48-62`：`docker run` 前注册 EXIT trap `cleanup_on_exit`（`:50` 起）；失败（`rc≠0`）且容器已启动时，若日志尚未输出则先 `docker logs` 到 stderr，再 `docker rm -f` 定向删除；成功路径不动容器（后续 callers 的迁移/测试步骤仍要用它）。`docker run` 自身失败（`container_started=0`）不清理。原超时分支改为 `docker logs ... || true` 并置 `logs_dumped=1`（`:84-85`），避免 trap 重复输出。
- `.github/workflows/ai-platform-ci.yml:263-264`：加注释说明不加 `--rm` 的原因（失败日志步骤需要容器存活），清理由末尾 `if: always()` 的 `docker rm -f ai-ci` 负责；`:277` 改 `docker logs ai-ci || true`；`:302` 清理步骤加注释「只清理本次命名容器，不做全量 image prune」。
- `.github/workflows/ai-platform-cd.yml:181`：远端脚本 login（`:182`）之前加 `trap 'rc=$?; docker logout <registry> || true; exit $rc' EXIT`，成功/失败都登出且保留退出码；`:185` 全量 `docker image prune -f` 收窄为 `--filter 'dangling=true' --filter 'label=org.opencontainers.image.title=AI Training Data Platform'`。

## §4 验证

- `python scripts/ci-yaml-check.py scripts/postgres-service/action.yml .github/workflows/ai-platform-ci.yml .github/workflows/ai-platform-cd.yml` ⇒ 三个文件均 `parsed`，EXIT 0。
- 从 action.yml 解析出的真实 `run` 脚本 `bash -n` ⇒ EXIT 0；CD 远端脚本（本地展开模拟后）`bash -n` ⇒ EXIT 0。
- 用 stub `docker`（不连真实 Docker）执行解析出的 action 脚本，覆盖四种路径：
  - `docker run` 失败 ⇒ EXIT 125，无 logs、无 rm（不清理未启动的容器）；
  - 就绪超时 ⇒ EXIT 1，日志只输出一次，`docker rm -f ci-postgres-1-test` 执行；
  - `CREATE DATABASE` 失败 ⇒ EXIT 1，trap 输出日志一次并 `docker rm -f`（`bash -x` 逐行确认）；
  - 成功 ⇒ EXIT 0，无 logs、无 rm。
- CD trap 语义模拟：`trap 'rc=$?; docker logout ... || true; exit $rc' EXIT` 在成功（exit 0）与失败（exit 1）两条路径都执行登出，退出码不变；prune 行按两个 `--filter` 传给 docker。
- `git diff --check` ⇒ EXIT 0。
- 未运行真实 Docker/CI，未启动浏览器或 dev server；本机无 Docker daemon，行为验证以 stub 为准。

## §5 结果与遗留风险

**结果**：pg-service action 失败即清理并保日志；ai-platform-ci 的失败日志不再依赖容器存活、清理保持定向；ai-platform-cd 登出远端凭据并把全局 prune 收窄到本产品镜像。

**遗留风险 / 待办归属**：

- callers（`oa4rust-ci.yml` 6 处、`oa4rust-web.yml` 1 处、`laiyipao` ci.yml 1 处）在 action 成功之后还有迁移/测试步骤；若这些步骤失败，`ci-pg` 容器会留到 job 结束。托管 runner 随 job 销毁，不累积；自托管 runner 需要 caller 级 `if: always()` 清理步骤，属 CI 维护者后续项。
- prune 带 label 过滤后，若历史 dangling 层不带该 label 会保留；这是「不误删同机其他项目镜像」的取舍，磁盘增长有限。
- `ai-platform-cd.yml:189-193`：`AI_PLATFORM_URL` 未配置时健康检查直接 exit 0（原有行为，未改）；部署有效性因此依赖该变量配置，属部署环境维护者。
