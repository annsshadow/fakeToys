// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// Package httpapi 提供 Fiber 路由、中间件与处理器。
package httpapi

import (
	"crypto/rand"
	"encoding/hex"
	"fmt"
	"log"
	"regexp"
	"runtime/debug"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/gofiber/fiber/v3"
	"github.com/gofiber/fiber/v3/middleware/limiter"

	"github.com/laiyipao/server/internal/httpapi/httperr"
	"github.com/laiyipao/server/internal/service"
)

// devMode 决定 CORS 是否允许 `*`。
//
// ⚠️ 由 `SetDevMode` 在 `Register` 开头设置。默认值 false 是**故意的**：
// 任何没走 `Register` 的调用方（例如直接 `buildApp` 的测试）都会拿到
// 「不发 CORS 头」的保守行为，而不是悄悄拿到 `*`。
var devMode bool

// SetDevMode 告诉中间件层当前是不是开发环境。
func SetDevMode(dev bool) { devMode = dev }

// APIError / ErrorBody 是 httperr 的别名。
//
// ⚠️ 错误响应的**写法**只在 `internal/httpapi/httperr` 里（R69）。
// 这里保留别名只为既有调用方（main.go 的 ErrorHandler、测试）不必改名；
// 新代码请直接用 httperr.New 构造错误、return err，不要自己写响应。
type APIError = httperr.APIError
type ErrorBody = httperr.ErrorBody

// --- 中间件 ---

// --- 请求级追踪标识（R84）---
//
// # 解决什么
//
// 一次请求此前分散在三处日志里且零关联：访问日志（requestLogger）、
// 5xx 错误详情（httperr.Render）、慢结算日志（service.recordSettleTiming）。
// 出问题时没法把「这个玩家的这次 503」和「那条 30s 超时的 SQL」串起来
// （R82 死锁现场：错误行与访问行是两行无关联字段的日志）。
//
// # 形状
//
// 每个请求一个 trace id：客户端/上游带 `X-Request-Id` 且**过白名单**则继承，
// 否则服务端重新生成（16 字节 crypto/rand 的 hex，32 字符）。
// 出现在：① 访问日志 ② 错误详情日志 ③ 慢结算日志 ④ 响应头 X-Request-Id
// （客户端报障时提供，服务端按它反查全部日志行）。
//
// ⚠️ **为什么不能把客户端值原样回显进日志**：`X-Request-Id` 是任意的
// 客户端输入，原样写日志 = 日志注入面（`\r\n` 伪造日志行、超长串爆磁盘、
// 塞进敏感词绕过禁词检查）。白名单只放 `A-Za-z0-9_-`（8~64 字符）；
// 不合法就**重新生成**而不是拒绝请求 —— 这个头是便利设施不是契约，
// 为一个坏头 400 会误伤正常代理。
//
// service 层经 `ctx.Value("trace_id")` 读取（fiber 的 Locals 落在
// fasthttp userValues 上，`*fasthttp.RequestCtx` 作为 context.Context
// 时按 string key 原样返回 —— 这条链路由 trace_middleware_test 钉住）。
const traceIDLocalsKey = "trace_id"

// traceIDPattern 是继承值的格式白名单（含服务端生成值的形状）。
var traceIDPattern = regexp.MustCompile(`^[A-Za-z0-9_-]{8,64}$`)

// newTraceID 生成服务端 trace id（32 个 hex 字符，落在白名单内）。
func newTraceID() string {
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		// crypto/rand 失败时不降级成可预测 id —— 它是关联标识不是安全凭证，
		// 但「可预测」会让攻击者往别人报障的 id 上伪造日志行。直接抬错。
		panic(fmt.Sprintf("crypto/rand 不可用: %v", err))
	}
	return hex.EncodeToString(b[:])
}

// traceMiddleware 生成或继承 trace id，写 Locals + 响应头。
// 必须挂在 requestLogger **之前**（访问日志要带上它）。
func traceMiddleware() fiber.Handler {
	return func(c fiber.Ctx) error {
		id := c.Get("X-Request-Id")
		if !traceIDPattern.MatchString(id) {
			id = newTraceID()
		}
		c.Locals(traceIDLocalsKey, id)
		c.Set("X-Request-Id", id)
		return c.Next()
	}
}

// traceIDOf 从 fiber 上下文取 id（中间件之后必有；防御性兜底 "-"，
// 保证日志格式字段齐整）。
func traceIDOf(c fiber.Ctx) string {
	if v, ok := c.Locals(traceIDLocalsKey).(string); ok && v != "" {
		return v
	}
	return "-"
}

// --- 访问日志身份标识（R85）---
//
// # 脱敏边界（测试钉住，别破）
//
// 访问日志只允许出现四种身份形态：
//   - `user#N`：内部数字 user id（认证成功，Locals 已有 —— **零新增查询**，
//     身份来自 requireUser 的认证结果）；
//   - `admin#N`：内部数字 admin id（requireAdmin 的认证结果。
//     R86 实抓：没有它时管理端请求全部误标 bad_token，
//     运营会以为后台正在被爆破）；
//   - `bad_token`：带了 Authorization 头但没认证上（无效/过期/伪造 ——
//     这本身就是「有人在拿坏令牌探路」的运营信号；令牌内容绝不写出）；
//   - `anon`：没带凭证的公开请求。
//
// 绝不出现：昵称、openid、guest_token、JWT 串、手机号、admin 用户名。
// 昵称恰好是数字时也不会混进 user# 字段（值只来自 Locals 的 int64）。
func accessIdentity(c fiber.Ctx) string {
	if uid, ok := c.Locals("user_id").(int64); ok && uid > 0 {
		return "user#" + strconv.FormatInt(uid, 10)
	}
	if aid, ok := c.Locals("admin_id").(int64); ok && aid > 0 {
		return "admin#" + strconv.FormatInt(aid, 10)
	}
	if c.Get("Authorization") != "" {
		return "bad_token"
	}
	return "anon"
}

// accessAgg 是访问日志的进程内聚合（R85 要求 2：运营信号）。
//
// 聚合两个口径：
//  1. 身份类 × 状态段计数（anon/bad_token/user × 2xx/4xx/5xx，低基数），
//     「认证失败率」「匿名流量占比」直接可算；
//  2. 错误 top-N（user#N → 4xx+5xx 计数）：「谁在被打/谁在刷」。
//
// ⚠️ **进程内计数，多实例下不是全局口径**：N 个副本各记一份，
// 全局值 = 各副本之和（Prometheus sum() 聚合即可）；top-N 全局语义
// 同理需跨实例合并，单实例部署下本表即全局。
type accessAgg struct {
	mu       sync.Mutex
	counts   map[string]map[string]int64 // identity → statusClass → n
	errByUID map[int64]int64             // user#N → 4xx+5xx 次数
}

