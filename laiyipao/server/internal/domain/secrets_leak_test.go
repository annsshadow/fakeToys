// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package domain

// 密钥泄漏守卫：仓库里**不得**出现真值。
//
// # 为什么需要它
//
// 这个仓库是**开源**的（GitHub 上可见），而部署又用��真域名 / 真 IP /
// 真口令。仓库政策写在 `laiyipao/deploy/README.md`：
//
//	「仓库里**不含**任何真实域名 / IP / 口令。」
//
// 现实是这条政策**靠人记着**：2026-10-21 审计时发现，
// 测试服 IP、真实域名、SSH 私钥路径出现在**两份工作日志**和
// `admin/vite.config.ts` 的注释里 —— 而同一份日志还写着
// 「真实域名只在本地 .local.keys（不入库）」，自相矛盾。
//
// 泄露的**后果**分级：
//
//   - 口令 / 密钥 / 令牌 → 必须轮换，属于事故；
//   - 域名 / IP / 私钥路径 → 是**定位信息**，让人知道该往哪打，
//     但单独不足以进门（进门的钥匙是口令）。
//
// 所以这条守卫盯两类东西：真值（从 .local.keys 读）与定位信息（通用规则）。
//
// # 判据
//
//  1. **真值**：从 `laiyipao/deploy/.local.keys`（不入库）读出
//     DOMAIN / ADMIN_PASS / JWT_SECRET / DB_DSN（并从 DSN 里取出库口令），
//     任一出现在已跟踪文件里 → 红。
//  2. **定位信息与凭据形状**（不依赖 .local.keys，任何时候都生效）：
//     - SSH **私钥文件路径**（`.ssh/` 下的私钥文件：`id_*`、`*.pem`、`*.p12`、`*.ppk` 等）；
//     - **PEM 私钥头**（`BEGIN … PRIVATE KEY`）—— 真实私钥的形状；
//     - `root@` + IP 的**按 IP root 登录**；
//     - **高熵 token**（GitHub / Slack / AWS / OpenAI / Google / GitLab / npm
//       等已知前缀 + 足够长的随机串）。
//     这些在本仓没有合法用途；测试夹具只在登记文件的 `#[cfg(test)]`
//     区段内放行（见 jwtFixtureFiles / pemFixtureFiles）。
//
// ⚠️ 这条文件**自己也在这两条规则的射程内**：所以注释里不能写
// 「`.ssh/` 后面跟一个真实的私钥文件名」这样的例子 ——
// 那会让守卫在自己的文件上变红（第一次写这守卫时正是如此，
// 它把本文件里那个举例用的文件名判了出来）。
//
// # 为什么第 2 条不用「禁止一切公网 IP」
//
// 试过：仓库里有大量形如 `1.2.3.4` 的**版本号**与 CGNAT 段
// （`100.64.0.1` 等），一条「禁止公网 IP」的规则会立刻变成噪声，
// 而噪声守卫会被人加白名单绕过 —— 那还不如不做。
//
// # Skip 语义
//
// `.local.keys` 不存在（CI 上就是这样）→ 第 1 条**显式 Skip**，
// 不是「通过」：Skip 原因里写明已执行/未执行的规则数（N/M），
// `go test` 汇总里的 `skipped N` 就是未执行的规则数。第 2 条不受影响，照常执行。

import (
	"bytes"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"
)

// findRepoRoot 从当前目录向上找带 .git 的目录。
func findRepoRoot(t *testing.T) string {
	t.Helper()
	dir, err := os.Getwd()
	if err != nil {
		t.Fatalf("取工作目录失败：%v", err)
	}
	for i := 0; i < 8; i++ {
		if _, err := os.Stat(filepath.Join(dir, ".git")); err == nil {
			return dir
		}
		parent := filepath.Dir(dir)
		if parent == dir {
			break
		}
		dir = parent
	}
	t.Skip("找不到仓库根（含 .git 的目录）—— 这条守卫**没有执行**，不是「通过了」")
	return ""
}

