# 三线部署通道只读核查（部署通道审计）

- 类型：**只读侦察 / 据实结论**（不改业务代码、不连服务器、不执行部署、不提交）
- 任务：AgentTeams `later-laiyipao-sprint` / t15（R660 独立终审官，本轮换"部署通道审计"角色）
- 用户方向来源：m05064（主线推进 oa4rust + laiyipao + augmentor 三线并进；每完成一轮大验证部署测试服对应位置）
- 审计基准：仓库 `main`，核查时 HEAD `738a9d14b`（R660 t8 F1 修复提交；本核查未与之抢资源、未改工作树）
- 纪律：真值脱敏（域名一律 `<YOUR_TEST_DOMAIN>`），**未读** `.local.keys` / `config.env` / `remote-config.env` / `.env` 等真值文件，未回显任何密钥/口令/真域名/真实主机地址；未连任何服务器、未跑任何部署命令。
- 用途：给 captain 的"每轮大验证后部署测试服"编排提供据实前置判断；本文只给只读结论，不替 captain 拍板、不解锁任何凭证。

---

## 0. 一句话结论

| 线 | 通道完备度 | 本轮结论 | 关键依据 |
|---|---|---|---|
| laiyipao | 手册 + systemd + nginx 片段 + 门禁脚本 + 回滚齐备 | **可部署**（前置：产物构建 + 真值环境就位；include 锚点口径需先消歧） | `laiyipao/deploy/README.md` / `cd-dry-run.mjs` |
| oa4rust | 通道存在，但**仓库内无权威 nginx 对外前缀定义** | **阻塞（文档缺口，非通道故障）** | 台账 13.1；`backend/deploy/*.conf` 只有内部 `/api/{module}` 灰度路由 |
| augmentor | 本地交付完备，远程 CD 默认关闭且卡 Secrets | **阻塞（凭证超会话边界）** | `.github/workflows/ai-platform-cd.yml:110-140` |

> 三线"通道形态"确实同构（统一域名子路径 + `oa4rust-test` SSH 别名 + scp + nginx location include），但**可部署程度分化明显**：laiyipao 可立即按手册执行，另两线各有独立阻塞，不能一概说"三线齐备即可部署"。

---

## 1. laiyipao —— 可部署（前置条件明确）

### 1.1 证据（均为仓库内只读文件）

- 部署手册：`laiyipao/deploy/README.md`（81 行）给出完整三步：交叉编译三个 Go 产物（`:40-45`）→ 前端烘焙 API 地址构建（`:47-50`）→ scp 上传 + 安装 + 重启（`:52-59`），并有 systemd/nginx/bin/admin/h5/DB 五类回滚步骤（`:62-74`）。
- systemd unit：`laiyipao/deploy/systemd/laiyipao.service`（21 行）完整——`ExecStart=/usr/local/laiyipao/bin/lyp-server-amd64`（`:12`）、`EnvironmentFile=/usr/local/laiyipao/etc/config.env`（`:11`，注释明写含口令且 600）、`Restart=on-failure`（`:13`）。
- nginx 片段：`laiyipao/deploy/nginx/laiyipao-test.conf`（64 行）三个 location 齐备——`/laiyipao-api/` → `proxy_pass http://127.0.0.1:9020/`（`:10-19`）、`/laiyipao-admin/` alias（`:22-38`）、`/laiyipao-h5/` alias（`:41-64`）。
- 冒烟端点：`laiyipao/server/internal/httpapi/routes.go:72` 挂 `GET /healthz`，实现在 `:451-453`（返回 `{"ok":true,"time":...}`，不碰库）；`readyz` 在 `:455-460` 做 `DB.Ping`。e2e 脚本用 `$base/healthz` 判活。
- 发布门禁：`laiyipao/scripts/cd-dry-run.mjs` 是零副作用 dry-run（只读文件、不连服务器、不读真值内容），六项检查：产物齐全、前端 dist、配置模板、`.local.keys` 存在且被 ignore（**只判断存在性与 ignore 规则，不读内容**）、单实例守卫 env-only、无真值嫌疑入库。
- 脱敏护栏：`.gitignore:157-169` 拦 `.env` / `.env.*` / `*.env` / `*.local.keys` / `remote-config.env`；`cd-dry-run.mjs` 的 `no_secrets_in_tracked_templates` 检查只放行回环 `127.x` 与通配 `0.0.0.0`，其它真实 IP / 口令形状一律拦。

