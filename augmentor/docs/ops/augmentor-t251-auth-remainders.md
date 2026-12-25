# t251 augmentor 鉴权剩余项（Origin 端口/协议、None 对端 fail-closed、容器绑定要求、反代残余风险）

> 五段式台账：改动 / 依据 / 验证 / 结果 / 遗留风险。

## §1 元数据

| 字段 | 值 |
|---|---|
| 任务 | t251（timeline tree-3cdad65818f4113b） |
| attempt | f6d68cef-0858-4bc0-8d77-2291816339dd |
| 执行主体 | aug-owner（DeepSeek Harness AgentTeams 成员） |
| 日期 | 2026-12-23（Asia/Shanghai） |
| 父提交 | `102ea0da2572ec48c1128a8572304a60ab5d9ac4`（提交时 `git rev-parse HEAD`） |
| 判定 | t248 遗留四项全部落地并有守卫；定向子集 232 passed；守卫族 88 passed；全量 11119 passed / 2 skipped / EXIT 0 |

## §2 依据与范围

t248 对 t164 的独立复核（PASS，带遗留项，见其任务 output）：

1. **Origin 同源判定只比主机名**：`Origin: http://127.0.0.1:9999` 配 `Host: 127.0.0.1:8000` 被放行（错端口）；协议也不比（`https` 源配 `http` 请求同样放行）。
2. `is_trusted_client(None)` 返回 True：ASGI 服务器没给对端地址（Unix 套接字、手工 scope）时按本机放行，属放行式默认值。
3. `docker/Dockerfile` 的 CMD 仍绑 `0.0.0.0`，与出厂回环默认不一致；容器里只能靠启动告警提醒密钥。
4. 同机反代但服务端未处理 proxy headers 时，`scope["client"]` 是反代的回环地址，闸把连接当本机；台账 §5 没写这一组合。

写域：`augmentor/**`。未触碰 `oa4rust/`、`laiyipao/`。

## §3 改动

- `api/middleware/write_auth_gate.py`：
  - 新增 `split_host_port()`（Host 拆主机名+端口）与 `origin_parts()`（Origin 拆 scheme+host+port，省略端口按 http 80 / https 443 补全）；`host_name()` / `origin_host()` 改为在它们之上取值，行为不变。
  - `is_allowed_origin(origin, host, extra_origins, scheme=None)`：同主机时必须 **scheme+host+port 三项全等**（端口缺省按请求 scheme 补）；`scheme` 由闸从 `scope["scheme"]` 传入。主机不同时只保留「两边都是回环/本机名」的开发组合（vite :5173 反代改 Host 到 :8000），私网/链路本地 IP 不得走此跨主机例外，该便利的残余风险记入 §5。
  - `is_trusted_client(None)` 改为 **False**（fail-closed）：不可判定即不信任。调用方只有闸本身（全仓 grep 确认）。
  - 模块 docstring 同步（同源三要素、TLS 终止处需开 proxy headers）。
- `docker/Dockerfile`：CMD 保持 `--host 0.0.0.0`（容器端口映射所必需，改回环会让发布端口变死端口），但在 CMD 上方 **显式写明容器部署必须注入 `AUGMENTOR_API_KEY`**，并说明 uvicorn 直启路径不会替你拒启。
- `deploy/README.md`：步骤 B 补同一说明（容器必须填密钥）。
- `docs/ops/augmentor-t164-auth-hardening.md` §5：更新 `None` 与 Dockerfile 两条旧结论，补记「同机反代未处理 proxy headers」残余风险、防护建议与跨主机本机开发源的端口盲区。
- 测试：
  - `tests/unit/test_vuln_audit_l277.py`：`_drive` 的 scope 补 `"scheme": "http"`；信任表 `None` 断言改 False；零配置本机列表去掉 `None`；新增 `TestT251RemainingAuthItems`（6 支）：None 对端无密钥 403、有密钥 401/带对密钥 200、错端口 Origin 403、端口匹配 200、省略端口不配显式端口 403、https 源配 http 请求 403。
  - `tests/integration/test_security_config.py`：新增 `TestContainerBinding`（2 支）：Dockerfile CMD 必须绑 0.0.0.0 且全文出现 `AUGMENTOR_API_KEY` 要求；compose 不得默认注入空密钥。
- **附带修复（全量门禁逼出来的 t241 遗留）**：
  - `tests/unit/test_api_endpoint_consumption_l224.py`：前端产品语料 34→36（t241 新增 `hooks/useAsyncResource.ts`、`components/ResultError.tsx` 两只产品文件），按 ratchet 规矩人工确认后续钉。
  - `web/src/pages/{Dashboard,Analysis,Multimodal,System}.tsx`：清掉 9 处裸 `message.error(detail)`（detail 本已是 `apiErrorDetail` 的产物，但机械守卫 `test_upload_declared_format_l92.py::test_no_error_toast_anywhere_swallows_the_server_detail` 只认字面包装形状）。这几处页面内本来就有 Alert/ResultError 错误面，删掉重复 toast 后反馈面唯一且仍带服务端 detail；Dashboard 与 Multimodal 的 `message` 导入随之清理。