// skipFiles 是不扫描的文件：密钥的**来源**本身（按设计含真值），
// 以及构建产物目录里的东西。
//
// 目录不需要单独的 skip 表：walkTracked 走 git ls-files，
// 被 .gitignore 忽略的依赖树/构建产物本来就不会列出来（t280 删掉了
// 一张没人引用的 skipDirs，免得读者以为遍历是整个工作树）。
var skipFiles = map[string]bool{
	filepath.Join("laiyipao", "deploy", ".local.keys"):       true,
	filepath.Join("laiyipao", "deploy", "remote-config.env"): true,
}

// isProbablyText 判断是不是文本文件：前 8KB 里有 NUL 字节就不是。
func isProbablyText(path string) bool {
	f, err := os.Open(path)
	if err != nil {
		return false
	}
	defer f.Close()
	buf := make([]byte, 8192)
	n, _ := f.Read(buf)
	return !strings.ContainsRune(string(buf[:n]), 0)
}

// walkTracked 只遍历 git 跟踪/待提交的文件（git ls-files -z），
// 而不是整个工作树 —— 被 .gitignore 忽略的本地产物（.agent-teams/、
// .playwright-cli/、Temp/ 等）从来不会进公开仓库，扫它们只会制造假警报。
// 文件名按 NUL 分隔读取，天然支持含空格/换行的路径。
func walkTracked(t *testing.T, root string, visit func(rel string, path string)) {
	t.Helper()
	cmd := exec.Command("git", "ls-files", "-z", "--cached", "--others", "--exclude-standard")
	cmd.Dir = root
	out, err := cmd.Output()
	if err != nil {
		t.Fatalf("枚举 git 跟踪文件失败（需要 git 在 PATH 上）：%v", err)
	}
	for _, rel := range strings.Split(string(out), "\x00") {
		if rel == "" {
			continue
		}
		rel = filepath.FromSlash(rel)
		if skipFiles[rel] {
			continue
		}
		visit(rel, filepath.Join(root, rel))
	}
}

// localSecrets 从 .local.keys 读出真值（键名 → 值）。
//
// 解析是「取等号后整行」，不做任何转换 —— 真值原样拿来做子串比对。
// executed=false 表示真值扫描**没有执行**（CI 上没有该文件）：
// 调用方必须 Skip 而不是当作通过，并把已执行/未执行的规则数写进原因。
func localSecrets(t *testing.T, root string) (secrets map[string]string, executed bool) {
	t.Helper()
	out := map[string]string{}
	p := filepath.Join(root, "laiyipao", "deploy", ".local.keys")
	b, err := os.ReadFile(p)
	if err != nil {
		return nil, false
	}
	for _, line := range strings.Split(string(b), "\n") {
		line = strings.TrimSpace(line)
		if line == "" || strings.HasPrefix(line, "#") {
			continue
		}
		k, v, ok := strings.Cut(line, "=")
		if !ok {
			continue
		}
		k, v = strings.TrimSpace(k), strings.TrimSpace(v)
		if v == "" {
			continue
		}
		out[k] = v
		// DSN 里还嵌着库口令 —— 它也是真值，且是最容易单独泄露的那个。
		if k == "DB_DSN" {
			if at := strings.LastIndex(v, "@"); at > 0 {
				cred := v[:at]
				if colon := strings.Index(cred, ":"); colon >= 0 {
					if pw := cred[colon+1:]; pw != "" {
						out["DB_PASSWORD"] = pw
					}
				}
			}
		}
	}
	return out, len(out) > 0
}

// secretHits 返回 content 里出现的真值键名（同一个键只报一次，按名排序）。
//
// 太短的值（< 8 字符）不参与比对：子串会到处命中，只会制造噪声。
func secretHits(content string, secrets map[string]string) []string {
	var hits []string
	for name, val := range secrets {
		if len(val) < 8 {
			continue
		}
		if strings.Contains(content, val) {
			hits = append(hits, name)
		}
	}
	sort.Strings(hits)
	return hits
}