### 1.2 需要从实标注的两处口径问题（非阻塞，但部署前应消歧）

1. **nginx include 锚点矛盾**：`laiyipao/deploy/README.md:21` 与 t9 侦察说"挂进 `ccy.conf` 的测试域名 server 块"，但当前 `laiyipao-test.conf:2-7` 的注释明写"**不挂进 ccy.conf**，目标 VHost 是 `home.conf`"。两处指different VHost。按当前 conf 注释（更贴近实际安装步骤 `:4-6`）应以 `home.conf` 为准；README §1 的 `ccy.conf` 表述疑为旧稿。**这不影响 conf 本身的正确性**（location 片段可独立 include），但编排"手动 scp + include"时必须选对 VHost，否则 API 请求会被 HTTPS 白名单校验拦截。此为文档陈旧，非代码缺陷。
2. **C26 / mkdocs 死部署已澄清**：`docs/work/cross/ops/2026-12-15-001-later-feasibility.md:22,98` 记录 MkDocs 三件套与 gh-pages 死引用已删（`79f3ee34e`）。本次核查确认 `laiyipao/deploy/` 下**无任何 mkdocs/docs 静态路径**（grep 无命中），当前 nginx 只有 api/admin/h5 三端 location——即"文档站"从未占用 laiyipao 测试服部署路径，C26 与本轮部署通道无交叉，无需额外动作。

### 1.3 laiyipao 结论

**可部署**。放行前置：①三端产物构建成功；②真值由部署环境注入（本地 `.local.keys` / 远端 `config.env` 就位，本核查未验证其存在或内容）；③执行者按 `home.conf` 而非 `ccy.conf` 挂 include。满足后按 README §3–§4 执行并有回滚路径。

---

## 2. oa4rust —— 阻塞（仓库内无权威 nginx 对外前缀定义；文档缺口，非通道故障）

### 2.1 证据

- 仓库内与 oa4rust 部署相关的 nginx 文件仅 5 个，全在 `oa4rust/backend/deploy/`：
  - `nginx.conf`（440 行）：文件头 `:4-8` 自述是"**U9 灰度迁移 nginx 路由配置示例**"，按 `/api/{module}/*` 前缀分发（attendance/control/express/meeting→Rust `127.0.0.1:3000`，其余→legacy `127.0.0.1:8080`）；server 块 `listen 8081`（`:187`），实际业务 location 只有 `location ~ ^/api/(attendance|control|express|meeting)/`（`:215`）。
  - `nginx-auth-routes.conf`（21 行）：`location ~ ^/api/(authentication|person|password|reset|secret)(/|$)`（`:7`），同样只有内部 `/api/...` 模块路由。
  - `nginx-auth-routes-rust-drill.conf`、`auth-rollback-drill.sh`、`toggle_module.sh`：灰度演练/回滚脚本，无对外前缀定义。
- **全仓无 `/oa4rust/`、`/oa4rust-h5/`、`/oa4rust-api/`、`/oa4rust-ws/` 的 `location`/`alias`/`proxy_pass` 权威定义**（限定目录 grep 无命中）。
- t9 侦察 `docs/work/cross/ops/2026-12-15-002-three-project-evolution-recon.md:122` 已标注同一事实：对外前缀"仓库内无权威 nginx 定义（台账 13.1 标注'上线前需部署侧确认前缀反代口径'）——与 laiyipao 手册相比的文档缺口"；`:151` 亦列为部署同步前置第 4 条。本次**独立核实一致**。