## §4 验证

- **反证（RED）**：先写用例后实现，实测 **6 failed / 2 passed**（`test_trusted_client_table`、None 两项、错端口、缺省端口不匹配、协议不匹配）+ **1 failed**（`TestContainerBinding::test_dockerfile_cmd_binds_all_interfaces_but_demands_the_key`，Dockerfile 里没有 `AUGMENTOR_API_KEY`）；端口匹配用例改前已绿（本来就放行，作为对照）。
- **定向（GREEN）**：`python -m pytest -q --no-cov -rs tests/unit/test_vuln_audit_l277.py tests/integration/test_security_config.py tests/integration/test_api_security.py tests/unit/test_serve_config_wiring_l97.py tests/unit/test_config.py tests/integration/test_api_config_consumption_l214.py tests/integration/test_api_config_extended.py` ⇒ **232 passed**（t164 的 224 支 + 本轮 8 支）。
- **守卫族**：`test_api_key_charset_l269.py`、`test_comment_refs_a184.py`、`test_doc_line_refs_l79.py`、`test_line_ref_content_audit_l342.py`、`test_dot_claim_l342.py` ⇒ **88 passed**。
  - **a184 ambiguous 的环境性**：该守卫的普查读的是整个工作树里的材料，且文件自己写明（:896 附近）读数依赖作者的工作树。本队友共享同一棵树，别组任务未入账的文档/代码会让 ambiguous 桶在 463~466 之间浮动（t248 复核时是 466 vs 常数 465，本次复跑时通过）。它不是提交缺陷，也不是本任务的判据；要稳定它只能等别组材料入账或整树冻结。
- **全量**：`python -m pytest -q` ⇒ **11119 passed, 2 skipped, EXIT 0**（850.52s，6 warnings）。两条 skip 均为环境性既有跳过（export 节无开关；工作目录根无真实数据集）。第一次全量跑出 2 只红：`test_corpus_excludes_test_files`（前端产品语料 34→36）与 `test_no_error_toast_anywhere_swallows_the_server_detail`（t241 的 9 处裸 toast）——都是 t241 的 web 改动留下的守卫欠账，本轮一并修掉（见 §3 附带修复），修后全量转绿。
- **web 定向**：`npx vitest run src/pages/{Dashboard,Analysis,Analysis.actionError,Multimodal,System,System.backup}.test.tsx` ⇒ 6 files / 117 passed；`npx tsc --noEmit` 与 `npx eslint`（改动文件）均 EXIT 0。

## §5 结果与遗留风险

**结果**：①同主机 Origin 必须 scheme+host+port 全等，错端口/错协议被 403；②`is_trusted_client(None)` fail-closed，套接字部署需密钥；③容器 CMD 保留 0.0.0.0 但显式要求密钥并有守卫；④反代残余风险入账。

**遗留风险**

- 跨主机的回环开发源（如 `Origin: http://127.0.0.1:9999` 配 `Host: localhost:8000`）仍按「两边都是回环/本机名」放行、不比端口：这是保留 vite 开发便利的代价。攻击者要利用它，得先让用户浏览器打开一个本机端口上的页面；同机进程本来就有更高权限。要去掉这条便利，需要把开发源显式加进 `web.cors_origins`。
- **设计保留（t316③；跨主机源范围已收紧到回环）**：跨主机的回环开发源不比端口/协议是**有意的**。理由：两端主机名都是回环/本机名下时，写请求同样来自用户自己的机器，攻击者最多多利用「用户已打开的本机端口页面」这一层，而同机进程权限本就更高；若把端口/协议也锁死，vite 每次换端口都得改配置或加白名单，开发代价大于收益。私网/链路本地 IP 不再复用这条例外：局域网页面可用无需预检的 `multipart/form-data` 表单 POST 打 `Host: 127.0.0.1`，绕过匿名写门（需改由 Host 白名单或 `web.cors_origins` 显式放行）。残余风险：本机任意端口的页面可对本 API 发起跨源写；要收紧就把开发源显式加进 `web.cors_origins`，白名单分支按 scheme+host+port 全等比对。
- TLS 在反代处终止而 uvicorn 未开 `--proxy-headers` 时，https 页面的同源写会因 scheme 不一致被拒（fail-closed 方向，配置问题，docstring 与 §5 已写明）。
- 容器内保持 `0.0.0.0`：密钥要求靠守卫与文档，运行期由闸对非回环对端回 403 兜底，但 `uvicorn api.main:app` 直启路径仍不经过 `validate_bind_security`（t164 §5 已记）。
- 本轮无浏览器面改动，未做浏览器验收；全部判据都是 ASGI 层矩阵与真实应用对照用例。