// TestNoRealSecretsInRepo 守「真值不进仓库」。
//
// 没有 .local.keys（CI）时显式 Skip：原因里写「0/1 条规则未执行」，
// `go test` 汇总里的 skipped 计数就是它。这是「没执行」，不是「通过了」。
func TestNoRealSecretsInRepo(t *testing.T) {
	root := findRepoRoot(t)
	secrets, executed := localSecrets(t, root)
	if !executed {
		t.Skipf("[secrets-guard] 真值子串扫描 0/1 条规则未执行（Skip ≠ 通过）：" +
			"laiyipao/deploy/.local.keys 不存在或没解析出真值；CI 上就是这样。" +
			"定位信息/凭据形状守卫不受影响，见 TestNoInfraIdentifiersInRepo / TestNoJWTLiteralInRepo")
	}
	t.Logf("[secrets-guard] 真值子串扫描 1/1 条规则执行：%d 个真值参与比对", len(secrets))

	var hits []string
	walkTracked(t, root, func(rel, path string) {
		if !isProbablyText(path) {
			return
		}
		b, err := os.ReadFile(path)
		if err != nil {
			return
		}
		for _, name := range secretHits(string(b), secrets) {
			hits = append(hits, rel+" ← 含有 .local.keys 的 "+name)
		}
	})
	if len(hits) > 0 {
		t.Fatalf("仓库里有 %d 处真值（口令/域名/DSN 等）：\n  %s\n"+
			"这些值来自 laiyipao/deploy/.local.keys（不入库）。"+
			"一旦推上去就是**公开**的，必须立刻轮换并清干净。",
			len(hits), strings.Join(hits, "\n  "))
	}
}

// 定位信息与凭据形状：私钥路径、PEM 私钥头、按 IP 的 root 登录、高熵 token。
//
// 这些在本仓**没有任何合法用途**，所以可以无条件禁止 ——
// 噪声为零的守卫才有人留着。测试夹具的做法见 TestNoInfraIdentifiersInRepo 上方。
var (
	// 私钥路径：.ssh/ 下常见私钥名（id_*）或带私钥扩展名（.pem/.p12/.ppk）。
	// 不只 .pem：id_rsa / id_ed25519 通常没有后缀。
	privateKeyPathRe = regexp.MustCompile(`\.ssh/(?:id_[A-Za-z0-9]+|[A-Za-z0-9_.-]+\.(?:pem|p12|ppk))`)
	rootLoginIPRe    = regexp.MustCompile(`root@[0-9]{1,3}\.[0-9]{1,3}`)
	// PEM 私钥头：头部 + 至少一行 base64 正文才算。只有头部常量不算私钥
	// （解析 PEM 的生产代码本来就要持有这些分隔符，oa4rust/signature 就是）。
	// 正则源码不匹配自己（[A-Z0-9 ]* 不匹配方括号/尖括号，\n 在源码里是字面反斜杠）。
	pemPrivateKeyRe = regexp.MustCompile(`-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\r\n]+[A-Za-z0-9+/=]{16,}`)
	// 高熵 token：只认已知服务前缀 + 足够长的随机串，避免把普通长串算进来。
	highEntropyTokenRe = regexp.MustCompile(`(?:gh[pousr]_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{22,}|xox[baprs]-[A-Za-z0-9-]{10,}|AKIA[0-9A-Z]{16}|sk-[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{35}|glpat-[A-Za-z0-9_-]{20,}|npm_[A-Za-z0-9]{36})`)
)

// pemFixtureFiles 是只含测试夹具密钥的 Rust 文件。
//
// 放行条件**不是整文件**：命中必须落在某个 `#[cfg(test)]` 区段内
// （见 testRegions；找不到区段就不放行）。
var pemFixtureFiles = map[string]bool{
	filepath.Join("oa4rust", "backend", "crates", "signature", "src", "lib.rs"):         true,
	filepath.Join("oa4rust", "backend", "crates", "secret_leak_guard", "src", "lib.rs"): true,
}