### 2.2 分析

- oa4rust 的 `backend/deploy/*.conf` 解决的是"进到后端后 /api/{module} 怎么灰度分发"，不是"测试域名上 /oa4rust* 对外前缀怎么反代/alias 静态目录"。两者是不同层，**不能拿内部灰度 conf 充当对外前缀权威定义**。
- 后果：每轮"部署测试服 oa4rust 对应位置"时，`/oa4rust/` 前端静态目录、`/oa4rust-api/` 后端反代、`/oa4rust-ws/` WebSocket 的实际 nginx 口径只在部署机/口述里，仓库不可复核、不可版本化、新人无法照做。这是 laiyipao 有而 oa4rust 缺的那块。
- 本轮 t15 是**只读审计角色**，不补写这份权威定义（补写属实现变更，需 captain 单独派单并走 RED→GREEN / 精确 add / 终审流程）。

### 2.3 oa4rust 结论

**阻塞（文档缺口级，不是部署通道本身坏）**。通道客观存在（SSH 别名 + scp + systemd 3010 + `/usr/local/oa4rust/web/` 原子替换，见 t9 `:119-123`），但"部署到哪个对外前缀、反代口径为何"在仓库内无权威来源。放行前置：由 captain 决定补一份 oa4rust 对外前缀权威定义（对齐 laiyipao `deploy/README.md` 形态），否则每轮部署口径不可复核。**注意区分**：端口 `3000/8080` 是灰度 conf 内部 upstream 端口，`3010` 是后端实际监听端口（t9 记录，3000 为 grafana），均非 SSH 端口；此处仅作配置约定引用，不含任何真实主机地址。

---

## 3. augmentor —— 阻塞（本地交付完备，远程 CD 默认关闭且卡 GitHub Secrets）

### 3.1 证据（仓库内只读）

- 部署手册：`augmentor/deploy/README.md`（52 行）完整定义子路径规范（前端 `/augmentor/`、健康 `/augmentor-api/api/health`、API `/augmentor-api/api`，`:6-12`）、真值来源表（`:14-24`，明写不入库）、三步构建部署（`:26-52`）。
- nginx 片段：`augmentor/deploy/nginx/augmentor-test.conf`（36 行）——`/augmentor-api/` → `proxy_pass http://127.0.0.1:8000/`（`:9-19`）、`/augmentor` 301（`:22`）、`/augmentor/assets/` 与 `/augmentor/` alias 静态目录（`:24-36`，远端路径用 `<远端前端目录>` 占位）。注释 `:2-6` 同 laiyipao 的 home.conf include 模式。
- 容器：`augmentor/docker/docker-compose.yml`——服务 `api`，`${API_PORT:-8000}:8000`（`:24-25`），模型密钥与 `AUGMENTOR_API_KEY` 全部 `${VAR:-}` 从环境注入（`:27-36`），healthcheck `curl .../api/health`（`:45-50`），单副本（`:52-54`）。
- CD workflow：`.github/workflows/ai-platform-cd.yml`（250 行）——tag `ai-platform-v*` 或手动触发（`:8-17`）；`publish-image` job 构建并推 GHCR（`:52-105`）；`deploy` job **默认跳过**，`if: vars.AI_PLATFORM_DEPLOY_ENABLED == 'true'`（`:115-118`），且 `:125-140` 显式校验必需 Secrets：`DEPLOY_HOST` / `DEPLOY_USER` / `DEPLOY_SSH_KEY` / `DEPLOY_PATH`，缺一即 `exit 1`。

### 3.2 阻塞分析

