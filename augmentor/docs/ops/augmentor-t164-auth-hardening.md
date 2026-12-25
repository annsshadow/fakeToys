# t164 augmentor 鉴权加固（连接对端判据 / Host+Origin 防重绑定与 CSRF / 空白密钥启动即拒 / 出厂只绑回环 / CORS 白名单收紧）

> 五段式台账：改动 / 依据 / 验证 / 结果 / 遗留风险。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t164（timeline tree-3cdad65818f4113b） |
| attempt | a7a60a6a-b8a0-40b5-8103-bdf7d932d127 |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | `d15fb66d37372121f62cfe4391a2a0c1d9e4fbbb`（提交时 `git rev-parse HEAD`） |
| 判定 | ①–⑤ 全部落地并有守卫；全量 pytest **11111 passed / 2 skipped / EXIT 0**（覆盖率 99.51%，747.28s）；定向子集 224 passed |

## §2 依据与范围

问题依据（t102 审计 + t163 架构设计，captain 转派）：

1. `WriteTransportGate` 改前判的是 `scope["server"]`（连接**本地侧**地址）而不是 `scope["client"]`（对端）⇒ 同机 nginx 反代时本地侧恒为回环，公网客户端被当作本机放行；手工构造的 `X-Forwarded-For` 从未被读，但判据本身看错了地址。
2. 出厂 `web.host` 默认 `0.0.0.0`（augmentor/config.py 的 `WebConfig`，config.yaml 同值），docker CMD 也显式 `--host 0.0.0.0` ⇒ 写操作（改配置 / 删数据 / 清备份 / 回滚版本 / 发起增强）在没有 `AUGMENTOR_API_KEY` 时全网卡匿名可达，只有一条启动告警守着。
3. 本 API 不用 cookie，但浏览器写请求仍可被跨站发起（简单请求 / 表单 / `<img>` 之外的 fetch 靠 CORS 预检保护，非浏览器客户端与 DNS rebinding 页不受 CORS 约束）⇒ 需要 Host（防重绑定）与 Origin/Referer（防 CSRF）判据。
4. `AUGMENTOR_API_KEY=`（空串）经 `.strip()` 折成「未设置」，鉴权静默关闭。
5. `web.cors_origins: ["*"]` 与 `credentials` 组合时 starlette 原样回显任意 Origin；非 http(s) 源静默不匹配。

写域：`augmentor/**`。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动

**后端（核心）**

- `api/middleware/write_auth_gate.py`（重写）：`is_trusted_client(client)` 改判 `scope["client"]`（对端地址）而不是 `scope["server"]`；回环 / ASGI 测试夹具主机名 / None 视为本机，其余一律远端。新增 Host 白名单（本机名 / 回环 / 私有 / 链路本地 IP 字面量 / `web.host` / `web.cors_origins` 的主机名）、Origin/Referer 判据（同源、本机源、CORS 白名单；字面量 `null` 拒绝）、`Sec-Fetch-Site: cross-site` 且双头皆无时拒绝、可选 `AUGMENTOR_REQUIRE_CUSTOM_HEADER=1` 强制 `X-Requested-With: XMLHttpRequest`。密钥模式下，非本机对端即使某条写路由漏挂 `verify_api_key`，本层也自己验 `X-API-Key`（401）。
- `api/deps.py`：文件末尾追加（不动上方在册行号）`SecurityConfigError`、`api_key_value()`（区分「没设」与「设了但空白」，后者抛错）、`api_key_matches()`（全仓唯一 `compare_digest` 点，`verify_api_key` 与本闸共用）。
- `api/main.py`：`WriteTransportGate` 挂载时注入 `_config.web`；导入期 `api_key_value()` 对空白密钥抛错；新增 `validate_bind_security(web)`（非回环 + 无密钥 + 未设 `AUGMENTOR_ALLOW_INSECURE=1` ⇒ 拒绝启动，`python -m api.main` 路径上执行）；模块 docstring 鉴权一节同步（行数不变，保持文档行引用不漂移）。

**配置与部署**

- `augmentor/config.py`：`WebConfig.host` 默认 `"127.0.0.1"`；`__post_init__` 拒绝 `cors_origins` 里的 `"*"` 与非 http(s) 源。
- `config.yaml`：`web.host: 127.0.0.1` 并注释远程/容器用法；cors_origins 注释补充精确源与反代白名单说明。
- `docker/docker-compose.yml`：不再默认注入空 `AUGMENTOR_API_KEY`（空串现在是启动错误），需要时由 `.env` 提供。
- `README.md`：绑定示例 `--host 0.0.0.0` → `--host 127.0.0.1`。

**守卫与测试**

