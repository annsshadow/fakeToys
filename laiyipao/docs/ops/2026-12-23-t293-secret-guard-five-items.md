# t293 laiyipao 秘密守卫五项收口（差异复核）

## 目标

按 t290 收口卡把 `laiyipao/server/internal/domain/secrets_leak_test.go` 的五项缺口收口，
并保证命中时**不打印匹配片段**（只给 文件:行 + 规则名）。只改 `laiyipao/`。

## 依据

- t290 收口卡（t293 任务描述）：①CI 真值检查显式 Skip；②`.ssh/*.pem` 放宽；
  ③JWT 整文件白名单收窄；④`skipDirs` 死配置；⑤`deploy/.gitignore` 注释；
  以及「:233/:236 命中时不得打印匹配片段」。
- t280（提交 `c8f4ae4ec`）已完成其中大部分；captain 明确本轮只做**差异复核**，
  不重复改、不回退 t280。
- 行号已漂移：卡片里的 :142/:171/:214/:285-287/:84-88/:233/:236 是 t280 之前的版本。

## 改动

逐项对照（已覆盖 / 缺口）：

1. **①Skip 计数 + 结构性规则**：已覆盖。`localSecrets`（:143）返回 `(map, executed)`，
   `TestNoRealSecretsInRepo`（:201-209）在未执行时 `t.Skipf`「0/1 条规则未执行（Skip ≠ 通过）」；
   结构规则见 :239/:244/:246，不依赖 `.local.keys`。
   **缺口**：CI 里把 SKIP 汇总进 job summary —— `.github/workflows/laiyipao-ci.yml`
   在仓库根、不在本任务范围（`laiyipao/`）内，且该 job 目前是 `go test ./...`（无 `-v`）。
   本地用 `go test -json` 解析的证据见「验证」。
2. **②私钥文件名**：已覆盖。`privateKeyPathRe`（:239）不再要求 `.pem`：
   `id_rsa`/`id_ed25519`（无后缀）、`*.p12`、`*.ppk` 均命中。
3. **③JWT 行级**：已覆盖。`lineAt`/`jwtAllowed`（:403/:418）只在
   `const VALID_TOKEN` / `const EXPIRED_TOKEN` 所在行放行，同文件其它行仍红。
4. **④skipDirs**：已覆盖。已删除（只剩 :96 一句解释为什么不再需要它）。
5. **⑤deploy/.gitignore**：无需改。captain 判定它已逐条注释；本文件未动。
6. **不打印匹配片段**：**本次修复的真实缺口**。`infraHits`（:322）原来把
   `content[loc[0]:loc[1]]` 拼进失败信息；现在只输出 `文件:行 ← 规则名`
   （行号 = 命中前的换行数 + 1）。`jwtHits`（:434）同样只报 `文件:行 ← JWT 字面量`，
   从不回传 token 原文。
7. 补 `TestLocalSecretsCountsExecution`：临时目录里无 `.local.keys` → `executed=false`
   （没执行 ≠ 通过）；写入假 `.local.keys` → `executed=true` 且解析出键值与 DSN 内嵌口令。

## 验证

- `gofmt -l internal/domain/secrets_leak_test.go` → 无输出。
- 定向（8 个守卫/反证测试）：
  `go test ./internal/domain/ -run 'TestNoRealSecretsInRepo|TestNoInfraIdentifiersInRepo|TestNoJWTLiteralInRepo|TestSecretHitsCatchesInjectedValue|TestInfraRulesCatchCounterExamples|TestPEMFixtureAllowanceOnlyCoversTestRegion|TestJWTFixtureAllowanceOnlyCoversNamedConsts|TestLocalSecretsCountsExecution' -count=1 -v`
  → 8 PASS、0 SKIP（本机有 `.local.keys`，5 个真值参与比对；无该文件时应 1 SKIP，见 `TestLocalSecretsCountsExecution`）。
- 整包：`go test ./internal/domain/ -count=1` → ok（22.9s）。
- `go vet ./...` → 无输出。
- 端到端 RED/GREEN：临时未跟踪探针 `laiyipao/server/tmp_t293_probe.md`（假 PEM 头+正文、假 JWT）
  → `TestNoInfraIdentifiersInRepo` 报 `tmp_t293_probe.md:1 ← PEM 私钥头`、
  `TestNoJWTLiteralInRepo` 报 `tmp_t293_probe.md:3 ← JWT 字面量`（均无匹配片段），
  删除探针后双双 PASS。探针未提交。
- 注意：`.gitignore` 有 `*.txt`，探针必须用未被忽略的扩展名（如 `.md`），否则
  `git ls-files --others --exclude-standard` 看不到它。

## 遗留风险

- **CI 汇总未落地**：`.github/workflows/laiyipao-ci.yml` 的 server job 仍是
  `go test ./...`（无 `-v`、无 job summary 步骤）。需要单独任务授权改工作流。
  建议：在该 job 里加 `go test -json … | tee` 与 summary 步骤，或在 laiyipao 内提供
  一个解析脚本供工作流调用（脚本可在 `laiyipao/` 内）。
- `#[cfg(test)]` 区段判定是启发式（以顶格 `}` 结束模块），误判方向是「不放行」（fail-closed）。
- 高熵 token 规则只认已知服务前缀，未知服务的随机串不覆盖（噪声与覆盖面的取舍）。
- `infraHits` 只报每个规则在每个文件里的第一处：修完一处后需要重新跑才会看到下一处。