func newAccessAgg() *accessAgg {
	return &accessAgg{counts: map[string]map[string]int64{}, errByUID: map[int64]int64{}}
}

// accessErrTopCap 是 errByUID 的键数上限：超出即整表清空重来
// （与 AdminUsersCountCacheTTL 的键数上限同一哲学：宁可一次全丢，
// 不留无界增长；丢的代价是 top-N 重新积累一个窗口）。
const accessErrTopCap = 256

// recordAccess 每个请求一条：身份类计数 + 错误用户的 top-N 计数。
func (a *accessAgg) recordAccess(identity string, status int, uid int64) {
	class := "2xx"
	switch {
	case status >= 500:
		class = "5xx"
	case status >= 400:
		class = "4xx"
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	m := a.counts[identity]
	if m == nil {
		m = map[string]int64{}
		a.counts[identity] = m
	}
	m[class]++
	if uid > 0 && status >= 400 {
		// 容量清理只在「确实要插入新键」时做。不能在查找之前无条件清空：
		// 那样键数一到上限，之后每个错误请求都会把整表清掉，top-N 永远
		// 只剩 1 条（注释里说的「重新积累一个窗口」根本不会发生）。
		// 与 AdminUsersCountCache 的容量清理同一形状。
		if _, ok := a.errByUID[uid]; !ok && len(a.errByUID) >= accessErrTopCap {
			a.errByUID = map[int64]int64{}
		}
		a.errByUID[uid]++
	}
}

// accessAggSnapshot 是 /metrics 渲染用的只读快照。
type accessAggSnapshot struct {
	Counts map[string]map[string]int64
	TopErr []accessErrEntry
}

type accessErrEntry struct {
	UserID int64
	Errors int64
}

func (a *accessAgg) snapshot() accessAggSnapshot {
	a.mu.Lock()
	defer a.mu.Unlock()
	out := accessAggSnapshot{Counts: map[string]map[string]int64{}}
	for id, m := range a.counts {
		cp := map[string]int64{}
		for k, v := range m {
			cp[k] = v
		}
		out.Counts[id] = cp
	}
	for uid, n := range a.errByUID {
		out.TopErr = append(out.TopErr, accessErrEntry{UserID: uid, Errors: n})
	}
	// 只留前 10（metrics 标签基数纪律）。
	for i := 0; i < len(out.TopErr); i++ {
		for j := i + 1; j < len(out.TopErr); j++ {
			if out.TopErr[j].Errors > out.TopErr[i].Errors {
				out.TopErr[i], out.TopErr[j] = out.TopErr[j], out.TopErr[i]
			}
		}
	}
	if len(out.TopErr) > 10 {
		out.TopErr = out.TopErr[:10]
	}
	return out
}

// --- 访问日志分级（LOG_LEVEL 的消费方，第 4 轮）---
//
// LOG_LEVEL 此前只在 config 解析、全仓零消费（死配置）。这里给它最小的
// 分级消费：stdlib log，不引第三方日志库 —— 本服务要记的量级
// （500 原因 + 4xx + 慢请求）用不上结构化日志的复杂度。
//
// 分级阶梯（默认 info）：
//   - error：500 的真实原因（failErr）、直接写出的 5xx 响应
//   - warn ：4xx 响应
//   - info ：慢请求（≥ slowRequestThreshold）
//   - debug：其余全部访问 + handler 返回错误但未写 500 的路径

type logLevel int32

const (
	logDebug logLevel = iota
	logInfo
	logWarn
	logError
)

// accessLevel 是当前访问日志级别。原子读：日志判定在每个请求上，
// 不为读档引入锁。
var accessLevel atomic.Int32

// slowRequestThreshold 是「慢请求」的判定线（info 级）。测试会调小它。
var slowRequestThreshold = time.Second

// parseLogLevel 解析 LOG_LEVEL。未知值回退 info 并打警告：
// 配置写错不该静默（运维以为记了其实没记），也不该因此打死进程。
func parseLogLevel(s string) logLevel {
	switch strings.ToLower(strings.TrimSpace(s)) {
	case "debug":
		return logDebug
	case "info", "":
		return logInfo
	case "warn", "warning":
		return logWarn
	case "error":
		return logError
	default:
		log.Printf("[http] 未知 LOG_LEVEL %q，按 info 处理（可选 debug/info/warn/error）", s)
		return logInfo
	}
}

// SetLogLevel 设置访问日志级别（Register 启动时从 config.LOG_LEVEL 调一次；
// 测试直接调用）。与 SetDevMode 同款包级形状。
func SetLogLevel(s string) { accessLevel.Store(int32(parseLogLevel(s))) }

// logAt 按级别打日志，级别低于当前档的调用直接丢弃。
func logAt(level logLevel, format string, args ...any) {
	if int32(level) < accessLevel.Load() {
		return
	}
	log.Printf(format, args...)
}

// accessMetrics 是访问日志聚合的进程内实例（R85）。
//
// 包级与 R72 的 var 阈值同一模式：生产只写（requestLogger 每请求一条），
// /metrics 渲染读快照；测试整体替换实例即可隔离，不必重启进程。
var accessMetrics = newAccessAgg()

// requestLogger 记录访问日志并写 X-Request-Duration（分级见 logLevel）。
//
// 字段结构固定（R85，便于采集）：`req=<trace> id=<identity> <方法> <路径> -> <状态> (<耗时>)`
// —— 键值对前缀固定，采集端按空格切分即可，不要往中间插自由文本。
func requestLogger() fiber.Handler {
	return func(c fiber.Ctx) error {
		start := time.Now()
		err := c.Next()
		dur := time.Since(start)
		c.Set("X-Request-Duration", dur.String())
		status := c.Response().StatusCode()
		// R69：handler 改为「只 return err」，ErrorHandler 在中间件之后才写响应，
		// 所以 `c.Response().StatusCode()` 此时仍是 200。必须先用错误**最终会写成**
		// 的状态来分级 —— 否则所有 4xx 访问日志都会掉进 debug 档而消失
		// （`TestAccessLogLevels` 抓到了这条）。
		if err != nil {
			status = httperr.StatusOf(err)
		}
		// R85：身份脱敏（user#N / bad_token / anon，零新增查询）+ 运营聚合。
		identity := accessIdentity(c)
		var uid int64
		if v, ok := c.Locals("user_id").(int64); ok {
			uid = v
		}
		accessMetrics.recordAccess(identity, status, uid)
		switch {
		case status >= 500:
			// 5xx 的真实原因由 httperr.Render 按 error/warn 级落日志，不重复；
			// 这里只补一行「哪个端点、耗时多少」的访问记录。
			logAt(logError, "[http] req=%s id=%s %s %s -> %d (%s)",
				traceIDOf(c), identity, c.Method(), redactForLog(c.OriginalURL()), status, dur)
		case status >= 400:
			logAt(logWarn, "[http] req=%s id=%s %s %s -> %d (%s)",
				traceIDOf(c), identity, c.Method(), redactForLog(c.OriginalURL()), status, dur)
		case dur >= slowRequestThreshold:
			logAt(logInfo, "[http] req=%s id=%s %s %s -> %d (%s，慢请求)",
				traceIDOf(c), identity, c.Method(), redactForLog(c.OriginalURL()), status, dur)
		default:
			logAt(logDebug, "[http] req=%s id=%s %s %s -> %d (%s)",
				traceIDOf(c), identity, c.Method(), redactForLog(c.OriginalURL()), status, dur)
		}
		return err
	}
}

// requireAdmin 校验管理员 Bearer 令牌并把 admin_id、admin_role 写入 Locals。
func requireAdmin(s *service.Service) fiber.Handler {
	return func(c fiber.Ctx) error {
		token := bearerToken(c)
		if token == "" {
			return httperr.New(fiber.StatusUnauthorized, httperr.CodeUnauthorized, "缺少 Authorization 头")
		}
		adminID, role, err := s.ResolveAdminSession(c.RequestCtx(), token)
		if err != nil {
			return err
		}
		c.Locals("admin_id", adminID)
		c.Locals("admin_role", role)
		return c.Next()
	}
}

// requireWritable 拒绝 readonly 账号的写操作。
//
// 必须挂在 requireAdmin **之后**（requireAdmin 负责写 admin_role）。
//
// ⚠️ 第 127 轮：admin_users.role 自 00007 迁移就标了 admin/ops/readonly
// 三个角色，但**没有任何端点消费它** —— readonly 账号可以和 admin 一样
// 封禁玩家、发币、改关卡/商城。
//
// ⚠️ 第 155 轮改成 **fail-closed 白名单**：只有 `admin` / `ops` 可写，
// 其余（含空串、未知值）一律 403。
// 此前的语义是「只拒 readonly，未知放行」—— 那意味着把 `admin_users.role`
// 手改成一个拼错的值（如 `readonly ` 尾随空格 / `readonl`）的账号
// 会变成**可写**的：一个数据录入错误直接升级成越权。
// 白名单方向上「未知值」只能朝安全的那一侧倒（拒绝），
// 而列本身 `DEFAULT 'ops'` 覆盖了正常行，误伤的只有**本来就该 403 的行**。
func requireWritable() fiber.Handler {
	return func(c fiber.Ctx) error {
		role, _ := c.Locals("admin_role").(string)
		if role != "admin" && role != "ops" {
			return httperr.New(fiber.StatusForbidden, httperr.CodeRoleNotWritable,
				fmt.Sprintf("当前角色 %q 不可执行写操作（仅 admin/ops）", role))
		}
		return c.Next()
	}
}

// adminIDFrom 读取中间件写入的 admin_id。
func adminIDFrom(c fiber.Ctx) int64 {
	v, ok := c.Locals("admin_id").(int64)
	if !ok {
		return 0
	}
	return v
}

// recoverPanic 兜底 panic，避免单个请求打挂整个进程。
//
// ⚠️ panic 值必须直接落日志：曾经的实现是写进 Locals("internal_error")
// 等着 failErr 来读 —— 但 failErr 只在 handler 正常返回 error 时被调用，
// panic 展开（unwind）后根本不会走到它，那份"详情"永远无人读取，
// 线上只能看到"服务内部错误"五个字，panic 现场完全丢失。
func recoverPanic() fiber.Handler {
	return func(c fiber.Ctx) (err error) {
		defer func() {
			if r := recover(); r != nil {
				log.Printf("[panic] %s %s: %v\n%s", c.Method(), redactForLog(c.OriginalURL()), r, debug.Stack())
				err = httperr.New(fiber.StatusInternalServerError, httperr.CodeInternalError, "服务内部错误")
			}
		}()
		return c.Next()
	}
}

// runRecovered 在独立 goroutine 中执行 fn 并兜底 panic。
// 不能依赖请求级 recoverPanic：goroutine 内的 panic 不会传回主 handler，
// 不捕获会直接打挂整个进程。
func runRecovered(where string, fn func() error) (err error) {
	defer func() {
		if r := recover(); r != nil {
			log.Printf("[panic] goroutine %s: %v\n%s", where, r, debug.Stack())
			err = httperr.New(fiber.StatusInternalServerError, httperr.CodeInternalError, "服务内部错误")
		}
	}()
	return fn()
}

// requireUser 校验 Bearer 令牌并把 user_id 写入 Locals。
func requireUser(s *service.Service) fiber.Handler {
	return func(c fiber.Ctx) error {
		token := bearerToken(c)
		if token == "" {
			return httperr.New(fiber.StatusUnauthorized, httperr.CodeUnauthorized, "缺少 Authorization 头")
		}
		userID, err := s.ResolveUser(c.RequestCtx(), token)
		if err != nil {
			return err
		}
		c.Locals("user_id", userID)
		return c.Next()
	}
}

// optionalUser 只在凭证有效时写入 user_id；无效或缺失继续以游客身份执行。
// 用途限于 R14 /me/advice/action 这类**只读且必须给游客诚实空态**的端点：
// 不写任何用户数据，也不把用户标识回给客户端，因此不会绕过 requireUser 的保护。
func optionalUser(s *service.Service) fiber.Handler {
	return func(c fiber.Ctx) error {
		token := bearerToken(c)
		if token != "" {
			if userID, err := s.ResolveUser(c.RequestCtx(), token); err == nil {
				c.Locals("user_id", userID)
			}
		}
		return c.Next()
	}
}

// bearerToken 从请求头提取令牌。
func bearerToken(c fiber.Ctx) string {
	h := c.Get("Authorization")
	if h == "" {
		return ""
	}
	const prefix = "Bearer "
	if len(h) > len(prefix) && strings.EqualFold(h[:len(prefix)], prefix) {
		return strings.TrimSpace(h[len(prefix):])
	}
	return ""
}

// queryInt 解析查询参数里的整数，并把「存在但不是合法整数」变成 ErrBadInput。
//
// # 为什么不能用 strconv 然后丢错误
//
// 第 104 轮：`adminBattles` 写的是
//
//	userID, _ := strconv.ParseInt(c.Query("user_id", "0"), 10, 64)
//
// 而 service 层的过滤条件是
//
//	($1 = 0 OR br.user_id = $1) AND ($2 = 0 OR br.level_id = $2)
//
// —— **0 是「不过滤」的哨兵值**（`stats.go`）。
// 于是 `?user_id=abc` 解析失败 → 0 → 过滤条件恒真
// → **返回所有用户的战报**，而且返回 **200**。实测确认。
//
// 后果不是「参数没生效」那么轻：运营在查一个疑似作弊的玩家时，
// 若 user_id 打错，看到的是**别人的**战报列表，
// 于是得出「这个人没有异常战报」的结论。
//
// 这是一个**会误导调查方向的静默错误答案**，比 400 坏得多。
//
// # 三种情形必须分开
//
//	（键不存在）  → 返回 def（「不过滤」/「默认页大小」）
//	?limit=      → ErrBadInput（400）
//	?limit=%20   → ErrBadInput（400）
//	?limit=abc   → ErrBadInput（400）
//
// # 为什么「显式空串」也算非法，而不是宽容地当缺失
//
// 我第一版把空串当缺失（理由是「前端拼 URL 可能传空」）。
// **实测推翻了它**：`?user_id=` 走默认值 0 → 不过滤 →
// 200 + **所有人的**战报 —— 与 `?user_id=abc` 危害完全相同。
//
// 宽容在这里不是仁慈，是**开一个同样的洞**。
//
// 而「前端会不会真发空参数」是可以查的，不必猜：
// `admin/src/api/index.ts` 用 `URLSearchParams` 且只在
// `if (params.x)` 为真时 `q.set(...)` —— **从不发空参数**。
//
// 所以判据必须是「键在不在」（`QueryArgs().Has`），
// 而不是「值空不空」（`c.Query(name) != ""`）。
// 前者区分「没传」与「传了但是空的」，后者分不开 ——
// 而这两个的**后果完全不同**。
func queryInt(c fiber.Ctx, name string, def int) (int, error) {
	if !c.RequestCtx().QueryArgs().Has(name) {
		return def, nil
	}
	raw := strings.TrimSpace(c.Query(name))
	v, err := strconv.Atoi(raw)
	if err != nil {
		return 0, fmt.Errorf("%w: 查询参数 %s=%q 不是合法整数", service.ErrBadInput, name, raw)
	}
	return v, nil
}

// maxQueryOffset 是 offset 的硬上限（2026-11-04 第 97 轮）。
//
// # 为什么必须有上界
//
// `OFFSET n` 的代价由**客户端**决定：PostgreSQL 必须先把前 n 行
// （users 还要 LEFT JOIN user_progress / user_wallets）扫出来再丢弃，
// 没有缓存能救。实测（1M users，`GET /admin/users?limit=50`，单请求）：
//
//	offset=0       →   37ms
//	offset=200,000 →  242ms
//	offset=500,000 →  603ms
//	offset=1,500,000 → 1,844ms
//	offset=5,000,000 → 1,240ms（**返回空列表**，28 字节，纯白烧）
//
// 20 并发下 1.5M / 5M 档只有 2.8 qps（p50 7.0s），同一时刻 offset=0 是
// 2572 qps（p50 7.6ms）—— 即：一个合法管理员令牌 + 一条拼错的 offset
// 就能把整个后台列表打停，而它**不返回任何数据**。
//
// 但**单请求拐点 ≠ 并发可承受点**：同样 200,000，单请求 242ms，20 并发下
// 却是 p50 1.49s / p95 1.78s（见下方梯度）。也就是说，按单请求曲线定的上界，
// 在真实并发下会超出预算 6 倍。
//
// # 并发梯度（1M users，c=20，d=20s，同机同库；p95 为判据）
//
//	offset= 10,000 → p50  57.5ms / p95  77.0ms / p99  92.3ms，344.2 QPS
//	offset= 25,000 → p50 137.6ms / p95 180.9ms / p99 214.8ms，146.4 QPS
//	offset= 50,000 → p50 256.0ms / p95 330.2ms / p99 389.5ms， 79.3 QPS ← 首次破 300ms
//	offset=100,000 → p50 495.1ms / p95 794.3ms / p99 885.1ms， 39.8 QPS
//	offset=200,000 → p50 1.49s   / p95 1.78s   / p99 2.09s，   13.8 QPS
//
// 预算取 **p95 ≤ 300ms**，与结算同一口径（R81 定的 300ms 预算）；分页没有理由
// 用比它更宽的隐含预算，何况这里已确认存在攻击面。
// 满足预算的最大**实测**档位是 25,000（p95 180.9ms，留约 40% 余量），
// 下一档 50,000 已 330.2ms。上界就取 25,000。
//
// 为什么不取 30k~40k 的插值：上界必须落在**已实测**的档位上，否则换硬件/换数据
// 规模之后没人知道它还在不在预算里。25,000 也是好记的数。
//
// # 超过 25,000 的合法分页怎么办
//
//   - API 调用方：改用 R77 的 keyset cursor（代价与页大小成正比、与深度无关，
//     比深 offset 便宜一个数量级）；400 的错误文案直接写了这一点。
//   - 后台 UI：el-pagination 只有 prev/pager/next（无跳页输入），实际运营靠筛选
//     而不是翻 500 页；limit=50 时第 501 页起点 offset=25,000 仍合法，第 502 页
//     才会 400。需要 UI 在到界时禁用「下一页」——已记入台账遗留清单，
//     不阻塞本轮：防护本来就该先于 UI 存在。
//
// # 为什么超限是 400 而不是像 limit 那样夹取
//
// limit 夹取是安全的：客户端要 9999 行、拿到 200 行，语义上就是「最多这些」，
// 不会误解。offset 夹取则是**静默答错**：客户端要第 4001 页、服务端悄悄给
// 第 2001 页，200 + 数据，翻页的人以为自己在看第 4001 页。
// 这个仓库对「静默错误答案」的口径是明确的（见 queryInt 的注释）——
// 宁可 400 说清楚，也不给一个看起来可信的错误页。
//
// 校验必须在 handler 里、进 service / 连接池**之前**完成：
// 被拒请求不占用池连接，也就不会排队挤掉正常请求。
const maxQueryOffset = 25_000

// queryOffset 解析 offset 并施加上界；负数保持原样（服务层统一夹到 0，
// 见 handlers_admin_e2e_test.go 的 TestE2EListNegativeOffsetIsClamped）。
func queryOffset(c fiber.Ctx) (int, error) {
	v, err := queryInt(c, "offset", 0)
	if err != nil {
		return 0, err
	}
	if v > maxQueryOffset {
		return 0, fmt.Errorf("%w: 查询参数 offset=%d 超过上限 %d；深分页请改用 cursor（keyset）参数",
			service.ErrBadInput, v, maxQueryOffset)
	}
	return v, nil
}

// queryTime 解析可选的日期/时间查询参数（2026-10-31 新一轮第 14 轮）。
//
// 键不在 → nil（不过滤）。值支持两种格式：
//   - `YYYY-MM-DD`：**业务日**当天 00:00（Asia/Shanghai，后台日期选择器的
//     自然格式；运营选的是自然日，产品定义的「一天」就是业务日界）；
//   - RFC3339：精确到秒的时间点。
//
// 解析失败返回 ErrBadInput（与 queryInt 同一个 fail-loud 口径，
// 运营手滑打错格式看到的是 400 而不是「静默不过滤」）。
func queryTime(c fiber.Ctx, name string) (*time.Time, error) {
	if !c.RequestCtx().QueryArgs().Has(name) {
		return nil, nil
	}
	raw := strings.TrimSpace(c.Query(name))
	if raw == "" {
		return nil, nil
	}
	t, _, err := parseQueryTime(name, raw)
	if err != nil {
		return nil, err
	}
	return &t, nil
}

// parseQueryTime 解析单个时间值。dateOnly 表示输入形如 `YYYY-MM-DD`
// （此时 t 是业务时区当天 00:00），调用方据此决定左端/右端的语义。
func parseQueryTime(name, raw string) (t time.Time, dateOnly bool, err error) {
	if t, err := time.Parse("2006-01-02", raw); err == nil {
		y, m, d := t.Date()
		return time.Date(y, m, d, 0, 0, 0, 0, service.BusinessLocation()), true, nil
	}
	if t, err := time.Parse(time.RFC3339, raw); err == nil {
		return t, false, nil
	}
	return time.Time{}, false, fmt.Errorf("%w: 查询参数 %s=%q 不是合法日期（期望 YYYY-MM-DD 或 RFC3339）",
		service.ErrBadInput, name, raw)
}

// queryTimeEnd 解析范围右端。与 queryTime 的唯一区别：
// `YYYY-MM-DD` 解释为**业务时区的次日 00:00（不含）**。
//
// # 为什么右端必须 +1 天
//
// 服务层的日期条件一律是半开区间 `created_at < $to`（见 adminapi.go /
// stats.go 的各条 SQL）。若 `date_to=2026-11-02` 按当天 00:00 传入，
// 11-02 全天的数据都会被 `< 00:00` 排除 —— 运营在 UI 上明明选了
// 「到 11-02」，看到的是「11-02 没数据」。这不是少一两条，是**整天缺失**，
// 而且状态码是 200、响应形状完全正常，没有人会去查。
func queryTimeEnd(c fiber.Ctx, name string) (*time.Time, error) {
	if !c.RequestCtx().QueryArgs().Has(name) {
		return nil, nil
	}
	raw := strings.TrimSpace(c.Query(name))
	if raw == "" {
		return nil, nil
	}
	t, dateOnly, err := parseQueryTime(name, raw)
	if err != nil {
		return nil, err
	}
	if dateOnly {
		// 用 AddDate 而不是 Add(24h)：跨夏令时时「次日零点」不一定是 +24h。
		// Asia/Shanghai 自 1991 年起无夏令时，但业务时区是可配置的。
		t = t.AddDate(0, 0, 1)
	}
	return &t, nil
}

// queryTimeRange 成对解析时间范围（左闭右开），并拒绝反转/空范围。
//
// # 为什么反转要报错而不是返回空集
//
// `date_from=2026-11-05&date_to=2026-11-01` 在 SQL 里是
// `>= 11-05 AND < 11-01`，必然为空，且状态码 200。
// 运营看到「无数据」会得出「这段时间没有异常/没有订单」的结论，
// 而真实情况是两端选反了。与 keyword 拼错、user_id 打错同族：
// **输入无效却得到合法的空结果** 是本项目最反复修的一类缺陷。
//
// 右端用 queryTimeEnd：日期格式的 `date_to` 包含当天整天。
func queryTimeRange(c fiber.Ctx, fromName, toName string) (from, to *time.Time, err error) {
	from, err = queryTime(c, fromName)
	if err != nil {
		return nil, nil, err
	}
	to, err = queryTimeEnd(c, toName)
	if err != nil {
		return nil, nil, err
	}
	if from != nil && to != nil && !from.Before(*to) {
		return nil, nil, fmt.Errorf("%w: 时间范围为空：%s=%q 不早于 %s=%q 的右端（结果必然为空）",
			service.ErrBadInput, fromName, strings.TrimSpace(c.Query(fromName)),
			toName, strings.TrimSpace(c.Query(toName)))
	}
	return from, to, nil
}

// userIDFrom 读取中间件写入的 user_id。
func userIDFrom(c fiber.Ctx) int64 {
	v, ok := c.Locals("user_id").(int64)
	if !ok {
		return 0
	}
	return v
}

// CORS 允许后台与 H5 跨域访问。
//
// ⚠️ 「生产应收紧」这句注释在本轮（审计轮）之前一直是**只有注释、没有实现** ——
// 而注释是最容易让所有人以为已经做了的形态。
//
// 现在按 `Env` 分两种行为：
//
//   - dev：原样保留 `*`（H5 devServer 与后台 devServer 不同端口，必须放行）
//   - prod：**不设任何 CORS 响应头**（等价于只允许同源）。
//     配了 `CORS_ALLOW_ORIGINS` 就只放行那份白名单。
//
// # 为什么 prod 的默认值是「什么都不发」而不是「继续发 *」
//
// 本项目**不用 cookie 存凭证**（纯 `Authorization: Bearer`，全仓库零 cookie），
// 所以 `Access-Control-Allow-Origin: *` 本身**不构成**「带凭证的跨域读」——
// 攻击站点读不到别origin 的 localStorage，浏览器也不会在 `*` 下带 cookie。
//
// 这一点必须诚实说明，否则会把它误报成一个并不存在的严重漏洞：
// 真正的风险是「将来有人加了 cookie 登录」——那时 `*` 立刻变成
// 全站沦陷，且没有任何东西会提醒。所以 prod 的**默认**取安全的一侧，
// 需要跨域就显式配白名单：那是一个需要人做的决定，而不是默认值。
func cors(allow []string) fiber.Handler {
	allowSet := make(map[string]bool, len(allow))
	for _, o := range allow {
		if o = strings.TrimSpace(o); o != "" {
			allowSet[o] = true
		}
	}
	wildcard := len(allowSet) == 0 && len(allow) == 0 && devMode
	return func(c fiber.Ctx) error {
		origin := c.Get("Origin")
		switch {
		case wildcard:
			c.Set("Access-Control-Allow-Origin", "*")
		case origin != "" && allowSet[origin]:
			// 回显**具体来源**而不是 `*`：只有这样才谈得上带凭证，
			// 而本项目本来也不用 cookie，所以不必设 Allow-Credentials
			// （设了反而要求 `*` 失效，是无谓的收紧）。
			c.Set("Access-Control-Allow-Origin", origin)
			c.Set("Vary", "Origin")
		default:
			// 不在白名单：一条 CORS 头都不发。浏览器据此拒绝读取响应。
		}
		if origin != "" {
			c.Set("Access-Control-Allow-Methods", "GET,POST,PUT,DELETE,OPTIONS")
			c.Set("Access-Control-Allow-Headers", "Content-Type,Authorization,Idempotency-Key")
			// miniapp H5 在 /config 返回 304（无响应体）时只能靠 `Date` 头校准本地时钟
			// （estimateServerNowMs，用于判断护盾 shielded_until 是否仍生效）。
			// Date 不在 CORS safelisted response headers 之列，不显式暴露的话
			// 浏览器跨域读不到它，304 路径的时钟校准会静默失效。
			c.Set("Access-Control-Expose-Headers", "Date")
			c.Set("Access-Control-Max-Age", "600")
		}
		if c.Method() == fiber.MethodOptions {
			return c.SendStatus(fiber.StatusNoContent)
		}
		return c.Next()
	}
}

// securityHeaders 下发与内容无关的安全响应头。
//
// # 为什么必须有：后台可被点击劫持（clickjacking）
//
// `admin` 是运营后台，而它**所有写操作都是单次点击即生效**
// （发币 / 封号 / 改价 / 再生成全部 100 关），没有二次确认弹窗。
//
// 缺了 `X-Frame-Options` / `frame-ancestors` 时，攻击者可以：
//
//	evil.com 页面 → <iframe src="https://后台域名/#/admin/users">
//	            → 上面盖一层透明遮罩，把假按钮对齐到 iframe 内的真按钮
//
// 已登录运营只要点一下那个假按钮，请求就**真的**带上了他自己
// localStorage 里的 `Authorization` 头发出去 —— 跨域读不到 token
// 也不影响，**因为执行的是他自己页面里的代码**。
//
// 结果落进 `admin_audit_logs`，看起来与运营亲手点的完全一样。
//
// ⚠️ 这不是理论风险也不是「加个头更保险」：它是当前**唯一一条**
// 「不需要任何服务端漏洞、只要运营点一下就能在后台执行写操作」的路径。
//
// # 为什么 XSS 类头排在后面
//
// 本项目源码里**不存在任何 XSS sink**（已全量核查 `v-html` / `innerHTML` /
// `eval` / `new Function`，admin 与 miniapp 均为 0 命中），
// 所以 CSP 此刻**拦不住任何已知攻击**。写上它的理由是纵深防御：
// admin 令牌存在 localStorage（`admin/src/api/client.ts`），
// 将来任何一处 `v-html` 疏漏都会被 CSP 挡在「读不到 token」之前。
//
// 因此 CSP 只收 `default-src 'self'` 与 `frame-ancestors 'none'`，
// **不加** `unsafe-inline` / `unsafe-eval` —— 加了等于没加。
// ⚠️ `default-src 'self'` 会禁掉内联脚本与样式；admin 走 Vite 构建产物
// （外链 JS/CSS），H5 亦然，所以是安全的。若将来有内联脚本，
// 正确做法是加 nonce 而不是放宽 `unsafe-inline`。
func securityHeaders() fiber.Handler {
	return func(c fiber.Ctx) error {
		// 点击劫持：两个头都给，因为 `frame-ancestors` 只在 CSP2+ 生效，
		// 而 `X-Frame-Options` 是所有老浏览器的唯一手段。两者语义一致。
		c.Set("X-Frame-Options", "DENY")
		c.Set("Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'")
		// 禁止 MIME 嗅探：否则被当成 text/plain 的 JSON 可能被当脚本执行。
		c.Set("X-Content-Type-Options", "nosniff")
		// 不外泄完整 URL（里面可能带 user_id 之类的查询参数）。
		c.Set("Referrer-Policy", "no-referrer")
		// 关掉业务不需要的浏览器能力（保守白名单，全部置空）。
		c.Set("Permissions-Policy", "camera=(), microphone=(), geolocation=()")
		// 敏感响应不落任何缓存：API 响应里有个人信息与 Bearer 令牌。
		// 例外 /api/v1/config：它靠 ETag/304 省流量，设 no-store 反而废掉 304。
		if p := c.Path(); strings.HasPrefix(p, "/api/") && !strings.HasPrefix(p, "/api/v1/config") {
			c.Set("Cache-Control", "no-store")
		}
		// HSTS 只在生产（https）下发：dev 走 http，发了会让浏览器把 localhost 也升成 https。
		// 不带 includeSubDomains：本服务不拥有整个父域，避免锁死无关子域。
		if !devMode {
			c.Set("Strict-Transport-Security", "max-age=31536000")
		}
		// 不宣告框架版本（除 X-Powered-By 外，Go 标准库也会加 Server 头，
		// 这里覆盖成不暴露具体实现）。
		c.Set("X-Powered-By", "")
		c.Set("Server", "")
		return c.Next()
	}
}

// --- 速率限制 ---

// 限流参数。每一档都写明**为什么是这个量**，而不是随手取整。
//
// # 为什么必须有限流（本轮新增，此前全站零限制）
//
// 未认证的三条入口各自都是放大器：
//
//  1. `POST /api/v1/admin/login` —— **bcrypt cost 10**（`bcrypt.DefaultCost`）
//     单次比对约 50~100ms **纯 CPU**。无限制时，未认证攻击者只要打满并发，
//     就能让正常运营**完全登不进后台**，同时顺便无限次口令喷洒。
//     这是本项目里「最贵的一次未认证请求」。
//
//  2. `POST /api/v1/auth/guest` —— 无需任何凭证。空 `guest_token` 时
//     一次调用写 7 行（users + wallet + progress + offline + 2 装备 + 4 技能 +
//     3 槽位）。无限流 = 可批量造号把库撑爆，且没有任何东西在计数。
//
//  3. `POST /api/v1/redeem` —— 兑换码无失败次数限制，可在线爆破。
//
// # 为什么按 IP 而不是按用户
//
// 前三条里有两条发生在**还没有身份**的时候，只能按来源限。
// 已认证的高频写端点（结算 / 验真 / 挑战）另有按身份的限流，见
// `authRateLimit` 的说明。
//
// # 为什么限流量给得比「直觉上的严」宽松
//
// 小程序玩家大量走**运营商 NAT**，同一个出口 IP 后面可能有成百上千个真实用户。
// 把「每 IP 每分钟」卡到个位数会**误伤正常玩家**，而一个误伤整个运营商网段的
// 限流比不限流更糟 —— 它会变成一个谁都说不清为什么的故障。
//
// 所以分工是：**按 IP 的额度卡住「一台机器能打多猛」，
// 按身份的额度卡住「一个账号能打多猛」**。
const (
	// adminLoginLimit 是后台登录的每 IP 每分钟上限。
	//
	// 后台操作者数量在个位数，且 bcrypt 让每次尝试都很贵 ——
	// 5 次/分钟对正常人有极大余量，对喷洒器则是 7200 次/天的天花板。
	adminLoginLimit = 5

	// guestLoginLimit 是游客建号/恢复的每 IP 每分钟上限。
	//
	// 给得比登录宽松：同一 NAT 下可能有很多玩家在**冷启动**时
	// 同时打这个端点（App 启动即调用）。
	guestLoginLimit = 60

	// refreshLimit 是刷新令牌的每 IP 每分钟上限。
	//
	// 一次冷启动用一次，偶发 401 重试再一两次。60 给足了余量。
	refreshLimit = 60

	// playerLoginLimit 是玩家账号登录的每 IP 每分钟上限。
	//
	// # 为什么不是游客建号那样宽松
	//
	// 两个原因叠在一起：
	//
	//  1. 它做 bcrypt（cost 10，单次 50~100ms **纯 CPU**）——
	//     和后台登录一样贵，是未认证请求里最贵的一档。
	//  2. ⚠️ **测试环境的共享账号口令与运营超管相同**，
	//     所以这个端点同时是**超管口令的爆破面**。
	//     给 60 次/分钟等于给爆破器 4 倍于后台登录的额度。
	//
	// # 为什么不是后台那样严（5）
	//
	// 共享测试账号是**整个测试组**在用，同一出口 IP 下可能同时有十几个人
	// 在登录（NAT 场景）。5 次/分钟会误伤正常测试 ——
	// 一个把正常人挡在门外的限额，比没有限额更难排查。
	//
	// 10 次/分钟：正常人（一次冷启动一次登录）余量极大，
	// 爆破器每天 14400 次上限，且 bcrypt 让每次都很贵。
	playerLoginLimit = 10

	// redeemLimit 是兑换码兑换的每 IP 每分钟上限。
	//
	// 正常玩家一天兑一两个码；5 次/分钟既拦得住爆破
	// （7200 次/天对短兑换码仍不够暴力）又不影响误操作重试。
	redeemLimit = 5
)

// perIPLimiter 返回一个「每 IP 每分钟 N 次」的限流中间件。
//
// ⚠️ **进程内计数**：多副本部署时实际额度是 N × 副本数。
// 本项目当前是单实例部署（`cmd/api` 监听 :8080，无水平扩展），
// 所以这是准确的；将来上多副本时必须换成 Redis 之类的共享计数器，
// 否则限流形同虚设。这一点写在这里而不是等出事时再想起来。
func perIPLimiter(name string, limitPerMinute int) fiber.Handler {
	return limiter.New(limiter.Config{
		Max:        scaleLimit(limitPerMinute),
		Expiration: time.Minute,
		KeyGenerator: func(c fiber.Ctx) string {
			return name + ":" + c.IP()
		},
		LimitReached: func(c fiber.Ctx) error {
			return httperr.New(fiber.StatusTooManyRequests, httperr.CodeRateLimited,
				"请求过于频繁，请稍后再试")
		},
	})
}

// authRateLimit 按**已认证身份**限流，覆盖「一个账号能打多猛」。
//
// 与 `perIPLimiter` 的分工：IP 额度挡住单点爆发，身份额度挡住
// 「注册 1000 个号、每个号慢慢打」的绕行 —— 那是对付 IP 限流最直接的手段。
//
// 它挂在 `requireUser` **之后**，所以 `c.Locals("user_id")` 已经有值；
// 限流键用 `user_id` 而不是 token —— 否则换发新令牌即可重置计数。
//
// 判据是**写放大**：每次调用都落库、且没有幂等键挡住重复的端点才限流。
// 查询类端点不放大存储，不在此列。最初只覆盖下面三条，后续按同一判据
// 扩到其它写端点（R52 补齐 `economyWriteLimit` 注释里列出、但实现漏掉的经济写路由）。
//
//   - `/battle/verify`：实测同一场战报重复 200 次就写 200 行
//     （`replay_verifications` 上既无唯一约束也无去重）。
//   - `/battle/settle`：每次一张 `battle_records`。
//   - `/redeem`：已由 IP 额度覆盖，但同一个账号在 NAT 后换 IP 也该被限。
const (
	settleLimit   = 60
	verifyLimit   = 20
	perUserRedeem = 20

	// battleTokenLimit 是开战铸造 token 的每用户每分钟上限。
	//
	// 每次 `POST /battle/token` 都**插一行 battle_tokens + 一行钱包流水**
	//（见 service.StartBattle 的事务）。体力会随时间回复，所以「反复开战
	// 不结算」能在体力允许的范围内无限造 token 行 —— 这是**写放大**面。
	// 正常玩家一分钟打不了几关（还得真的打完），120 给足余量；
	// 对刷量脚本则是硬顶。按用户而非 IP：开战在登录态，且同一 NAT 下
	// 多个真实玩家不该互相挤占（见 perIPLimiter 的 NAT 说明）。
	battleTokenLimit = 120

	// economyWriteLimit 是「花自己资源」的写端点每用户每分钟上限：
	// 买 / 领 / 签 / 洗 / 升 / 熔 / 分配 / 重铸 / 挑战 / 放弃 / 存配装。
	//
	// 这些端点花的是**玩家自己的**钱或道具，经济上无法靠刷量获利
	//（不可能花超过自己拥有的），所以限流防的不是套利，而是**写放大**：
	// 每个动作都落库，无限制时一个账号能把库写爆（自我 DoS）并拖慢全站。
	// 60/分钟对任何真实操作都绰绰有余；NAT 安全，因为按 user_id 计。
	economyWriteLimit = 60

	// passwordChangeLimit 是改密码的每用户每分钟上限。
	//
	// 改密码是口令爆破面：拿到 access token 后攻击者可以对着旧密码无限试。
	// 正常玩家一天改不了一次，10 次/分钟足够宽，同时把暴力试探压住。
	// 按 user_id 计（authRateLimit），NAT 下多个真实玩家互不挤占。
	passwordChangeLimit = 10

	// accountUpgradeLimit 是「游客转正」的每用户每分钟上限。
	//
	// 转正是注册面：脚本可以批量占用户名 / 枚举「哪个用户名已被占用」。
	// 正常玩家一生只转正一次，10 次/分钟足够宽，同时把脚本批量注册压住。
	// 按 user_id 计（authRateLimit），NAT 下多个真实玩家互不挤占。
	accountUpgradeLimit = 10

	// nicknameChangeLimit 是改昵称的每用户每分钟上限。
	//
	// 昵称会进排行榜 / 战报 / 防线 / 后台列表等所有列表响应，频繁改名
	// 可用来刷存在感或干扰后台审计。正常玩家一天改不了一次，
	// 10 次/分钟足够宽。按 user_id 计（authRateLimit），NAT 安全。
	nicknameChangeLimit = 10
)

// 全局层限流阈值（R72）。
//
// # 为什么还需要一层：per-IP / per-user 都拦不住「分布式」
//
// R52 的两层（按 IP、按身份）只挡单源。实测改前行为（单 IP 单账号连打）：
// 登录 401×10+429×190、游客建号 200×60+429×140、兑换 400×5+429×195、
// 结算 200×60+429×10 —— 单源确实都已被节流。
// 但 **3 个账号各打 40 次结算（各自低于单用户额度 60）= 120 次全部 200、
// 0 次 429**（7.3s 内全部落库，≈980 次/分）。换成 100 个号就是 6000 次/分的
// 结算写 —— 没有任何一层拦它。这一层就是补这个缺口。
//
// # 阈值依据（不是拍数字）
//
// 本库无真实在线基线（users=9581 多为测试数据，battle_records 无有机流量），
// 所以阈值按「物理上限 × 单实例成功规模」取，并写明复核条件：
//
//   - 结算 1200/分：一场战斗最短约 30s，正常玩家 ≤2 次/分；
//     1200/分 = 600 名玩家**同时**结算的物理上限，超出即非正常流量。
//   - 账号登录 600/分：bcrypt cost 10 单次 50~100ms 纯 CPU，600/分 ≈ 占满
//     0.5~1 核；且 9581 注册用户即便全部每天登一次，均值也只有 ~7 次/分。
//   - 游客/微信建号 1200/分：每次建号写 7 行，1200/分 ≈ 173 万号/天，
//     远超自然增长（本库 24h 峰值 1529，且多为测试灌入）；
//     给宽是因为 App 冷启动会在打开高峰同时发生。
//   - 兑换 120/分：正常玩家一天兑 1~2 个码；千级 DAU 同时兑均值也远
//     低于 120/分。per-IP 5 与 per-user 20 已存在，这层防多 IP 多账号批兑。
//
// 复核条件：DAU 起来后，用 battle_records / users 的分钟级峰值复核这些值。
//
// # 为什么用 var 而不是 const
//
// e2e 需要在装配路由前把它们改小（例如 3），才能用个位数请求证明
// 「全局层真的会拦」；生产代码只读不写。
//
// ⚠️ **进程内计数**：多副本部署时实际全局限额 = N × 这里的值。
// 本项目当前是单实例部署（`cmd/api` 单进程监听 :8080），所以是准确的；
// 上多副本时必须换成 Redis 之类的共享计数器，否则全局层被放大 N 倍。
var (
	globalAuthLoginLimit = 600
	globalAuthGuestLimit = 1200
	globalRedeemLimit    = 120
	globalSettleLimit    = 1200
)

// rateLimitScale 按 RATE_LIMIT_SCALE 缩放全部限流阈值（R82）。
//
// 默认 1.0；由 `cmd/api` 启动时 `SetRateLimitScale(cfg.RateLimitScale)`
// 写入一次，之后只读（与 R72 的 var 阈值「生产代码只读不写」同一约定；
// 路由装配发生在启动期，limiter 构造时取值即可，无需原子类型）。
var rateLimitScale = 1.0

// SetRateLimitScale 设置限流阈值缩放系数；合法范围 [0.01, 100000]，
// 越界/非正回退 1.0 —— 这个 env 不是「关闭限流」的后门（config 注释同理；
// 上限取大的理由见 config.RateLimitScale：压测单 IP 闭环 QPS 可达数千）。
func SetRateLimitScale(f float64) {
	if f < 0.01 || f > 100000 {
		f = 1.0
	}
	rateLimitScale = f
}

// scaleLimit 应用缩放；下限 1（缩放不能把端点封死成 0 次）。
func scaleLimit(limitPerMinute int) int {
	n := int(float64(limitPerMinute) * rateLimitScale)
	if n < 1 {
		return 1
	}
	return n
}

// globalLimiter 返回「全端点每分钟 N 次」的限流中间件（所有 IP、所有账号
// 共享一个桶）。
//
// ⚠️ 挂载顺序：必须排在 perIPLimiter / authRateLimit **之后**。
// 窄层先拦单源，全局层只统计通过了窄层的请求 —— 否则一个滥用 IP
// 会把全站共享预算吃完，把单点故障变成全站故障。
func globalLimiter(name string, limitPerMinute int) fiber.Handler {
	return limiter.New(limiter.Config{
		Max:        scaleLimit(limitPerMinute),
		Expiration: time.Minute,
		KeyGenerator: func(c fiber.Ctx) string {
			return name
		},
		LimitReached: func(c fiber.Ctx) error {
			return httperr.New(fiber.StatusTooManyRequests, httperr.CodeRateLimited,
				"服务繁忙，请稍后再试")
		},
	})
}

// authRateLimit 返回按登录身份计数的限流中间件。
func authRateLimit(name string, limitPerMinute int) fiber.Handler {
	return limiter.New(limiter.Config{
		Max:        scaleLimit(limitPerMinute),
		Expiration: time.Minute,
		KeyGenerator: func(c fiber.Ctx) string {
			return fmt.Sprintf("%s:user%d", name, userIDFrom(c))
		},
		LimitReached: func(c fiber.Ctx) error {
			return httperr.New(fiber.StatusTooManyRequests, httperr.CodeRateLimited,
				"操作过于频繁，请稍后再试")
		},
	})
}