// infraRule 是一条「定位信息/凭据形状」规则。
type infraRule struct {
	name string
	re   *regexp.Regexp
	// example 是失败提示里的占位写法，必须写得**不匹配 re 本身**。
	example string
	// testTailAllow 非空时：这些登记文件里 #[cfg(test)] 之后的命中不算。
	testTailAllow map[string]bool
}

var infraRules = []infraRule{
	{name: "私钥路径", re: privateKeyPathRe, example: "~/.ssh/<KEY>.pem"},
	{name: "PEM 私钥头", re: pemPrivateKeyRe, example: "-----BEGIN <TYPE> PRIVATE KEY-----", testTailAllow: pemFixtureFiles},
	{name: "root@IP 登录", re: rootLoginIPRe, example: "root@<IP>"},
	{name: "高熵 token", re: highEntropyTokenRe, example: "<TOKEN>"},
}

// testRegions 返回 Rust 文件里 `#[cfg(test)]` 标记的区段 [start,end)：
// 从标记到其后第一个顶格的 `}`（模块结束）。
//
// 只是启发式，但比「整文件」或「最后一个标记之后」精确：
// 一个文件里可以有多个测试模块（signature/src/lib.rs 就有两个），
// 它们之间的生产代码不应被放行。
func testRegions(content []byte) [][2]int {
	var regions [][2]int
	marker := []byte("#[cfg(test)]")
	for off := 0; off < len(content); {
		i := bytes.Index(content[off:], marker)
		if i < 0 {
			break
		}
		start := off + i
		end := len(content)
		if j := bytes.Index(content[start:], []byte("\n}")); j >= 0 {
			end = start + j + len("\n}")
		}
		regions = append(regions, [2]int{start, end})
		off = end
	}
	return regions
}

// allowedInTestRegion 判断 rel 文件里位于 off 的命中是否属于「已登记的测试区」。
//
// 只放行登记文件里 #[cfg(test)] 区段内的内容，而不是整文件：
// 整文件放行会把同一文件生产代码里的真凭据也忽略掉（t273 M3）。
// 找不到区段时一律不放行（fail-closed）。
func allowedInTestRegion(rel string, content []byte, off int, files map[string]bool) bool {
	if !files[rel] {
		return false
	}
	for _, r := range testRegions(content) {
		if off >= r[0] && off < r[1] {
			return true
		}
	}
	return false
}

// infraHits 返回命中的「文件:行 + 规则名」（每条规则每个文件只报第一处，
// 避免一个文件里几十个命中刷屏）。
//
// 绝不回传命中片段：片段本身可能就是真凭据，测试日志会被 CI 保存、
// 被贴进 issue。只给定位（文件:行）与规则名，人自己去看那一行。
func infraHits(rel string, content []byte) []string {
	var hits []string
	for _, rule := range infraRules {
		for _, loc := range rule.re.FindAllIndex(content, -1) {
			if rule.testTailAllow != nil && allowedInTestRegion(rel, content, loc[0], rule.testTailAllow) {
				continue
			}
			line := bytes.Count(content[:loc[0]], []byte("\n")) + 1
			hits = append(hits, fmt.Sprintf("%s:%d ← %s", rel, line, rule.name))
			break
		}
	}
	return hits
}

// TestNoInfraIdentifiersInRepo 守「定位信息与凭据形状不进仓库」。
func TestNoInfraIdentifiersInRepo(t *testing.T) {
	root := findRepoRoot(t)

	var hits []string
	walkTracked(t, root, func(rel, path string) {
		if !isProbablyText(path) {
			return
		}
		b, err := os.ReadFile(path)
		if err != nil {
			return
		}
		hits = append(hits, infraHits(rel, b)...)
	})
	if len(hits) > 0 {
		t.Fatalf("仓库里有 %d 处定位信息/凭据形状：\n  %s\n"+
			"它们单独不足以进门（进门的钥匙是口令），但会把「该往哪打」写清楚。\n"+
			"请改成占位符：<YOUR_TEST_DOMAIN> / <TEST_HOST> / ~/.ssh/<KEY>.pem / <TOKEN>。",
			len(hits), strings.Join(hits, "\n  "))
	}
}