- 新增 `tests/integration/test_security_config.py`：绑定默认值与出厂 config.yaml、CORS 源校验（`"*"` / file:// / 显式 / 空）、空白密钥启动拒收、非回环无密钥拒启 / 显式放宽 / 有密钥放行。
- `tests/unit/test_vuln_audit_l277.py`：闸用例改为真正区分对端（回环 vs 远端）；新增「同机反代后公网客户端被拒」「X-Forwarded-For 不被信任」「密钥模式下闸级 401/200」「Origin/Referer/Host/Sec-Fetch-Site/自定义头」矩阵与真实应用 `POST /api/cache/response/clear` 的 403/200 对照。
- `tests/integration/test_api_security.py`：新增元测试 `test_app_routes_tree_is_classified_with_full_dependency_walk`（遍历 `_IncludedRouter.original_router` 与路由依赖树，要求每条路由都在受授权/公开清单里，公开只许 `GET /api/health`）。
- 随判据落地的既有用例更新：`test_rmw_serialization_l273.py` / `test_read_replace_collision_l298.py`（ASGI 夹具 `base_url` 改闸认可的 `testserver` 并带密钥）、`test_api_event_loop_blocking.py`、`test_config.py`（`cors_origins: ["zz"]` 改为合法源；通配符改为「加载即拒」）、`test_serve_config_wiring_l97.py`（出厂默认断言 `127.0.0.1`）、`test_section_registry_l77.py`、`test_export_census_sentinel_l177.py`（518→519，计名册新增本文件）、`test_validation_finite_echo_l284.py`、`test_line_ref_content_audit_l342.py` 与 `OPTIMIZATION_LOOP.md`（插行后重钉 `config.py:809→823`、`:985→999`）、`augmentor/config.py` 文档串里的 `test_config.py:504→510`。

## §4 验证

- **反证（RED）**：实现前跑新用例——`test_vuln_audit_l277.py` 因 `is_trusted_client` 尚不存在而收集失败；Host/Origin 矩阵在旧闸上全部放行（旧闸只看 `scope["server"]`）。
- **定向（GREEN）**：`python -m pytest -q --no-cov tests/unit/test_vuln_audit_l277.py tests/integration/test_security_config.py tests/integration/test_api_security.py tests/unit/test_serve_config_wiring_l97.py tests/unit/test_config.py tests/integration/test_api_config_consumption_l214.py tests/integration/test_api_config_extended.py` ⇒ **224 passed**。
- **守卫族**：`test_api_key_charset_l269.py`（仍只量到一处 `compare_digest`）、`test_comment_refs_a184.py`、`test_doc_line_refs_l79.py`、`test_line_ref_content_audit_l342.py`、`test_dot_claim_l342.py` ⇒ **88 passed**。
- **全量**：`python -m pytest -q` ⇒ **11111 passed, 2 skipped, EXIT 0**，覆盖率 **99.51%**（≥99%），耗时 747.28s。两条 skip 均为环境性既有跳过（export 节无开关；工作目录无真实大数据集）。

## §5 结果与遗留风险

**结果**：①对端地址判据（反代不再被当本机）；②Host + Origin/Referer + Sec-Fetch-Site + 可选自定义头；③闸级密钥兜底且全仓仍只有一处 `compare_digest`；④空白密钥启动即拒、非回环无密钥拒启（可显式放宽）、出厂只绑回环；⑤CORS 白名单只收精确 http(s) 源。写操作在零配置下只在本机可达，远程一律要密钥。

**遗留风险**

- 本轮没有真实浏览器验收（本轮浏览器令牌由别的任务持有）：Host/Origin 行为由 ASGI 层矩阵与真实应用对照用例证明，浏览器侧「合法页放行、恶意页 403」尚未在真机点过。
- `uvicorn api.main:app --host 0.0.0.0` 这种启动方式拿不到服务器命令行里的绑定地址，`validate_bind_security` 看不见它（docstring 已写明）；此时只有本闸按对端地址限制匿名写兜底。
- ASGI 测试夹具主机名（`testclient` / `testserver` / `localhost`）在闸里属受信本机，因此测试不能证明真实套接字上的行为；这是夹具豁免，不是生产豁免。
- `is_trusted_client(None)` 改前判本机（Unix 套接字 / 手工构造 scope）；t251 起改为 fail-closed（不可判定即不信任），套接字部署必须设 `AUGMENTOR_API_KEY`。uvicorn 的 TCP 路径总会写 `client`。
- 反代部署需要把前端源写进 `web.cors_origins`，否则跨源写请求会被来源判据拒绝（fail-closed 的方向是对的，但用户要改配置）。
- Dockerfile CMD 仍显式 `--host 0.0.0.0`（容器内必须如此才能被端口映射到；改回环会让发布端口变成死端口），因此容器里远程写操作必须配 `AUGMENTOR_API_KEY`；compose 默认不再给空值。t251 起 CMD 上方写明这条硬要求并有守卫钉住。
- （t251 补记）**同机反代且服务端未处理 proxy headers**：此时 `scope["client"]` 是反代的回环地址，闸把连接当成本机；Origin 同源判定比较的 `Host` 又由反代改写，唯一剩下的防线是 Host/Origin 白名单与密钥。防护建议：反代保持一致的 Host 并处理 `X-Forwarded-*`，uvicorn 开 `--proxy-headers --forwarded-allow-ips=<反代地址>`，反代部署一律设 `AUGMENTOR_API_KEY`（t251 的台账 `augmentor-t251-auth-remainders.md` §5 有完整矩阵）。
- （t251 补记）Origin 同源判定现在比 scheme+host+port；但「主机不同、两边都是回环/本机名」的开发组合（vite :5173 反代改 Host 到 :8000）仍按端口无关放行——本机页面之间的跨端口写入在同机信任模型内；私网/链路本地 IP 不走这条跨主机例外，若要放宽需显式加进 `web.cors_origins`。
