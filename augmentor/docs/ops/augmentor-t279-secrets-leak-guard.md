# t279 台账：augmentor 秘密泄漏守卫（t273 M2）

## 1. 改动

- 新增 `tests/test_secrets_leak.py`：扫描 git 跟踪与待提交的 augmentor/ 文件，五类规则：
  ① 真值子串（从 `.local.keys` 读，缺失时显式 skip 并写明 0/1 条规则未执行）；
  ② 凭据形状（PEM 私钥、root@IP、JWT、私钥路径、高熵 token 前缀）；
  ③ IP 字面量（只允许 loopback / 0.0.0.0 / 私网 / 链路本地 / CGNAT / RFC 5737 文档段）；
  ④ IP:端口映射（主机只允许 loopback 或文档段）；
  ⑤ URL 主机（只允许 loopback、<占位符>、example.*、无点主机名与登记白名单）。
- `api/middleware/write_auth_gate.py`：文档示例地址从私网段改为 RFC 5737 文档段（示例本来就该是占位符）。

## 2. 白名单（逐条理由）

- 整文件豁免 `web/package-lock.json`：npm 生成的锁文件，内容全是公开注册表 / 依赖主页地址。
- 规则白名单 `tests/unit/test_rate_limit.py` ← IP 字面量：限流用例里伪造的客户端地址，不是真实主机。
- URL 主机白名单分三组：模型厂商公开 API 端点（产品代码与出厂配置的默认值）、
  文档 / 用例里被引用作示例的主机、测试夹具的公开学术存档源与 OOXML 标准命名空间。
- `docker/.env.example` 里的 `<YOUR_TEST_DOMAIN>` 是占位符，由规则 ⑤ 直接放行，无需白名单。

## 3. 验证

- 新守卫定向：1 passed / 1 skipped（skip 即真值规则：本机也没有 `.local.keys`，原因里写明 Skip ≠ 通过）。
- RED→GREEN 反证（临时假值，未提交）：临时 `.local.keys` + 探针文件 ⇒ 真值 / IP / IP:端口三条规则全红；
  删除后回绿。探针首版用 `*.txt` 未被扫描（被 .gitignore 忽略），换 `.md` 后生效 —— 这正好说明守卫只扫 git 可见文件。
- 相邻守卫与受影响测试（含本守卫）：命令
  `python -m pytest -q --no-cov tests/test_secrets_leak.py tests/unit/test_rate_limit.py tests/unit/test_retry.py tests/integration/test_api_security.py tests/integration/test_api_passthrough_branches.py`
  （在 `augmentor/` 下执行）⇒ **190 passed / 1 skipped**（合计 191 项；1 skipped
  即本守卫的真值子串规则）。原写「191 passed / 1 skipped」把合计 191 项误记为
  passed 数，已按 t321 复核纠正。CI 全量 pytest 由
  `.github/workflows/ai-platform-ci.yml` 自动纳入新文件。

## 4. 结果

- CI 的 `ai-platform-ci.yml` 在 augmentor/** 变化时执行 augmentor 全量 pytest，新文件自动纳入，无需另接。

## 5. 遗留风险

- 真值扫描只在带 `.local.keys` 的机器上真正执行（CI 上跳过，按设计）。
- URL 主机规则依赖白名单：新增合法的外部端点时要补条目，否则会被判红。
- 根 `.gitignore` 已补 `.venv/`（`htmlcov/` 早已覆盖于 Python coverage artifacts 段），
  防止本地虚拟环境 / 覆盖率产物被 `git ls-files --others --exclude-standard` 扫入守卫。