// 历史遗留守卫：docs/work/cross/ops/2026-11-14-001-current-state.md 的本地代理记录只准写占位符。
//
// 为什么单独一条：TestNoRealSecretsInRepo 依赖 .local.keys，CI / 干净 worktree 里
// 该文件不存在会显式 Skip（不是通过）。这条只检查结构性事实，不需要真值，任何环境都执行。
var currentStateProxyRe = regexp.MustCompile(`本地代理\s+127\.0\.0\.1:\d+\s*[→-]\s*([^\s，。）]+)`)

func TestCurrentStateDocUsesDomainPlaceholder(t *testing.T) {
	root := findRepoRoot(t)
	p := filepath.Join(root, "docs", "work", "cross", "ops", "2026-11-14-001-current-state.md")
	b, err := os.ReadFile(p)
	if err != nil {
		t.Fatalf("读不到 %s：%v", p, err)
	}
	ms := currentStateProxyRe.FindAllStringSubmatch(string(b), -1)
	if len(ms) == 0 {
		t.Fatal("没找到「本地代理 ... → ...」记录；格式若已改，请同步更新这条守卫")
	}
	for _, m := range ms {
		// 失败信息绝不打印 m[1]：它一旦是真值，日志本身就成了泄露。
		if strings.TrimSpace(m[1]) != "<YOUR_TEST_DOMAIN>" {
			t.Errorf("docs/work/cross/ops/2026-11-14-001-current-state.md 的本地代理目标不是占位符；必须写 <YOUR_TEST_DOMAIN>")
		}
	}
}

// JWT 字面量守卫：仓库里不得出现真实签发的 JWT token。
//
// 为什么：QA 审计脚本常用 localStorage.setItem 注入真 token 来绕过登录，
// 把 token 原文留在脚本/日志里 = 把可重放凭据入库。真 token 即使过期，
// payload 里的 sid/uid 仍是会话定位信息。eyJ 是 JWT header base64 的固定前缀，
// 三段式 x.y.z 是 JWT 的形状；每段至少 8 字符以避开短占位符噪声。
//
// 白名单：OIDC 测试夹具里的两个假 token 常量（VALID_TOKEN / EXPIRED_TOKEN）。
// 只按**行级**放行：命中所在行必须包含这两个常量名之一；同一文件其它行出现
// JWT 仍然红（整文件放行会把生产代码里的真 token 也忽略掉，t273 M3）。
//
// 失败信息只列文件相对路径，绝不打印 token 原文 —— 否则测试日志本身成了泄露。
var (
	jwtLiteralRe = regexp.MustCompile(`eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}`)
	// 文件 → 允许出现假 token 的常量名（行级匹配）。
	jwtFixtureFiles = map[string][]string{
		filepath.Join("oa4rust", "backend", "crates", "auth", "src", "oidc.rs"): {
			"const VALID_TOKEN", "const EXPIRED_TOKEN",
		},
	}
)

// lineAt 返回 content 里 off 所在行的内容（不含换行）。
func lineAt(content []byte, off int) string {
	start := bytes.LastIndexByte(content[:off], '\n') + 1
	end := bytes.IndexByte(content[off:], '\n')
	if end < 0 {
		return string(content[start:])
	}
	return string(content[start : off+end])
}

// jwtAllowed 判断 rel 文件里位于 off 的 JWT 命中是否为登记过的测试夹具。
func jwtAllowed(rel string, content []byte, off int) bool {
	markers, ok := jwtFixtureFiles[rel]
	if !ok {
		return false
	}
	line := lineAt(content, off)
	for _, m := range markers {
		if strings.Contains(line, m) {
			return true
		}
	}
	return false
}