- 本地链路（构建 + 容器 + nginx 片段 + 手册）完备，`curl http://127.0.0.1:8000/api/health` 可自测。
- 远程上线受两道闸：①仓库变量 `AI_PLATFORM_DEPLOY_ENABLED` 须为 `true`（当前仓库内无法确认其 GitHub 变量实际值）；②四个 `DEPLOY_*` Secrets 须在 GitHub 仓库设置就位。二者均在**仓库内容之外**（GitHub Settings / Secrets），本只读核查既不能确认也不能解锁。
- t9 侦察 `...002-...:126,131,194` 记录的历史状态一致："本地交付完备、远程卡 GitHub Secrets（gh CLI 不可用）超会话边界"，并明确"本轮未连服务器复核；是否真正可部署需 captain 核实当前凭证状态"。本次**独立只读确认仓库侧证据一致**（CD workflow 的 Secrets 校验 + 默认跳过开关），但不越界断言当前 Secrets 是否已解锁。

### 3.3 augmentor 结论

**阻塞（凭证超会话边界）**。可立即做本地交付与自测；要纳入"每轮部署测试服"必须由 captain 确认两件事：`AI_PLATFORM_DEPLOY_ENABLED=true` 是否已设、四个 `DEPLOY_*` Secrets 是否已就位。在确认前，按"仅本地交付、不远程上线"处理。**本核查未读任何 Secrets 真值，也未尝试 gh/SSH 连接。**

---

## 4. "可部署 / 阻塞"结论表（给 captain）

| 线 | 判定 | 放行前置 / 阻塞根因 | 本核查动作 |
|---|---|---|---|
| laiyipao | ✅ 可部署 | 产物构建 + 真值环境就位；执行者用 `home.conf` 挂 include（消歧 README §1 的 `ccy.conf` 旧表述） | 只读确认手册/unit/conf/healthz/门禁/脱敏齐备 |
| oa4rust | ⛔ 阻塞（文档缺口） | 补"仓库内权威 nginx 对外前缀定义"（台账 13.1）；否则部署口径口述不可复核 | 只读确认仓库内仅内部 `/api/{module}` 灰度 conf，无对外前缀定义 |
| augmentor | ⛔ 阻塞（凭证） | captain 确认 `AI_PLATFORM_DEPLOY_ENABLED=true` + 四个 `DEPLOY_*` Secrets 到位；否则仅本地交付 | 只读确认 CD workflow 默认跳过 + Secrets 校验，未读真值未连服务器 |

**共性放行清单（每轮大验证后，脱敏）**：①目标端产物构建成功；②测试服通道可用（SSH 别名、nginx include 锚点、备份可回滚）；③域名/口令只从部署机读取、不入库；④冒烟 `laiyipao /healthz`、`augmentor /api/health`、oa4rust 前端首页 + API 域。

---

## 5. 诚实边界

- 所有结论来自**仓库内只读文件与 git 只读命令**，附文件路径与行号；**未运行任何测试/构建/部署**、**未连任何服务器**，故不宣称当前测试服真实状态与本轮 HEAD 一致。
- 真值脱敏：未读 `.local.keys` / `config.env` / `remote-config.env` / `.env`；文中域名均为 `<YOUR_TEST_DOMAIN>`，远端前端目录为 `<远端前端目录>` 占位；出现的 `127.0.0.1` / `0.0.0.0` 为回环/通配（部署模板原文），`9020/3010/8000/8081/3000/8080` 为应用监听与内部反代端口约定，均非真实主机地址或 SSH 端口。
- laiyipao `README.md:21` 的 `ccy.conf` 与当前 conf 注释的 `home.conf` 矛盾已据实标注为文档陈旧、非阻塞；未改任何文件。
- oa4rust / augmentor 两处"阻塞"分别是**文档缺口**与**凭证边界**，不是部署通道技术故障；是否解除需 captain 拍板/核实，超出本只读审计范围。
- 本核查不改任何业务文件、不连服务器、不执行部署、不提交 git；唯一写入为本文（域 A：`docs/work/cross/ops/2026-12-15-003-deploy-channel-recon.md`）。编排权在 captain。
