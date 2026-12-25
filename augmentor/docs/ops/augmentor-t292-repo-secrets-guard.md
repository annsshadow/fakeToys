# t292 台账：仓库级秘密守卫（依据 t290 落地卡）

## 1. 改动

- 新增 `tests/unit/test_repo_secrets_guard.py`：用 `git ls-files` 枚举受跟踪文件
  （本次实测 8028 个），仓库根由 `Path(__file__).resolve().parents[3]` 推出
  （CI 的 cwd 是 augmentor，不能依赖当前目录）。四项规则：
  ① 真值子串（从不入库的密钥文件读取；文件缺失时显式 skip 并写明「0/1 条规则未执行」，
  **Skip ≠ 通过**）② PEM 私钥（头 + base64 正文）③ root@IP 登录 ④ JWT 字面量。
  命中只打印「文件:行 ← 规则名」，**绝不打印值或片段**。
- 白名单是文件级的、逐条注明理由：`oa4rust/backend/crates/auth/src/oidc.rs`
  （OIDC 测试夹具，VALID_TOKEN / EXPIRED_TOKEN，第 291-292 行）与
  `oa4rust/backend/crates/signature/src/lib.rs`（签名测试夹具，TEST_PRIVATE_KEY，
  第 823 行起，自签测试自证是夹具）。另有 `test_file_allow_entries_are_live` 防白名单过期。
- CI 工作流（AI 平台的 CI 定义）：在 Byte-compile 步骤之后、覆盖率门禁之前插入独立步骤
  `python -m pytest tests/unit/test_repo_secrets_guard.py -q -s`（任务②明确要求，
  是本任务唯一在 augmentor/ 之外的改动）。
- `tests/unit/test_comment_refs_a184.py`：SCRATCH_PAIR 1462 → 1463。

## 2. 依据

- 仓库 AGENTS 约定的「Secrets & Environment Data」：仓库是公开的，真值 / 定位信息不得入库。
- laiyipao 既有秘密守卫的做法：真值与定位信息分级、Skip 不等于通过、失败信息不回传片段。
- t290 落地卡（任务描述）。

## 3. 验证

- 守卫定向：3 passed。本机真值规则**实际执行**（laiyipao 的密钥文件存在）；
  CI 上没有该文件时会显式 skip。
- RED→GREEN：写一个临时探针文件（假 PEM + root@ 加文档段 IP），
  用 `git add -N` 让它进入 `git ls-files` ⇒ 1 failed / 2 passed
  （PEM 私钥、root@IP 两条规则命中，信息只含文件:行与规则名）；
  删除探针（并 `git reset` 掉暂存意图）后 3 passed。探针**从未提交**。
- 回归（t292 提交时的 69 passed，命令与集合）：在 `augmentor/` 下执行
  `python -m pytest -q --no-cov tests/unit/test_repo_secrets_guard.py tests/unit/test_comment_refs_a184.py tests/unit/test_doc_line_refs_l79.py tests/unit/test_line_ref_content_audit_l342.py`
  = 本守卫 3 + a184 27 + l79 36 + l342 的 `test_line_ref_content_audit_l342.py` 3
  ⇒ 69 项，t292 提交时 69 passed（见 t292 acceptanceResults / commandsRun）。
- 相邻回归（a184 + 本守卫 + t279 守卫）：命令
  `python -m pytest -q --no-cov tests/unit/test_comment_refs_a184.py tests/unit/test_repo_secrets_guard.py tests/test_secrets_leak.py`
  = 27 + 3 + 2 ⇒ 31 passed / 1 skipped（1 skipped 为 t279 守卫真值规则，因本机无
  `.local.keys`）。与上一条 69 的差额来自**集合不同**：69 集合不含 t279 守卫、
  但含 l79(36) 与 l342(3)；31+1 集合含 t279 守卫(2)，不含 l79/l342。
- 现量提示：本轮（t334）在最新主树复跑上述 69 项命令得 68 passed / 1 failed，
  唯一失败为 `test_comment_refs_a184.py` 的 `scratch + scratch_missing` 现量
  1476（2 + 1474）与常数 1474 不符，系 t396 之后语料继续增长导致的已知棘轮漂移
  （非本守卫回归）；三文件相邻回归同因得 30 passed / 1 skipped / 1 failed。
- 棘轮重钉的逐格归因：临时移走 t279 台账后两档之和回 1462，放回即 1463
  ⇒ 本守卫与 t279 守卫本身都不是来源，产品面零改动。

## 4. 结果

- 提交 A：本守卫 + 棘轮重钉；提交 B：CI 步骤 + 本台账。

## 5. 遗留风险

- 真值规则在 CI 上跳过（无密钥文件），CI 只靠凭据形状规则兜底。
- 白名单是文件级：登记文件里同一规则的其它位置也会被放行（任务要求文件级；
  过期条目由 liveness 用例兜住）。
- CI 步骤改动在 augmentor/ 之外（任务②明确要求），仅限该 workflow 的一步。