// jwtHits 返回不允许的 JWT 命中（同一文件只报第一处「文件:行」，
// 绝不回传 token 原文）。
func jwtHits(rel string, content []byte) []string {
	for _, loc := range jwtLiteralRe.FindAllIndex(content, -1) {
		if jwtAllowed(rel, content, loc[0]) {
			continue
		}
		line := bytes.Count(content[:loc[0]], []byte("\n")) + 1
		return []string{fmt.Sprintf("%s:%d ← JWT 字面量", rel, line)}
	}
	return nil
}

func TestNoJWTLiteralInRepo(t *testing.T) {
	root := findRepoRoot(t)

	var hits []string
	walkTracked(t, root, func(rel, path string) {
		if !isProbablyText(path) {
			return
		}
		b, err := os.ReadFile(path)
		if err != nil {
			return
		}
		hits = append(hits, jwtHits(rel, b)...)
	})
	if len(hits) > 0 {
		t.Fatalf("仓库里有 %d 处 JWT 字面量（可能是真实签发的 token）：\n  %s\n"+
			"请从环境变量/占位符读取 token，例如 <YOUR_TEST_TOKEN>；不要把 token 原文写进脚本或日志。",
			len(hits), strings.Join(hits, "\n  "))
	}
}

// 反证用例（t280）：每条规则先注入一个**假值**证明它会红，再删掉证明会绿。
//
// 所有假值都在运行时拼接：源码里不出现完整形状，否则本文件会被自己的
// 规则扫中（守卫扫 git 跟踪文件，包括它自己）。绝不提交真实值。

// TestSecretHitsCatchesInjectedValue 是①的反证。
func TestSecretHitsCatchesInjectedValue(t *testing.T) {
	fake := "fake-secret-" + "value-9f3a"
	if got := secretHits("x "+fake+" y", map[string]string{"FAKE": fake}); len(got) != 1 || got[0] != "FAKE" {
		t.Fatalf("注入假真值后应命中 FAKE，got %v", got)
	}
	if got := secretHits("x "+fake+" y", map[string]string{}); len(got) != 0 {
		t.Fatalf("没有真值时应零命中，got %v", got)
	}
	if got := secretHits("abc", map[string]string{"SHORT": "abc"}); len(got) != 0 {
		t.Fatalf("短值不参与比对，got %v", got)
	}
}

// TestLocalSecretsCountsExecution 钉住「没执行 ≠ 通过」：
// 没有 .local.keys 时必须 executed=false（调用方据此 Skip 并写明规则数），
// 有真值时解析出键值且 executed=true，DSN 里嵌的库口令也算真值。
func TestLocalSecretsCountsExecution(t *testing.T) {
	root := t.TempDir()
	if secrets, executed := localSecrets(t, root); executed || len(secrets) != 0 {
		t.Fatalf("没有 .local.keys 时必须报「未执行」，got executed=%v secrets=%v", executed, secrets)
	}
	dir := filepath.Join(root, "laiyipao", "deploy")
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	content := "# 注释\n\nFAKE_TOKEN = " + strings.Repeat("f", 12) + "\n" +
		"DB_DSN = postgres://u:" + strings.Repeat("p", 12) + "@localhost:5432/db\n"
	if err := os.WriteFile(filepath.Join(dir, ".local.keys"), []byte(content), 0o600); err != nil {
		t.Fatal(err)
	}
	secrets, executed := localSecrets(t, root)
	if !executed {
		t.Fatalf("有真值时 executed 必须为 true")
	}
	if _, ok := secrets["FAKE_TOKEN"]; !ok {
		t.Fatalf("应解析出 FAKE_TOKEN，got %v", secrets)
	}
	if _, ok := secrets["DB_PASSWORD"]; !ok {
		t.Fatalf("DSN 里嵌的库口令也要算真值，got %v", secrets)
	}
}

