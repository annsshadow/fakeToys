# t280 secrets 守卫收口：PEM/高熵规则、JWT 行级白名单、跳过计数

- 日期：2026-12-23
- 任务：t280（父：t271 审计 M3「测试尾豁免」与 t293 补充口径）
- 范围：`laiyipao/server/internal/domain/secrets_leak_test.go`（仅此一个文件）

## 目标

1. 真值子串比对在没有 `.local.keys` 时不能静默通过：显式 `t.Skip` 并说明跳过了几条规则。
2. 私钥路径之外补齐两类「凭据形状」规则：PEM 私钥、高熵 token。
3. JWT 白名单从整文件收窄到具体行（`VALID_TOKEN` / `EXPIRED_TOKEN` 常量）。
4. 删除已无引用的 `skipDirs` 死配置。
5. 每条规则一个反证用例（临时假值 → RED，删掉 → GREEN），不提交任何真实值。

## 改动

- `privateKeyPathRe`：`\.ssh/(?:id_[A-Za-z0-9]+|[A-Za-z0-9_.-]+\.(?:pem|p12|ppk))`。不再要求 `.pem` 后缀：`id_rsa`/`id_ed25519` 没有后缀，`*.p12`/`*.ppk` 也是私钥容器。
- 新增 `pemPrivateKeyRe`：`-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\r\n]+[A-Za-z0-9+/=]{16,}`。必须带 base64 正文：解析 PEM 的生产代码本来就持有头部/尾部分隔符（`oa4rust/.../signature/src/lib.rs` 就是），只认「头 + 正文」才不误伤。
- 新增 `highEntropyTokenRe`：已知服务前缀 + 足够长的随机串（`gh[pousr]_`、`github_pat_`、`xox[baprs]-`、`AKIA`、`sk-`、`AIza`、`glpat-`、`npm_`），避免把普通长串算进来。
- `infraHooks` 重构为表驱动 `infraRules`（name / re / example / testTailAllow）+ `infraHits`，每条规则带示例与说明。
- 测试夹具豁免改为「区段」而不是「整文件」或「最后一个 `#[cfg(test)]` 之后」：`testRegions` 从每个 `#[cfg(test)]` 标记扫到其后第一个顶格 `}`；`allowedInTestRegion` 只放行落在区段内的命中。`signature/src/lib.rs` 有两个测试模块，只看最后一个标记会误伤两个模块之间的夹具。
- JWT：`jwtFixtureFiles` 登记文件后，`jwtAllowed`（HEAD :418）按行判断——只有 `const VALID_TOKEN` / `const EXPIRED_TOKEN` 所在行放行（行内容由 `lineAt`，HEAD :403），同文件其它行仍红；`jwtHits`（HEAD :434）只报 `文件:行 ← JWT 字面量`，从不回传 token 原文。
- `localSecrets` 返回 `(真值 map, 执行的规则数)`；`TestNoRealSecretsInRepo` 在 0 条规则执行时 `t.Skipf` 打印「0/1 条规则未执行」，执行时 `t.Logf`「1/1 … N 个真值参与比对」。`go test -json | tee` 后可从 `Action=skip` 与 output 里汇总到 job summary。
- `secretHits` 从测试体里抽成函数并排序输出，便于反证与真实扫描共用。
- 删除 `skipDirs`（已无引用）。
- 反证用例：`TestSecretHitsCatchesInjectedValue`（①）、`TestInfraRulesCatchCounterExamples`（②，含「只有 PEM 头不命中」）、`TestPEMFixtureAllowanceOnlyCoversTestRegion`（②放行边界）、`TestJWTFixtureAllowanceOnlyCoversNamedConsts`（③放行边界）。所有假值运行时拼接，源码里不出现完整形状。

## 验证

- 端到端 RED/GREEN：在仓库里临时放一个未跟踪的 `.md` 探针文件（假 PEM 头+正文、假 JWT），`TestNoInfraIdentifiersInRepo` 与 `TestNoJWTLiteralInRepo` 双双 FAIL（分别报 `PEM 私钥头` 与 JWT 行号）；删除探针后两者 PASS。探针文件已删除，未提交。
- 注意：`.gitignore` 有 `*.txt`，用 `.txt` 探针会被 `git ls-files --others --exclude-standard` 忽略、守卫看不到，必须用未被忽略的扩展名。
- 定向：HEAD 上 8 个守卫/反证测试全 PASS（t280 当时是 7 个；t293 增加了 `TestLocalSecretsCountsExecution`）；`go test ./internal/domain/ -count=1` 整包 ok（23.3s）；`go vet ./...` 无输出。
- skip 汇总证据：本机有 `.local.keys`，`Action=skip` 为空；日志为「[secrets-guard] 真值子串扫描 1/1 条规则执行：5 个真值参与比对」。CI 无该文件时应出现一条 skip 且消息写明「0/1 条规则未执行」。

## 遗留与风险

- 区段启发式以「顶格 `}`」判定模块结束：rustfmt 风格的文件成立，非规范缩进的 Rust 文件可能误判（误判方向是「不放行」，即 fail-closed）。
- 高熵规则只认已知前缀，未知服务的随机 token 不覆盖（噪声与覆盖面的取舍）。
- `deploy/.gitignore` 已逐条注释说明为什么忽略（本轮核对，无需改动）。
- 与 `internal/service` 在途改动（t269）无关，未触碰。