// TestInfraRulesCatchCounterExamples 是②的反证：每条规则都必须真的能命中
// 一个运行时拼出来的假值，否则规则形同虚设。
func TestInfraRulesCatchCounterExamples(t *testing.T) {
	cases := []struct {
		rule string
		fake string
	}{
		{"私钥路径", "scp ~/.ssh/" + "id_demo host:"},
		{"私钥路径", "key at ~/.ssh/" + "deploy.p12"},
		{"PEM 私钥头", "-----BEGIN " + "RSA PRIVATE KEY-----\n" + strings.Repeat("A", 20) + "\n"},
		{"root@IP 登录", "ssh root@" + "10.0" + ".0.1"},
		{"高熵 token", "token=ghp_" + strings.Repeat("A", 36)},
	}
	for _, c := range cases {
		t.Run(c.rule, func(t *testing.T) {
			var re *regexp.Regexp
			for _, rule := range infraRules {
				if rule.name == c.rule {
					re = rule.re
					break
				}
			}
			if re == nil {
				t.Fatalf("没有登记名为 %q 的规则", c.rule)
			}
			if !re.MatchString(c.fake) {
				t.Fatalf("反证失效：%q 未被规则 %q 命中，规则形同虚设", c.fake, c.rule)
			}
		})
	}
	// 删掉假值 → 中性文本必须零命中（规则不是永远为真）。
	for _, rule := range infraRules {
		if rule.re.MatchString("普通中文说明，没有任何凭据") {
			t.Errorf("规则 %q 命中中性文本，噪声过大", rule.name)
		}
	}
	// 只有 PEM 头、没有正文不算私钥：解析 PEM 的生产代码本来就持有分隔符。
	if pemPrivateKeyRe.MatchString("-----BEGIN " + "PRIVATE KEY-----") {
		t.Fatalf("只有 PEM 头、没有 base64 正文不应命中")
	}
}

// TestPEMFixtureAllowanceOnlyCoversTestRegion 钉住②的放行边界：
// 登记文件只在 #[cfg(test)] 区段内放行，生产区段与未登记文件一律红。
func TestPEMFixtureAllowanceOnlyCoversTestRegion(t *testing.T) {
	rel := filepath.Join("oa4rust", "backend", "crates", "signature", "src", "lib.rs")
	pem := "-----BEGIN " + "PRIVATE KEY-----\n" + strings.Repeat("A", 20) + "\n"
	prod := []byte("const PEM: &str = \"" + pem + "\";\n")
	if got := infraHits(rel, prod); len(got) == 0 {
		t.Fatalf("生产区段（#[cfg(test)] 之前）的 PEM 不应被放行")
	}
	testRegion := []byte("#[cfg(test)]\nmod tests {\n  const PEM: &str = \"" + pem + "\";\n}\n")
	if got := infraHits(rel, testRegion); len(got) != 0 {
		t.Fatalf("登记文件的测试区段应放行，got %v", got)
	}
	other := []byte("#[cfg(test)]\nconst PEM: &str = \"" + pem + "\";\n")
	if got := infraHits("laiyipao/server/x.go", other); len(got) == 0 {
		t.Fatalf("未登记文件即使在测试区段也不应放行")
	}
}

// TestJWTFixtureAllowanceOnlyCoversNamedConsts 钉住③的放行边界：
// 只放行 VALID_TOKEN / EXPIRED_TOKEN 所在行，同文件其它行与未登记文件仍红。
func TestJWTFixtureAllowanceOnlyCoversNamedConsts(t *testing.T) {
	rel := filepath.Join("oa4rust", "backend", "crates", "auth", "src", "oidc.rs")
	fake := "eyJ" + strings.Repeat("a", 8) + "." + strings.Repeat("b", 8) + "." + strings.Repeat("c", 8)
	allowed := []byte("    const VALID_TOKEN: &str = \"" + fake + "\";\n")
	if got := jwtHits(rel, allowed); len(got) != 0 {
		t.Fatalf("VALID_TOKEN 夹具行应放行，got %v", got)
	}
	otherLine := []byte("    let t = \"" + fake + "\";\n")
	if got := jwtHits(rel, otherLine); len(got) == 0 {
		t.Fatalf("非夹具常量行不应放行")
	}
	if got := jwtHits("laiyipao/server/x.go", allowed); len(got) == 0 {
		t.Fatalf("未登记文件不应放行")
	}
}
