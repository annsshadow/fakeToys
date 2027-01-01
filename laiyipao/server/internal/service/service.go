// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// Package service 承载业务编排：事务边界、跨表一致性、权限校验。
// 纯计算规则一律下沉到 domain，这里只处理 IO 与编排。
package service

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"hash/fnv"
	"math"
	"os"
	"slices"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/laiyipao/server/internal/auth"
	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/store"
)

// mustMarshalJSON 序列化一个「结构上不可能失败」的值。
//
// GameConfig 全是 string/number/bool/数组/map，json.Marshal 不可失败。
// 这里仍然 panic 而不是忽略错误：哈希的输入若是悄悄的空字节串，
// 所有配置都会算出同一个 version，缓存判断从此失效 —— 而那种失效
// **不报任何错**。宁可崩在第一次请求，也不要静默给出错误答案。
func mustMarshalJSON(v any) []byte {
	b, err := json.Marshal(v)
	if err != nil {
		panic(fmt.Sprintf("service: 静态配置不可序列化（哈希输入无效）: %v", err))
	}
	return b
}

// businessLocation 是**业务日界**（「今天」）的时区对象（R92）。
//
// 唯一来源是 config.BusinessTimeZone；这里只负责把它加载成 *time.Location。
//
// ⚠️ 为什么不能直接用 `time.Local`：`time.Local` 由**进程环境**决定
// （容器里 TZ 未设时通常是 UTC）。于是同一份代码在开发机（+08:00）与
// 生产容器（UTC）上，「今天」差 8 小时 —— 北京时间 00:00–08:00 这 8 小时里，
// 玩家可以在同一个自然日签到两次、买两轮每日限购、刷两轮防御挑战。
//
// 日期计算一旦带上宿主机时区，正确性就取决于部署环境，而不是代码。
var businessLocation = loadBusinessLocation()

// BusinessLocation 返回业务日界时区（唯一来源见 businessLocation）。
//
// 供需要把「自然日」解释成时间点的上层复用（如 httpapi 的日期查询参数）：
// 后台运营选的 2026-11-02 是业务日，不是 UTC 日。
func BusinessLocation() *time.Location { return businessLocation }

// businessDayWindow 返回 [今天-days 的业务日零点, 明日业务日零点)。
//
// 「近 N 天」窗口必须与签到、任务、看板共用同一个业务日界（见 businessLocation）：
// 按 UTC 截断会让窗口在北京时间 08:00 才翻页，日桶也会把凌晨的战报算到前一天。
func businessDayWindow(now time.Time, days int) (time.Time, time.Time) {
	lt := now.In(businessLocation)
	midnight := time.Date(lt.Year(), lt.Month(), lt.Day(), 0, 0, 0, 0, businessLocation)
	return midnight.AddDate(0, 0, -days), midnight.AddDate(0, 0, 1)
}

// businessWindowLabels 返回对外展示的窗口起止日期（含今天）。
func businessWindowLabels(now time.Time, days int) (string, string) {
	u := now.In(businessLocation)
	return u.AddDate(0, 0, -days).Format("2006-01-02"), u.Format("2006-01-02")
}

func loadBusinessLocation() *time.Location {
	loc, err := time.LoadLocation(config.BusinessTimeZone)
	if err != nil {
		// 镜像里缺 tzdata 时 LoadLocation 会失败。不能静默回退到 time.Local
		// （那正是本轮要消灭的「随部署漂移」），退回**固定 +08:00**：
		// Asia/Shanghai 自 1991 年起无夏令时，固定偏移与真实规则一致。
		fmt.Fprintf(os.Stderr,
			"[service] 加载业务时区 %q 失败（%v），回退固定 +08:00 —— 请确认镜像带 tzdata\n",
			config.BusinessTimeZone, err)
		return time.FixedZone("CST", 8*60*60)
	}
	return loc
}

// Errors 是服务层返回给上层的语义化错误。
var (
	ErrNotFound     = errors.New("资源不存在")
	ErrUnauthorized = errors.New("未认证或令牌已失效")
	ErrForbidden    = errors.New("无权访问")
	ErrBadInput     = errors.New("输入非法")
	// ErrExportTooLarge 表示导出结果超过单次上限。
	// 与 ErrBadInput 分开：这是「筛选范围太宽」而不是「参数写错」，
	// 客户端要提示运营缩小范围，HTTP 语义也不同（413 vs 400）。
	ErrExportTooLarge = errors.New("导出结果超过上限")
)

// Service 聚合全部依赖。
type Service struct {
	DB  *store.DB
	JWT *auth.Signer

	// cfg 是**配置快照**（原子指针，2026-10-29）。
	//
	// 此前是值字段 `Cfg config.Config`，`New` 时拷贝一份就再也不变 ——
	// 于是 `DASHBOARD_CACHE_TTL` / `LEADERBOARD_CACHE_TTL` / 结算重算模式
	// 这些「运维想改但不想重启」的旋钮，只能靠重启整进程生效。
	//
	// 改成原子指针后，`ReloadConfig` 可以整体换掉快照，而读方永远拿到一份
	// **完整**的配置（不会读到换到一半的字段）。与 `gate` 同一个理由与形状。
	//
	// ⚠️ 读配置一律走 `Cfg()` 取快照后**在同一次调用内复用**：不要写
	// `if s.Cfg().A > 0 { ... s.Cfg().A ... }` —— 两次 Load 之间可能发生重载。
	cfg atomic.Pointer[config.Config]

	// pool 是 *store.Pool（R90 起，Acquire 有 DB_ACQUIRE_TIMEOUT 上限）。
	// 方法签名与 *pgxpool.Pool 一致；R83 的 AST 守卫按方法名匹配不受影响。
	pool *store.Pool

	// gate 是结算重算闸门（R1）。
	//
	// 由 initRecomputeGate 在 New 里回填，而不是直接内联构造 ——
	// 因为它的不符率回调要查库，而 s 在构造过程中还不存在。
	// gate 是**原子指针**（2026-10-21）。
	//
	// ⚠️ 此前它是普通字段，而 `PUT /admin/recomputes/mode` 会在**运行时**换它
	// —— 结算热路径同时在读它。裸指针的读写是数据竞争
	// （`go test -race` 能抓到）。
	//
	// 用 `atomic.Pointer` 的原因：换档是「整体换掉一个不可变对象」，
	// 读方**永远拿到一个完整的 gate**（不会出现「读到一半换掉的」）。
	gate atomic.Pointer[RecomputeGate]

	// 整局重算的分支计数（见 recompute_engine.go）。
	//
	// ⚠️ 为什么需要它们：台账 settle_recomputes **只记不符**，
	// 于是「校验正常工作，100% 通过」与「校验根本没跑」在台账上
	// 都是 0 行，两者无法区分 —— 而后者是灾难性的静默失败。
	// 这几个计数器提供「跑到了多少局」这个独立读数。
	//
	// 用 atomic 而不是普通 int64：SettleBattle 在并发请求里跑，
	// 读数在管理端接口里，两者并发。
	recomputeVerified  int64
	recomputeMismatch  int64
	recomputeCannotRun int64
	recomputeSkipped   int64

	// settleAgg 是结算分段耗时的进程内聚合（R80，见 settle_timing.go）。
	settleAgg *settleAgg

	// 进程内缓存（2026-10-23）。语义与取舍见 `ttlcache.go` 与 config 的同名字段。
	//
	// ⚠️ 它们**按 Service 实例隔离**：每个 `New` 出来的服务各自一份。
	// 这不是疏忽 —— 测试里每个用例新建一个 Service，于是「改完数据再读」
	// 天然读到新值；而线上只有一个实例，缓存才真正生效。
	// 若哪天改成全局单例，`dashboard_funnel_test` 那类「造数据→读看板」
	// 的用例会开始读到上一个用例的快照。
	dashboardCache ttlCache[Dashboard]
	// leaderboardCache 按 kind 分键。三个键在 New 里一次建好，
	// 之后**只读这个 map**（不再增删），所以不需要外层锁。
	leaderboardCache map[string]*ttlCache[[]LeaderboardEntry]
	// signInCalendarCache 是签到日历预览的缓存（2026-10-30 实质优化第 17 轮）。
	// 日历是 seeder 写入的静态配置，TTL 见 config.SignInCalendarCacheTTL。
	signInCalendarCache ttlCache[[]SignInCalendarDay]
	// announcementsCache 是公告列表的缓存（2026-10-31 实质优化第 22 轮）。
	// 公告是公开端点、变化频率极低，TTL 见 config.AnnouncementsCacheTTL。
	announcementsCache ttlCache[[]AnnouncementView]
	// shopCache 是商城商品列表**静态部分**的缓存（2026-10-31 新一轮第 6 轮）。
	// 商品本身是 seeder 配置（低频运营修改），TTL 见 config.ShopCacheTTL；
	// 玩家「今日已购次数」是 per-user 数据，不缓存。
	shopCache ttlCache[[]shopItem]
	// tasksCache 是任务配置**静态部分**的缓存（2026-10-31 新一轮第 8 轮）。
	// tasks 是 seeder 纯静态配置（无后台修改入口），TTL 见 config.TasksCacheTTL；
	// 玩家当日进度是 per-user 数据，不缓存。
	tasksCache ttlCache[[]taskConfig]
	// seasonCache 是启用赛季的缓存（t369）。赛季表极小、变更由后台触发，
	// TTL 复用 TasksCacheTTL；后台改赛季时 flush。切片是只读共享值（无 map）。
	seasonCache ttlCache[[]Season]
	// economyCache 是后台经济流水页的缓存（2026-10-31 新一轮第 28 轮）。
	// wallet_flows 是增长最快的表，TTL 见 config.EconomyCacheTTL。
	economyCache ttlCache[AdminEconomyResp]
	// adminUsersCountCache 是后台玩家列表 total 的按键缓存（R61）。
	// 只缓存计数、不缓存列表：列表本身 0.14ms，缓存它反而引入分页一致性问题。
	adminUsersCountCache adminUsersCountCache
	// configJSON 是 /config 序列化字节的缓存（第 11 轮）：
	// 在 server_time 值处切开的 prefix/suffix，见 ConfigJSON。
	configJSON configJSONCache
	// configMemo 按关卡快照代次记忆化 /config 的内容版本与关卡摘要：
	// 代次不变时不再对 167KB 配置重新 marshal + SHA-256。
	configMemo gameConfigMemo
	// levelAuthority 是 D1（2026-12-15 产品拍板 (a) 表权威）的玩家关卡缓存：
	// 关卡内容来自 levels / level_waves 表，派生字段沿用生成器。
	levelAuthority *levelAuthorityCache

	// shareEvents 是 t386 分享码生成/解析的确定性埋点（进程内计数）。
	//
	// 既有 C13 埋点白名单（domain.TelemetryEvents）被 TestTelemetryAllowlist
	// 逐名锁定 10 项，加 share_ 事件会破坏 C13 契约，故不写 client_events，
	// 只在进程内记事件（不引入新表）。生产要持久化时另开任务扩展埋点白名单。
	shareEventsMu sync.Mutex
	// #449：固定容量环形缓冲。埋点只是进程内诊断数据，不能随流量无界增长；
	// 满了覆盖最旧事件，`ShareEvents()` 返回副本时按时间顺序展开。
	shareEvents      []ShareEvent
	shareEventsStart int
	shareEventsCount int
}

// shareEventCapacity 是进程内分享埋点的历史上限（保留最近 N 条）。
const shareEventCapacity = 256

// leaderboardCacheKinds 是与 `leaderboardKinds` 同步的三个榜。
//
// 这里单独列一份是因为 `leaderboardKinds` 在 httpapi 包（校验用），
// 而缓存初始化发生在 service 包。两处都由
// `TestLeaderboardCacheCoversEveryKind` 对齐。
var leaderboardCacheKinds = []string{"power", "stage", "efficiency"}

// LeaderboardCacheKinds 返回缓存覆盖的榜名（副本）。
//
// 导出它是为了让 `httpapi` 的校验名单（`leaderboardKinds`）能与之对拍：
// 两处各自硬编码三个字符串，**加第四个榜时只改一处**，另一处不会报错 ——
// 症状是新榜没有缓存（性能问题），或者能查但路由拒绝（功能问题）。
// 判据见 `TestEveryLeaderboardKindHasCache`。
func LeaderboardCacheKinds() []string {
	out := make([]string, len(leaderboardCacheKinds))
	copy(out, leaderboardCacheKinds)
	return out
}

// New 构造服务。
func New(db *store.DB, cfg config.Config) *Service {
	s := &Service{
		DB:        db,
		JWT:       auth.NewSigner(cfg.JWTSecret, cfg.AccessTTL),
		pool:      db.Pool,
		settleAgg: newSettleAgg(),
	}
	s.levelAuthority = newLevelAuthorityCache(&dbLevelTableSource{pool: s.pool})
	s.cfg.Store(&cfg)
	s.leaderboardCache = make(map[string]*ttlCache[[]LeaderboardEntry], len(leaderboardCacheKinds))
	for _, kind := range leaderboardCacheKinds {
		s.leaderboardCache[kind] = &ttlCache[[]LeaderboardEntry]{}
	}
	s.initRecomputeGate()
	return s
}

// Cfg 返回当前配置快照。
//
// 热加载会整体替换这个指针，所以调用方应**取一次、用完**：在一次判断/计算里
// 反复 `s.Cfg().X` 会读到两个不同代际的配置。
//
// 返回指针（而非值拷贝）是为了让测试能就地改单个字段
// （`ts.Cfg().SettleRecomputeMode = ...`）——这是既有测试的写法。
func (s *Service) Cfg() *config.Config {
	if c := s.cfg.Load(); c != nil {
		return c
	}
	// 零值 `&Service{}`（测试里只调不碰库的方法，如 `LoadGameConfig`）没有快照。
	// 这里装一份**该实例专属**的零值配置，而不是返回共享包变量：
	//   - 返回共享变量会让某个用例的 `Cfg().X = ...` 泄漏到别的用例；
	//   - CAS 保证并发下只装一份，且所有读方拿到同一个指针。
	// 生产路径上 `New` 必装快照，走不到这里。
	var zero config.Config
	s.cfg.CompareAndSwap(nil, &zero)
	return s.cfg.Load()
}

// ReloadConfig 原子替换配置快照（SIGHUP 热加载入口）。
//
// # 生效范围
//
// 只影响**每次请求现读**的旋钮：`DASHBOARD_CACHE_TTL`、
// `LEADERBOARD_CACHE_TTL`、`ADMIN_USERS_COUNT_CACHE_TTL`、结算重算模式、
// 微信端点/凭据等。
//
// # 不生效（改完仍需重启）
//
// 构造期固化的东西：数据库连接池大小与生命周期、`JWT` 签名器（密钥与
// 令牌有效期）、监听地址、路由级限流桶（在 `NewRouter` 时装配）。
// 这些若也做热加载，等于在运行中替换连接池/中间件链，收益远小于风险。
func (s *Service) ReloadConfig(cfg config.Config) {
	prev := s.cfg.Load()
	s.cfg.Store(&cfg)
	// 配置文件里**显式改了这一档**才重建 gate。
	//
	// 运行期切档的唯一真相是 gate（`PUT /admin/recomputes/mode` 只换 gate、
	// 不回写文件）。若每次重载都无条件按文件重建，一次「只改了 TTL」的
	// SIGHUP 就会把运维刚切过的档悄悄抹回去 —— 那是比不支持热加载更糟的
	// 形状：它看起来生效了，实际是被覆盖了。
	if prev == nil || prev.SettleRecomputeMode != cfg.SettleRecomputeMode {
		s.initRecomputeGateWith(cfg.SettleRecomputeMode)
	}
}

// FlushStatsCache 立刻失效看板与榜单缓存。
//
// ⚠️ **生产代码里没有调用方**，这一点必须说清（不要以为它接了运维按钮）：
//   - 榜单缓存由 `SettleBattle` 在结算成功后自动 flush（见那里的注释）；
//   - 看板缓存**故意不随写操作失效** —— 30 秒正是它存在的理由，
//     而结算在活跃期几秒一次，flush 它等于把缓存取消掉；
//   - 运维想让看板立刻刷新，手段是把 `DASHBOARD_CACHE_TTL` 设成 `0` 重启
//     （不需要发版），或等 30 秒。
//
// 保留它的唯一用途是**测试**（「造数据 → 读看板」需要新值）。
// 不做成 HTTP 端点是有意的：一个没人点的「刷新」按钮比没有更糟 ——
// 它会让运营以为看板是实时的。
func (s *Service) FlushStatsCache() {
	s.dashboardCache.flush()
	s.flushLeaderboards()
}

// flushLeaderboards 只失效榜单缓存。
//
// 与 `FlushStatsCache` 拆开是因为两者的**触发频率差两个数量级**：
// 结算（几秒一次）只该动榜单；看板（30 秒窗口）不该被结算打断。
//
// 榜上人数不再是缓存值（R131 起由直方图小表精确求和），这里只失效榜单本身。
func (s *Service) flushLeaderboards() {
	for _, c := range s.leaderboardCache {
		c.flush()
	}
}

// CacheStats 是进程内缓存的命中/未命中快照（getOrLoad 口径）。
type CacheStats struct {
	DashboardHits, DashboardMisses           int64
	LeaderboardHits, LeaderboardMisses       int64
	SignInCalendarHits, SignInCalendarMisses int64
	AnnouncementsHits, AnnouncementsMisses   int64
}

// CacheStats 汇总看板、榜单、签到日历与公告缓存的命中/未命中计数，
// 供 /metrics 观测。
//
// 为什么值得暴露：缓存命中率是这些缓存**唯一**的健康信号 ——
// 命中率骤降意味着 TTL 被设太小或击穿没被单飞兜住，而这两者都不会报错，
// 只是变慢。没有它，线上只能看到「看板接口偶发变慢」这种说不清的现象。
func (s *Service) CacheStats() CacheStats {
	var st CacheStats
	st.DashboardHits, st.DashboardMisses = s.dashboardCache.Stats()
	for _, c := range s.leaderboardCache {
		h, m := c.Stats()
		st.LeaderboardHits += h
		st.LeaderboardMisses += m
	}
	st.SignInCalendarHits, st.SignInCalendarMisses = s.signInCalendarCache.Stats()
	st.AnnouncementsHits, st.AnnouncementsMisses = s.announcementsCache.Stats()
	return st
}

// PoolStats 是数据库连接池的瞬时快照，供 /metrics 观测（R50）。
//
// # 为什么值得暴露
//
// 连接池耗尽不会报错：调用方只是**排队变慢**，最终撞上 `DB_STATEMENT_TIMEOUT`
// 或请求超时。线上表现是「偶发 500 / 全部接口变慢」，而根因（池被几个
// 大导出或慢查询占满）在日志里看不出来。`acquired / max` 是最直接的信号：
// 接近 1 就说明请求已经在等连接，不是数据库慢。
type PoolStats struct {
	TotalConns        int32
	IdleConns         int32
	AcquiredConns     int32
	ConstructingConns int32
	MaxConns          int32
}

// PoolStats 返回连接池快照。
func (s *Service) PoolStats() PoolStats {
	st := s.pool.Stat()
	return PoolStats{
		TotalConns:        st.TotalConns(),
		IdleConns:         st.IdleConns(),
		AcquiredConns:     st.AcquiredConns(),
		ConstructingConns: st.ConstructingConns(),
		MaxConns:          st.MaxConns(),
	}
}

// --- 账号 ---

// User 是玩家公开信息。
type User struct {
	ID        int64     `json:"id"`
	Nickname  string    `json:"nickname"`
	AvatarURL string    `json:"avatar_url"`
	IsGuest   bool      `json:"is_guest"`
	Status    int       `json:"status"`
	CreatedAt time.Time `json:"created_at"`
	// 2026-10-31（实质优化第 34 轮）：最后登录时间，/me 展示用。
	LastLoginAt time.Time `json:"last_login_at"`
}

// TokenPair 是一次签发结果。
type TokenPair struct {
	AccessToken  string    `json:"access_token"`
	RefreshToken string    `json:"refresh_token"`
	ExpiresAt    time.Time `json:"expires_at"`
	User         User      `json:"user"`
	// GuestToken 只在游客登录路径带回当前有效的游客凭证（R38）。
	//
	// 为什么必须回：登出会把 `users.guest_token` 轮换成新串，而新串只能
	// 通过响应交给客户端。响应丢失时客户端手里只剩旧的、服务端已作废的
	// 那一枚；冷启动再用它登录会被当成「未知凭证」造出一个新号。
	// 客户端在**每次**游客登录时保存这一枚，才能在宽限期内把账号找回来。
	//
	// `omitempty`：账号口令与微信登录不涉及游客凭证，响应形状保持不变。
	GuestToken string `json:"guest_token,omitempty"`
}

// GuestLogin 以设备凭证建立/恢复游客账号。
//
// 游客凭证是客户端持久化的随机串，服务端不绑定任何个人信息 ——
// 这样在没有 AppID 的情况下也能完整体验，且天然满足最小化收集原则。
// MaxNicknameLen 玩家昵称长度上限。
//
// # 为什么必须有一条上界
//
// `users.nickname` 是 TEXT（见 `00001_core.sql`），而请求体上限是
// `BodyLimit = 1MB` —— 也就是说**单个注册请求就能写入接近 1MB 的昵称**，
// 且没有任何东西在看。
//
// 它的后果不需要恶意触发：
//
//  1. 昵称会进**所有列表响应**：排行榜（`LeaderboardEntry.Nickname`）、
//     后台用户列表、战报、防线候选。一个 1MB 的昵称会让每一次
//     这些查询都多传 1MB —— 而坏数据一旦落库就永远在那儿。
//  2. 它是**玩家可控**字段，客户端改一行 JSON 就能写。
//
// 取 64 与 `MaxDefenseNameLen`（32）/ `MaxChallengeReplayHashLen`（64）
// 同一量级：微信昵称上限是 32 个字符，64 已是两倍余量。
// 只拒绝「传一段文章」，不拒绝任何真实昵称。
const MaxNicknameLen = 64

// MaxGuestTokenLen 游客凭证长度上限（R56）。
//
// # 为什么必须有一条上界
//
// `users.guest_token` / `guest_token_aliases.token` 都是 **TEXT 且带唯一索引**，
// 而请求体上限是 1MB。探针实测（R56）：
//   - 10,000 字符的 guest_token → **200，原样落库**；
//   - 2MB 的 guest_token → Postgres `SQLSTATE 54000`
//     （`index row requires 24024 bytes, maximum size is 8191`）→ 500。
//
// 也就是说，客户端只要把 JSON 里的一枚字符串改长，就能：
//  1. 往两处唯一索引里塞超长键值（页分裂/索引膨胀，且永久留存）；
//  2. 超过 btree 行宽阈值后稳定拿到 500（不是 400），客户端不知道是自己传错了。
//
// 服务端自己签发的凭证是 `g_` + 24 字节随机数的 hex = 50 字符
// （见 `auth.NewGuestToken`），128 已是 2.5 倍余量，足以容纳客户端历史凭证，
// 同时远低于索引行宽阈值。
const MaxGuestTokenLen = 128

// guestTokenAliasGrace 是「登出轮换后的旧游客凭证仍能找回原账号」的宽限期
// （R38 / B2）。
//
// 登出会把 guest_token 轮换成新串，而新串只能通过响应交给客户端。
// 响应丢失（请求已提交、网络断开）时客户端只剩已作废的旧串，
// 冷启动会被当成未知凭证、造出一个空号 —— 玩家眼里就是进度全丢。
//
// 15 分钟覆盖「重试 / 关闭后立刻重开」的正常恢复路径；更长的窗口会让
// 被盗凭证在玩家登出后仍可用，与「登出立刻切断长期凭证」的意图相冲突。
// 表结构与取舍见 migrations/00024_guest_token_alias.sql。
const guestTokenAliasGrace = 15 * time.Minute

func (s *Service) GuestLogin(ctx context.Context, guestToken, nickname string) (TokenPair, error) {
	if strings.TrimSpace(guestToken) == "" {
		var err error
		guestToken, err = auth.NewGuestToken()
		if err != nil {
			return TokenPair{}, err
		}
	}
	// 校验必须发生在**任何查询/写入之前**：超长凭证一旦进到
	// `guest_token_aliases.token` 的等值查询或 users 的 upsert，
	// 就会以 SQLSTATE 54000 的形式冒成 500（见 MaxGuestTokenLen 的探针记录）。
	if len(guestToken) > MaxGuestTokenLen {
		return TokenPair{}, fmt.Errorf("%w: 游客凭证超过 %d 字符（收到 %d 字符）",
			ErrBadInput, MaxGuestTokenLen, len(guestToken))
	}
	if nickname == "" {
		nickname = "玩家" + fmt.Sprintf("%04d", time.Now().UnixNano()%10000)
	}
	// ⚠️ 只在校验通过后写入。此处**不截断** —— 静默截断会让客户端
	// 以为昵称设成功了（而它显示的是截断后的结果，玩家却不知道自己
	// 那串被改了）。与防线名（`MaxDefenseNameLen`）同一个口径。
	//
	// 注意这条校验只在**首次**创建时生效：`ON CONFLICT DO UPDATE`
	// 只更新 `last_login_at`，不覆盖昵称 —— 所以它拦的是唯一一条
	// 能把外部字符串写进 `nickname` 的路径。
	if n := len([]rune(nickname)); n > MaxNicknameLen {
		return TokenPair{}, fmt.Errorf("%w: 昵称超过 %d 字（收到 %d 字）",
			ErrBadInput, MaxNicknameLen, n)
	}

	// R38：先查「登出后响应丢失」留下的旧凭证别名（见 guestTokenAliasGrace）。
	//
	// 命中说明这枚凭证是玩家登出前持有的、服务端已经轮换掉的那一枚。
	// 这里必须找回**同一个** user_id，而不是按「未知凭证 → 建新号」
	// 造出一个空账号；并把轮换后的当前凭证一并返回，
	// 让客户端把本地那枚失效的旧凭证换掉。
	var userID int64
	err := s.pool.QueryRow(ctx,
		`SELECT user_id FROM guest_token_aliases
		  WHERE token = $1 AND expires_at > now()`, guestToken).Scan(&userID)
	if err == nil {
		var currentToken string
		if err := s.pool.QueryRow(ctx,
			`UPDATE users SET last_login_at = now() WHERE id = $1
			 RETURNING guest_token`, userID).Scan(&currentToken); err != nil {
			return TokenPair{}, fmt.Errorf("touch guest alias login: %w", err)
		}
		u, err := s.loadUser(ctx, userID)
		if err != nil {
			return TokenPair{}, err
		}
		tp, err := s.issueTokens(ctx, userID, u)
		if err != nil {
			return TokenPair{}, err
		}
		tp.GuestToken = currentToken
		return tp, nil
	} else if !errors.Is(err, pgx.ErrNoRows) {
		return TokenPair{}, fmt.Errorf("lookup guest alias: %w", err)
	}

	// 建号与新手包（钱包/进度/装备/技能/槽位）必须在**同一事务**里：
	// 拆成两条独立写入时，initNewUser 中途失败会留下一个 users 行已提交、
	// 但钱包/技能槽为空的账号。那不是「下次重试会补上」的小问题 ——
	// 后台用户列表会立刻看到这个号，运营给它发币/封禁时命中「无钱包行」，
	// 而玩家在补上之前进游戏就是「什么都点不了」的死局。
	err = s.DB.Tx(ctx, func(tx txType) error {
		if err := tx.QueryRow(ctx,
			`INSERT INTO users (guest_token, nickname, is_guest, last_login_at)
			 VALUES ($1, $2, TRUE, now())
			 ON CONFLICT (guest_token) DO UPDATE SET last_login_at = now()
			 RETURNING id`, guestToken, nickname).Scan(&userID); err != nil {
			return fmt.Errorf("upsert user: %w", err)
		}
		return initNewUserTx(ctx, tx, userID)
	})
	if err != nil {
		return TokenPair{}, err
	}

	u, err := s.loadUser(ctx, userID)
	if err != nil {
		return TokenPair{}, err
	}
	if u.Status != 1 {
		return TokenPair{}, fmt.Errorf("%w: 账号已被封禁", ErrForbidden)
	}
	tp, err := s.issueTokens(ctx, userID, u)
	if err != nil {
		return TokenPair{}, err
	}
	// R38：把当前生效的游客凭证交回客户端。首次登录时它就是服务端
	// 刚刚生成的那一枚 —— 客户端此前没有地方能拿到它。
	tp.GuestToken = guestToken
	return tp, nil
}

// WechatLogin 微信 code 登录。
//
// AppID/Secret 未配置时返回明确错误（501），而不是静默降级成游客登录 ——
// 静默降级会让"登录失败"变成"登录成功但数据不对应"，极难排查。
func (s *Service) WechatLogin(ctx context.Context, code string) (TokenPair, error) {
	if !s.Cfg().WechatEnabled() {
		return TokenPair{}, fmt.Errorf("%w: 微信登录未启用（缺少 WECHAT_APP_ID / WECHAT_APP_SECRET）", ErrForbidden)
	}
	if strings.TrimSpace(code) == "" {
		return TokenPair{}, fmt.Errorf("%w: code 不能为空", ErrBadInput)
	}
	openID, err := s.code2Session(ctx, code)
	if err != nil {
		return TokenPair{}, err
	}

	var userID int64
	// 与 GuestLogin 同一口径：建号 + 新手包同一事务，见那里的注释。
	err = s.DB.Tx(ctx, func(tx txType) error {
		if err := tx.QueryRow(ctx,
			`INSERT INTO users (guest_token, openid, nickname, is_guest, last_login_at)
			 VALUES ($1, $2, '', FALSE, now())
			 ON CONFLICT (openid) DO UPDATE SET last_login_at = now()
			 RETURNING id`,
			"wx_"+openID, openID).Scan(&userID); err != nil {
			return fmt.Errorf("upsert wechat user: %w", err)
		}
		return initNewUserTx(ctx, tx, userID)
	})
	if err != nil {
		return TokenPair{}, err
	}
	u, err := s.loadUser(ctx, userID)
	if err != nil {
		return TokenPair{}, err
	}
	return s.issueTokens(ctx, userID, u)
}

// Refresh 刷新访问令牌。
//
// ⚠️ R33：吊销旧 token 与写入新 token 必须在**同一事务**里。
//
// 修前是两条独立 autocommit：先 `UPDATE … revoked_at=now()` 消费旧 token，
// 再在新会话里 `INSERT` 新 token。第二步失败（瞬时连接故障、约束冲突）时，
// 旧 token 已经作废、新 token 也没发出去 —— 客户端只剩一枚已失效的
// refresh token，用户被一次服务端瞬时错误强制重新登录，而库里看到的是
// 「一次合法的轮换」。
//
// 现在拆成「先读拿 user_id（只为封禁检查与生成令牌）」+「一个事务做
// 条件吊销 + 插新」。一次性语义仍由事务内的条件 UPDATE 保证：
// 并发第二次刷新命中 0 行即 401，且不会插入新 token。
func (s *Service) Refresh(ctx context.Context, refreshToken string) (TokenPair, error) {
	if refreshToken == "" {
		return TokenPair{}, fmt.Errorf("%w: refresh_token 不能为空", ErrBadInput)
	}
	hash := auth.HashRefreshToken(refreshToken)
	var userID int64
	// 只读预查：真正的一次性消费在下面的事务里完成。
	if err := s.pool.QueryRow(ctx,
		`SELECT user_id FROM refresh_tokens
		  WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now()`,
		hash).Scan(&userID); err != nil {
		// R67：只有「真的没有这一行」才是令牌无效；查库失败（断连/超时）
		// 必须原样上抛。原来一律映射成 ErrUnauthorized，数据库抖一下
		// 客户端就会认为登录过期并丢弃可用会话，重新走游客登录还可能丢号。
		if errors.Is(err, pgx.ErrNoRows) {
			return TokenPair{}, fmt.Errorf("%w: refresh_token 无效或已过期", ErrUnauthorized)
		}
		return TokenPair{}, fmt.Errorf("查 refresh token: %w", err)
	}
	u, err := s.loadUser(ctx, userID)
	if err != nil {
		return TokenPair{}, err
	}
	// 令牌在事务外生成：crypto/rand 或签名失败时不应该先把事务开起来。
	tp, newHash, err := s.newTokenPair(userID, u)
	if err != nil {
		return TokenPair{}, err
	}
	err = s.DB.Tx(ctx, func(tx txType) error {
		tag, err := tx.Exec(ctx,
			`UPDATE refresh_tokens SET revoked_at = now()
			  WHERE token_hash = $1 AND revoked_at IS NULL AND expires_at > now()`,
			hash)
		if err != nil {
			return fmt.Errorf("revoke refresh token: %w", err)
		}
		if tag.RowsAffected() == 0 {
			// 并发第二次刷新：对方已经消费了这枚旧 token。
			return fmt.Errorf("%w: refresh_token 无效或已过期", ErrUnauthorized)
		}
		if _, err := tx.Exec(ctx,
			`INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1,$2,$3)`,
			userID, newHash, time.Now().Add(s.Cfg().RefreshTTL)); err != nil {
			return fmt.Errorf("store refresh token: %w", err)
		}
		return nil
	})
	if err != nil {
		return TokenPair{}, err
	}
	return tp, nil
}

// issueTokens 签发玩家令牌对。
//
// ⚠️ 封禁检查必须放在**这里**，而不是散在各个登录 handler 里。
// 之前只有 GuestLogin 查 u.Status，WechatLogin 与 Refresh 都没查，
// 于是"封禁一个微信用户 → 他重新登录拿新令牌"即可绕过封禁。
// 把检查下沉到唯一的签发出口，所有路径（游客/微信/刷新）自动覆盖。
func (s *Service) issueTokens(ctx context.Context, userID int64, u User) (TokenPair, error) {
	tp, refreshHash, err := s.newTokenPair(userID, u)
	if err != nil {
		return TokenPair{}, err
	}
	if _, err := s.pool.Exec(ctx,
		`INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1,$2,$3)`,
		userID, refreshHash, time.Now().Add(s.Cfg().RefreshTTL)); err != nil {
		return TokenPair{}, fmt.Errorf("store refresh token: %w", err)
	}
	return tp, nil
}

// newTokenPair 生成一对令牌但**不落库**，返回 refresh token 的哈希供调用方
// 决定写到哪个连接（`issueTokens` 用池，`Refresh` 用事务）。
//
// R33 抽出：轮换路径需要在「吊销旧 token」与「写新 token」之间共享同一个
// 事务，而登录路径没有这个约束。生成与落库分开后，两条路径都不必各写一份
// 签发/封禁检查逻辑。
func (s *Service) newTokenPair(userID int64, u User) (TokenPair, string, error) {
	if u.Status != 1 {
		return TokenPair{}, "", fmt.Errorf("%w: 账号已被封禁", ErrForbidden)
	}
	access, exp, err := s.JWT.Issue(userID, "user", "")
	if err != nil {
		return TokenPair{}, "", err
	}
	refreshPlain, refreshHash, err := auth.NewRefreshToken()
	if err != nil {
		return TokenPair{}, "", err
	}
	return TokenPair{
		AccessToken: access, RefreshToken: refreshPlain,
		ExpiresAt: exp, User: u,
	}, refreshHash, nil
}

// LogoutResult 是登出的结果。
type LogoutResult struct {
	// RevokedTokens 是被吊销的 refresh token 条数。
	RevokedTokens int64 `json:"revoked"`
	// GuestToken 是**轮换后**的游客凭证。
	//
	// 为什么登出要连它一起换：guest_token 与口令同级 ——
	// 实测给出同一个 guest_token 调 GuestLogin 就能拿到该账号的
	// access + refresh token。而它此前**永远不变、无法吊销**，
	// 于是「登出」对持有旧凭证的人毫无意义（30 天有效期 × 永久有效）。
	//
	// 客户端必须把这一枚**存下来**：不存的话，下一次冷启动会带着
	// 已作废的旧 token 去 GuestLogin → 匹配不到 → **建出一个新号**，
	// 玩家的进度看起来凭空消失了。
	// 那是比「凭证没轮换」更糟的后果，所以这一条必须与客户端改动同时上线。
	GuestToken string `json:"guest_token"`
}

// Logout 吊销该用户的全部未过期 refresh token，并**轮换**其游客凭证。
//
// # 为什么必须有它（本轮审计新增）
//
// 此前**没有任何登出端点**，后果不是「体验差一点」而是：
//
//   - 玩家换手机 / 令牌被读走 → 攻击者持有 refresh token 可续命
//     **30 天**（默认 RefreshTTL），服务端**没有**任何切断手段。
//   - 唯一会吊销 refresh token 的既有路径是「封禁玩家」
//     （`AdminSetUserStatus`），而那会把正常玩家一起踢下线 ——
//     用「封号」当「登出」，代价与意图完全不成比例。
//
// access token 在 TTL（默认 2h）内本就无法单条吊销，这是 JWT 的固有性质；
// 真正必须切断的是那条**长期**的 refresh token与那个**永久**的 guest_token。
//
// # 为什么吊销「全部」而不是「本次这一条」
//
// 客户端把令牌存在本地，登出的语义是「这个人不信任了」。
// 只吊销一条 = 被盗的那条依然有效 30 天。
// 全部吊销的最坏后果是「重新登一次」，而那正是登出的定义。
//
// # 为什么是幂等的
//
// 没有未过期令牌时返回 0 条而不是报错：重复点两次登出不应该报错，
// 且**不能**让「令牌已失效」与「吊销失败」在响应上可区分。
//
// # 为什么轮换在**同一事务**里
//
// 「吊销 refresh token」与「换掉 guest_token」必须同时成功或同时失败 ——
// 只做了前者的话，旧凭证仍能换出新会话，这次登出等于没做；
// 只做了后者的话，被盗的 refresh token 还活着。
// 两者同生共死才是「登出」这个语义。
//
// # R38：为什么还要给**旧**凭证留一条宽限期别名
//
// 轮换后的新凭证只能通过响应体交给客户端。响应丢失（请求已提交、
// 网络断开）时，客户端按约定保留旧凭证并清掉本地令牌 ——
// 于是下一次冷启动带着**已作废**的旧凭证登录，服务端按
// 「未知凭证 → 建新号」造出一个空账号，玩家的进度全部找不回来。
// 用玩家视角就是「既不能用新（没收到）也不能用旧（已失效）」。
//
// 所以同一事务里把旧凭证写入 `guest_token_aliases`（15 分钟宽限），
// `GuestLogin` 命中别名时找回**同一个**账号。写入失败则整单回滚 ——
// 不允许「凭证已换但旧凭证无从找回」的半成品登出。
func (s *Service) Logout(ctx context.Context, userID int64) (LogoutResult, error) {
	// 先备好新凭证：它在事务内才写，但在事务外生成 ——
	// crypto/rand 失败的话不应该先把事务开起来。
	fresh, err := auth.NewGuestToken()
	if err != nil {
		return LogoutResult{}, err
	}

	var out LogoutResult
	err = s.DB.Tx(ctx, func(tx pgx.Tx) error {
		// C1：全局锁序一律「先 users 后 refresh_tokens」。
		// 封禁（AdminSetUserStatus）与后台改密（AdminResetPlayerPassword）都是这个
		// 顺序；本函数此前先 UPDATE refresh_tokens 再锁 users，两条路径并发时
		// 构成 ABBA，PostgreSQL 报 40P01（实测复现见
		// logout_ban_lock_order_test.go）。这里只调换语句顺序，
		// 事务边界、错误语义与审计记录都不变。
		//
		// R38：别名必须记**轮换前**的那一枚。先锁行读出旧凭证，
		// 再轮换 —— 顺序反过来的话客户端手里那枚已失效的凭证就永远找不回。
		var oldToken string
		if err := tx.QueryRow(ctx,
			`SELECT guest_token FROM users WHERE id = $1 FOR UPDATE`, userID).
			Scan(&oldToken); err != nil {
			return fmt.Errorf("logout load guest token: %w", err)
		}

		tag, err := tx.Exec(ctx,
			`UPDATE refresh_tokens SET revoked_at = now()
			  WHERE user_id = $1 AND revoked_at IS NULL`, userID)
		if err != nil {
			return fmt.Errorf("logout revoke tokens: %w", err)
		}
		out.RevokedTokens = tag.RowsAffected()

		// ⚠️ UNIQUE(guest_token) 可能撞车：极低概率（24 字节随机），
		//   但撞上了就是 500。撞了就重试，而不是把罕见错误当不可能。
		//   上限 5 次足以把概率压到可以忽略；仍失败则如实报错。
		for attempt := 0; attempt < 5; attempt++ {
			_, err := tx.Exec(ctx,
				`UPDATE users SET guest_token = $2 WHERE id = $1`, userID, fresh)
			if err == nil {
				// R38：旧凭证进宽限期别名表。命中时 GuestLogin 找回同一账号，
				// 而不是给它建新号。ON CONFLICT：同一玩家反复登出时，
				// 旧凭证可能已经是一条历史别名，刷新它的归属与到期时间。
				if _, aerr := tx.Exec(ctx, `
					INSERT INTO guest_token_aliases (token, user_id, expires_at)
					VALUES ($1, $2, $3)
					ON CONFLICT (token) DO UPDATE
					   SET user_id = EXCLUDED.user_id,
					       expires_at = EXCLUDED.expires_at`,
					oldToken, userID, time.Now().Add(guestTokenAliasGrace)); aerr != nil {
					return fmt.Errorf("logout record guest token alias: %w", aerr)
				}
				// 顺手清理过期别名：这张表只服务短期找回，不该无限增长。
				if _, cerr := tx.Exec(ctx,
					`DELETE FROM guest_token_aliases WHERE expires_at <= now()`); cerr != nil {
					return fmt.Errorf("logout prune guest token aliases: %w", cerr)
				}
				out.GuestToken = fresh
				return nil
			}
			if !isUniqueViolation(err) {
				return fmt.Errorf("logout rotate guest token: %w", err)
			}
			// 撞车了：换一枚再来
			next, gerr := auth.NewGuestToken()
			if gerr != nil {
				return gerr
			}
			fresh = next
		}
		return fmt.Errorf("logout: 生成游客凭证连续 5 次撞唯一键（概率上不可能，视为故障）")
	})
	if err != nil {
		return LogoutResult{}, err
	}
	return out, nil
}

// isUniqueViolation 报告 err 是否是 PostgreSQL 的 23505。
//
// ⚠️ 为什么不直接 `errors.As(err, &pgErr)` 再比 Code：
//
//	那样写更啰嗦，且**每次都要断言类型**。这里给个具名函数，
//	顺带把「只认 23505、不认其它约束」这件事写在一处 ——
//	签到路径（economy.go）也判过同一个码，两处应当看同一个函数。
func isUniqueViolation(err error) bool {
	var pgErr *pgconn.PgError
	return errors.As(err, &pgErr) && pgErr.Code == "23505"
}

// initNewUser 为新账号铺设初始数据（钱包、进度、签到记录、离线记录）。
// 用 ON CONFLICT DO NOTHING 保证幂等 —— 重复调用不会重置玩家进度。
//
// 自带事务（`s.DB.Tx`）：这是给「账号已存在、只想补齐初始数据」的调用方
// （测试与一次性修复）用的入口。建号链路（GuestLogin / WechatLogin /
// EnsureBootstrapPlayer）不走它 —— 它们要的是「建号与初始化同一事务」，
// 见 initNewUserTx。
func (s *Service) initNewUser(ctx context.Context, userID int64) error {
	return s.DB.Tx(ctx, func(tx txType) error { return initNewUserTx(ctx, tx, userID) })
}

// initNewUserTx 在调用方事务里铺设初始数据。
//
// ⚠️ 必须与「创建 users 行」同一个事务（1000 轮计划 R15）：
// 六条写入中任一条失败（表结构变更、磁盘满、触发器拒绝……）时，
// 建号本身也要回滚 —— 否则库里会留下一个没有钱包/没有技能槽的账号，
// 后台可见、玩家登录后无技能可用。
//
// 每条仍然 ON CONFLICT DO NOTHING：同一次登录里 upsert 可能命中已存在用户
// （游客凭证复用），此时只需补齐缺失的初始行，**绝不能**重置已有进度。
func initNewUserTx(ctx context.Context, tx txType, userID int64) error {
	_, err := tx.Exec(ctx, `
		INSERT INTO user_wallets (user_id, coin, gem, energy, keys) VALUES ($1, 2000, 50, 30, 1)
		ON CONFLICT (user_id) DO NOTHING`, userID)
	if err != nil {
		return fmt.Errorf("init wallet: %w", err)
	}
	if _, err := tx.Exec(ctx,
		`INSERT INTO user_progress (user_id) VALUES ($1) ON CONFLICT (user_id) DO NOTHING`,
		userID); err != nil {
		return fmt.Errorf("init progress: %w", err)
	}
	if _, err := tx.Exec(ctx,
		`INSERT INTO offline_rewards (user_id) VALUES ($1) ON CONFLICT (user_id) DO NOTHING`,
		userID); err != nil {
		return fmt.Errorf("init offline: %w", err)
	}
	// 新号赠送第一件装备，避免背包空白
	if _, err := tx.Exec(ctx,
		`INSERT INTO user_equipment (user_id, equipment_id, slot, equipped)
		 VALUES ($1, 1, 'weapon', TRUE), ($1, 10, 'gloves', TRUE)
		 ON CONFLICT (user_id, equipment_id) DO NOTHING`, userID); err != nil {
		return fmt.Errorf("init equipment: %w", err)
	}
	// 新号赠送三元素入门包：1 焰 ember（Lv1）/ 4 冰 dryice（Lv3）/ 7 电 arc（Lv6）。
	//
	// ⚠️ 此前这里发的是技能 1–4，而 2/3 按种子数据是燃油弹/温压弹 —— 全是焰系，
	// 与下面槽位注释宣称的"三元素保反应链"矛盾（ID 重排后没同步），新手实际
	// 三焰开局，I-1 的跨元素反应链根本触发不了。第 29 条做发放侧时一并纠正。
	//
	// 赠送超出新号等级（0 级）是礼包语义；第 4 个技能不再白送 ——
	// Lv2 解锁 slug（重炮弹，物理系）成为玩家第一次"升级解锁新技能"的体验。
	if _, err := tx.Exec(ctx,
		`INSERT INTO user_skills (user_id, skill_id) VALUES ($1,1),($1,4),($1,7)
		 ON CONFLICT (user_id, skill_id) DO NOTHING`, userID); err != nil {
		return fmt.Errorf("init skills: %w", err)
	}

	// ⚠️ 必须同时给出战槽位，否则新玩家进游戏就是死局：
	// 开局拿到的 build.skills 全部 slot=-1，引擎没有任何技能可用，
	// 而唯一的配置入口（/me/loadout）在界面上又被"先打完一场"的引导挡在后面。
	//
	// 默认装 3 个：1 焰 / 4 冰 / 7 电 —— 三种不同元素，
	// 保证新号一进关就能触发反应链（I-1 的核心体验不能被"新号不会玩"埋掉）。
	// 装备校验（loadout.go「技能未拥有」）与 build 组装都以 user_skills 为准，
	// 所以槽位上的三个技能必须都在上面的赠送列表里 —— 缺一个就是幽灵槽位。
	if _, err := tx.Exec(ctx,
		`INSERT INTO user_skill_slots (user_id, slot, skill_id) VALUES ($1,0,1),($1,1,4),($1,2,7)
		 ON CONFLICT (user_id, slot) DO NOTHING`, userID); err != nil {
		return fmt.Errorf("init skill slots: %w", err)
	}
	return nil
}

func (s *Service) loadUser(ctx context.Context, id int64) (User, error) {
	var u User
	err := s.pool.QueryRow(ctx,
		`SELECT id, nickname, avatar_url, is_guest, status, created_at, last_login_at
		 FROM users WHERE id = $1`, id).
		Scan(&u.ID, &u.Nickname, &u.AvatarURL, &u.IsGuest, &u.Status, &u.CreatedAt, &u.LastLoginAt)
	if errors.Is(err, pgx.ErrNoRows) {
		return User{}, fmt.Errorf("%w: user %d", ErrNotFound, id)
	}
	if err != nil {
		return User{}, fmt.Errorf("load user: %w", err)
	}
	return u, nil
}

// MyAccount 返回当前玩家的账号信息（2026-10-31 实质优化第 34 轮）。
// 包装 loadUser 供 HTTP 层调用（/me 展示注册时间/最后登录）。
func (s *Service) MyAccount(ctx context.Context, userID int64) (User, error) {
	return s.loadUser(ctx, userID)
}

// ResolveUser 从 access token 解析用户 ID。
//
// ⚠️ 这里必须查一次 users.status。
// 只验 JWT 签名意味着被封禁的账号在 access token 整个 TTL（默认 2h）内
// 仍然畅通无阻 —— 运营封禁一个外挂号，它还能继续刷资源。
// 每请求多一次主键索引查询，换来「封禁即时生效」，值得。
func (s *Service) ResolveUser(ctx context.Context, token string) (int64, error) {
	claims, err := s.JWT.Verify(token)
	if err != nil {
		return 0, fmt.Errorf("%w: %s", ErrUnauthorized, err)
	}
	if claims.Kind != "user" {
		return 0, fmt.Errorf("%w: 令牌类型不匹配", ErrUnauthorized)
	}
	var status int
	//
	// ⚠️ 第 101 轮：这里原本是 `context.Background()` —— **丢弃了调用方的 ctx**。
	//
	// # 后果
	//
	// 1. **客户端断开不会取消这条查询。** fiber 在客户端断开后取消请求 ctx，
	//    而这里换成了 Background，于是 pgx 会**把查询跑完**。
	//    一个慢查询 + 反复断开 = 连接池被占满，而每个占用者都不会超时退出。
	// 2. **任何超时都不生效。** `ctxBackground()` 那个辅助函数的存在
	//    说明这里**本来**是想传 ctx 的（HTTP 层包装成 HTTP 层用的）。
	// 3. `ctx` 参数因此**完全未被使用** —— Go 不报「未使用的参数」，
	//    所以它一直静默地错着。
	//
	// # 为什么单测抓不到
	//
	// `account_service_test.go` 等测试直接传 `context.Background()`，
	// 于是「传进去的 ctx 被丢掉」与「正常传递」**行为完全一致**。
	//
	// 判据必须构造一个**带 Deadline 且已过期**的 ctx：
	// 若实现忽略它，查询会成功；正确传递则必然返回「context deadline exceeded」。
	if err := s.pool.QueryRow(ctx,
		`SELECT status FROM users WHERE id = $1`, claims.Sub).Scan(&status); err != nil {
		if errors.Is(err, pgx.ErrNoRows) {
			return 0, fmt.Errorf("%w: 用户不存在", ErrUnauthorized)
		}
		return 0, err
	}
	if status != 1 {
		return 0, fmt.Errorf("%w: 账号已被封禁", ErrForbidden)
	}
	return claims.Sub, nil
}

// --- 钱包 ---

// Wallet 是玩家钱包快照。
// Wallet 是玩家的钱包。
//
// Tokens 是**道具**余额（第 74 轮起走独立的 user_tokens 表）。
//
// 为什么必须随钱包一起下发：道具要有消费闭环，
// 「客户端能看到自己有几个」是这个闭环的第一环。
// 第 150 轮之前只有 `TokenBalance` 这个 service 方法，而 HTTP 层
// 没有任何端点读它 —— 于是 `mastery_reset` 买了却不知道买了几个，
// 重铸按钮也就无从判断该不该亮。
//
// ⚠️ 只下发 `walletTokens` 白名单里的道具（显式名单，不是"全表"）：
// 新道具必须先在这里声明，顺便回答「它被谁消费」。
type Wallet struct {
	Coin            int64            `json:"coin"`
	Gem             int64            `json:"gem"`
	Energy          int64            `json:"energy"`
	Keys            int64            `json:"keys"`
	EnergyUpdatedAt time.Time        `json:"energy_updated_at"`
	Tokens          map[string]int64 `json:"tokens"`
}

// grantWallet 在事务内增减货币并写流水。
//
// 扣减时用 `WHERE coin >= $amount` 保证不会出现负余额 ——
// 靠 CHECK 约束兜底会返回整批失败，业务层无法给出可读错误。
func (s *Service) grantWallet(ctx context.Context, tx pgx.Tx, userID int64, deltas map[string]int64, reason string, refID int64) error {
	for currency, delta := range deltas {
		if delta == 0 {
			continue
		}
		col, ok := walletColumns[currency]
		if !ok {
			// 第 74 轮：道具走 user_tokens，与货币列分开。
			//
			// 原来这里直接 `ErrBadInput: 未知货币`，而种子数据里
			// 有三个商品的 payload 是道具名 —— 于是**商城 8 件商品里
			// 有 3 件永远买不了**，客户端只看到一句
			// 「未知货币 "revive_token"」的 400。
			if isWalletToken(currency) {
				if err := grantToken(ctx, tx, userID, currency, delta, reason, refID); err != nil {
					return err
				}
				continue
			}
			return fmt.Errorf("%w: 未知货币 %q", ErrBadInput, currency)
		}

		// 一条语句完成「改余额 + 记流水」：流水里的 balance 取自 UPDATE 的
		// RETURNING，不能先查再插。扣减的余额校验留在 UPDATE 的 WHERE 里，
		// 不够时 upd 为空 → INSERT ... SELECT 不插任何行 → ErrNoRows，
		// 与改前的可读错误一致。
		args := []any{userID, delta, currency, reason, refID}
		// 归属过滤必须留在 SQL 字面量里：ownership_scan_test.go 按字面量
		// 判定一条语句有没有按用户过滤，把 WHERE 整个拼进格式化参数会被
		// 当成「没有归属过滤」。
		extra := ""
		if delta < 0 {
			// 扣减必须显式校验余额，靠 CHECK 约束兜底会整批失败且无法给出可读错误
			args = append(args, -delta)
			extra = fmt.Sprintf(" AND %s >= $%d", col, len(args))
		} else if walletInt4Columns[col] {
			// 正方向也要守：int4 列在「余额 + 本次」超过 2147483647 时溢出。
			// 只检查 amount 的上限不够（余额已经很高时，一次合法小额就溢出），
			// 判据必须落在**运算结果**上 —— 与扣减的 `col >= need` 同构。
			args = append(args, int64(math.MaxInt32)-delta)
			extra = fmt.Sprintf(" AND %s::bigint <= $%d", col, len(args))
		}
		q := fmt.Sprintf(
			`WITH upd AS (
				UPDATE user_wallets SET %[1]s = %[1]s + $2::bigint, updated_at = now()
				 WHERE user_id = $1%[2]s
				 RETURNING %[1]s
			)
			INSERT INTO wallet_flows (user_id, currency, delta, balance, reason, ref_id)
			SELECT $1, $3, $2, upd.%[1]s, $4, $5 FROM upd
			RETURNING balance`, col, extra)

		var balance int64
		if err := tx.QueryRow(ctx, q, args...).Scan(&balance); err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				if delta > 0 && walletInt4Columns[col] {
					// 0 行的原因只可能是「行不存在」或「范围条件不满足」。
					// 错误路径上多读一次把话说准；正常路径零成本。
					var current int64
					if rerr := tx.QueryRow(ctx,
						fmt.Sprintf(`SELECT %s FROM user_wallets WHERE user_id = $1`, col),
						userID).Scan(&current); rerr == nil {
						return fmt.Errorf("%w: %s 发放后超过上限 %d（当前 %d + 本次 %d）",
							ErrBadInput, currency, int64(math.MaxInt32), current, delta)
					}
					return fmt.Errorf("%w: %s 发放失败：钱包行不存在或超过上限 %d（本次 %d）",
						ErrBadInput, currency, int64(math.MaxInt32), delta)
				}
				return fmt.Errorf("%w: %s 不足（需要 %d）", ErrBadInput, currency, -delta)
			}
			return fmt.Errorf("grant %s: %w", currency, err)
		}
	}
	return nil
}

// grantToken 增减一件道具（第 74 轮）。
//
// # 发放 / 扣减走**两条不同**的语句（审计轮修复）
//
// 原实现只有一条 UPSERT，对 `delta` 不区分正负：
//
//	INSERT INTO user_tokens (…) VALUES ($1,$2,$3)
//	ON CONFLICT (user_id, token) DO UPDATE SET balance = balance + $3
//
// 扣减时它**必然**撞上 `CHECK (balance >= 0)` —— CHECK 在语句级判定，
// 于是整笔事务带着 **SQLSTATE 23514** 回滚，`ErrBadInput` 那个可读分支
// （`if balance < 0`）**永远执行不到**。而 23514 不在
// `isSettleRejection` 名单里，`failErr` 兜底成 500「服务内部错误」。
//
// # 为什么原注释说「这条分支当前不可达」—— 它当时确实不可达，**现在不是了**
//
// 修复前那句话说对了一半：`grantToken` 过去确实只被 `delta > 0` 调用。
// 但第 148~151 轮接上了道具消费端点（`spendToken`）**并且**
// `AdminUpdateShopItem` 的 `validWalletCurrency` **明确允许**把道具名
// 写进商品 `price`。于是 `Buy` 的 `deduct` 就会带上负的道具 delta，
// 「不可达」变成了「运营改个价就能踩到」。
//
// 实测两条可达路径（都不是理论问题）：
//
//	POST /admin/users/:id/grant  {"currency":"revive_token","amount":-1}
//	  → ERROR: violates check constraint "chk_user_tokens_nonneg" (23514) → 500
//	运营把某商品 price 改成 {"mastery_reset":5}，玩家点购买
//	  → 同上 → 该商品**永久** 500，且钱已经扣了（事务回滚，钱没扣）
//
// # 修法：与货币路径、`spendToken` 完全对称
//
// 扣减改成**条件 UPDATE**（`balance >= $3 RETURNING balance`）：
// 余额不够时匹配不到行 → `pgx.ErrNoRows` → 可读的「道具不足」400。
// 这与 `grantWallet` 的货币负数分支、`spendToken` 是同一个模式。
//
// UPSERT 保留给 `delta > 0`：道具是稀疏的（没买过的连行都没有），
// UPSERT 一次搞定，不必先 SELECT 再分支。
func grantToken(ctx context.Context, tx pgx.Tx, userID int64, token string, delta int64, reason string, refID int64) error {
	if delta == 0 {
		return nil
	}
	var balance int64
	if delta > 0 {
		// 发放：UPSERT（道具行可能还不存在）。
		err := tx.QueryRow(ctx,
			`INSERT INTO user_tokens (user_id, token, balance)
			      VALUES ($1, $2, $3)
			      ON CONFLICT (user_id, token)
			      DO UPDATE SET balance = user_tokens.balance + EXCLUDED.balance, updated_at = now()
			      RETURNING balance`,
			userID, token, delta).Scan(&balance)
		if err != nil {
			return fmt.Errorf("grant token %s: %w", token, err)
		}
	} else {
		// 扣减：条件 UPDATE，余额不足即无行（与货币负数分支同构）。
		//
		// ⚠️ $3 传的是**要扣掉的绝对值 need**，SQL 写成 `balance - $3`。
		// 我第一版写的是 `balance + $3` 且直接传 delta（负数）——
		// 于是条件变成 `balance >= -4`，余额 3 也满足，扣成 -1，
		// 照样撞 CHECK。**判据必须落在「扣掉多少」而不是「变化了多少」上**：
		//   - `balance + (-4)` 与 `balance - 4` 数值上等价，
		//     但参与比较的一边符号相反，于是守卫条件完全失效。
		// 这个错误是 `TestGrantTokenPartialDebitWorks` 抓到的 ——
		// 只测「余额 0 时扣 1」的用例会让它绿。
		need := -delta
		err := tx.QueryRow(ctx,
			`UPDATE user_tokens SET balance = balance - $3, updated_at = now()
			  WHERE user_id = $1 AND token = $2 AND balance >= $3
			  RETURNING balance`,
			userID, token, need).Scan(&balance)
		if err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				return fmt.Errorf("%w: %s 不足（需要 %d）", ErrBadInput, token, need)
			}
			return fmt.Errorf("grant token %s: %w", token, err)
		}
	}
	if _, err := tx.Exec(ctx,
		`INSERT INTO wallet_flows (user_id, currency, delta, balance, reason, ref_id)
		 VALUES ($1,$2,$3,$4,$5,$6)`,
		userID, token, delta, balance, reason, refID); err != nil {
		return fmt.Errorf("insert token flow: %w", err)
	}
	return nil
}

// spendToken 在事务内**消耗**一件道具（第 2026-10 轮，道具消费端点接入）。
//
// # 为什么不用 `grantWallet` 的负数路径
//
// `user_tokens` 有 `CHECK (balance >= 0)` 约束。`grantToken` 走的是
// `INSERT ... ON CONFLICT DO UPDATE`，把 `0 - 1` 写进去会**先触发 CHECK 违例**
// （PG 报错 23514），而不是给人一句可读的「道具不足」。
// 货币侧 `grantWallet` 的负数分支用 `WHERE coin >= $3` 提前拦，道具侧要对称，
// 所以消费走**条件 UPDATE**（余额 < 1 时直接 `ErrNoRows`），不靠约束兜底。
//
// # 语义
//
// 消耗 1 件 `token`。余额不足（没有行、或 balance < 1）返回 `ErrBadInput`。
// 成功后写一条 `wallet_flows`（currency = 道具名），与 `grantToken` 的入账流水
// 同一条流，运营看板按 currency 聚合时「进了多少 / 花了多少」才对称。
func spendToken(ctx context.Context, tx pgx.Tx, userID int64, token string, reason string, refID int64) error {
	var balance int64
	err := tx.QueryRow(ctx,
		`UPDATE user_tokens SET balance = balance - 1, updated_at = now()
		  WHERE user_id = $1 AND token = $2 AND balance >= 1
		  RETURNING balance`,
		userID, token).Scan(&balance)
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) {
			return fmt.Errorf("%w: 道具 %s 不足（需要 1）", ErrBadInput, token)
		}
		return fmt.Errorf("spend token %s: %w", token, err)
	}
	if _, err := tx.Exec(ctx,
		`INSERT INTO wallet_flows (user_id, currency, delta, balance, reason, ref_id)
		 VALUES ($1,$2,$3,$4,$5,$6)`,
		userID, token, -1, balance, reason, refID); err != nil {
		return fmt.Errorf("insert token flow: %w", err)
	}
	return nil
}

// TokenBalance 读一件道具的余额（第 74 轮）。
//
// # 为什么需要它
//
// `Wallet` 结构体只有四个货币字段，而道具是**稀疏**的
// （没买过的道具连行都没有）。塞进 Wallet 会让每个玩家的
// 响应里都带着三个恒为 0 的字段，而它们又确实需要一个「读得到」的地方——
// 否则买了也看不见。
//
// 按需查询：只查调用方点名的那些 token。
// grantToken 归还一个道具（`spendToken` 的逆操作）。
//
// ⚠️ 2026-10-21（P4-5）：放弃战斗时退复活币用的就是它。
//
// 为什么需要一个「归还」而不是直接 UPDATE：
//   - 余额有 `CHECK (balance >= 0)` 约束；
//   - **流水必须留痕** —— 道具的每次增减都要能对账。
//     少写一条流水，运营看到的道具余额就与消耗对不上，
//     而「道具凭空多了」和「道具凭空少了」一样难查。
func (s *Service) grantToken(ctx context.Context, tx txType, userID int64, token string, amount int64, reason string, refID int64) error {
	if amount <= 0 {
		return nil
	}
	var balance int64
	if err := tx.QueryRow(ctx,
		`UPDATE user_tokens SET balance = balance + $3, updated_at = now()
		 WHERE user_id = $1 AND token = $2
		 RETURNING balance`, userID, token, amount).Scan(&balance); err != nil {
		return fmt.Errorf("grant token %s: %w", token, err)
	}
	if _, err := tx.Exec(ctx,
		`INSERT INTO wallet_flows (user_id, currency, delta, balance, reason, ref_id)
		 VALUES ($1,$2,$3,$4,$5,$6)`,
		userID, token, amount, balance, reason, refID); err != nil {
		return fmt.Errorf("insert token grant flow: %w", err)
	}
	return nil
}

func (s *Service) TokenBalance(ctx context.Context, userID int64, tokens []string) (map[string]int64, error) {
	out := map[string]int64{}
	if len(tokens) == 0 {
		return out, nil
	}
	rows, err := s.pool.Query(ctx,
		`SELECT token, balance FROM user_tokens WHERE user_id = $1 AND token = ANY($2)`,
		userID, tokens)
	if err != nil {
		return nil, fmt.Errorf("load tokens: %w", err)
	}
	defer rows.Close()
	for rows.Next() {
		var tok string
		var bal int64
		if err := rows.Scan(&tok, &bal); err != nil {
			return nil, err
		}
		out[tok] = bal
	}
	// 没买过的道具也要出现在结果里（余额 0），
	// 否则客户端无法区分「0 个」与「这个道具不存在」。
	for _, tok := range tokens {
		if _, ok := out[tok]; !ok {
			out[tok] = 0
		}
	}
	return out, rows.Err()
}

var walletColumns = map[string]string{
	"coin": "coin", "gem": "gem", "energy": "energy", "keys": "keys",
}

// walletInt4Columns 标出 user_wallets 里类型是 INTEGER（int4）的列。
//
// coin 是 BIGINT，gem / energy / keys 是 INTEGER。写入路径必须自己守住 int4
// 上界：溢出会在两个地方发生，两处都不属于任何业务哨兵，最终都是 500：
//
//	PG 赋值时         ERROR: integer out of range (SQLSTATE 22003)
//	客户端参数编码时  unable to encode 3000000000 into binary format for int4
//
// 后者是因为 `gem + $2` 让 PG 把 $2 的类型推成 int4 —— 所以 grantWallet 的
// UPDATE 显式写 `$2::bigint`，把范围判断留给条件与赋值检查。
var walletInt4Columns = map[string]bool{"gem": true, "energy": true, "keys": true}

// walletTokens 是「道具类」货币的白名单（第 74 轮）。
//
// # 为什么它必须是一份**显式**名单，而不是「不在 walletColumns 里就算道具」
//
// 那样打错字会静默成功：`{"cino": 1}` 会被当成一种叫 `cino` 的道具，
// 扣钱照扣、发货照发，只是发的东西没人看得见。
// 而现在它会报「未知货币 "cino"」—— 那才是打错字时该看到的。
//
// 刻意的摩擦：新增一种道具要先在这里显式声明，
// 顺便回答「这个道具被谁消耗」。
//
// # 完整的货币全集（守卫：`TestEveryShopPayloadKeyIsSpendable`）
//
//	货币（user_wallets 列）：coin / gem / energy / keys
//	道具（user_tokens 行）  ：revive_token / mastery_reset / gem_wash_token
//
// 消费面（2026-10 第 148–151 轮全部接通）：
//
//   - mastery_reset     → POST /mastery/reset（ResetMastery 清空专精，spendToken 扣 1）
//   - revive_token      → StartBattle 开战扣 1 枚，本关 base_hp ×1500‰
//     （**战前加成**，不是局内复活：复活要动战斗结算的重放锚点 I-6）
//   - gem_wash_token    → POST /me/gems/:id/wash（重 roll 词条，品质不变）
//
// 发放面：**不止商城**。`shop_items` 是玩家侧的主要来源，但同一组白名单
// 也被兑换码（`redeemRewardCurrencyOK`）、邮件附件（`isWalletKey`）与后台
// `AdminGrantCurrency`（`grantWallet`）使用 —— 这三种道具都能从这些路径
// 发放，t68 起注释以代码为准（钱包列 coin/gem/energy/keys 同理）。
//
// 客户端此前没有商城页，所以「服务端有扣减逻辑」不等于「玩家能用」——
// 第 151 轮补上 `pages/shop` 后这三条才是真正的机制闭环。
var walletTokens = map[string]bool{
	"revive_token":   true,
	"mastery_reset":  true,
	"gem_wash_token": true,
}

// isWalletToken 报告这个货币是不是道具。
func isWalletToken(currency string) bool { return walletTokens[currency] }

// 体力恢复参数。提到包级：LoadWallet（结算并写库）与 LoadWalletReadOnly
// （只投影不写库）必须用同一组数，两处各写一份就会漂。
const (
	walletEnergyPerInterval = 6 * time.Minute
	walletEnergyMax         = 120
)

// LoadWallet 读取钱包并顺带做体力恢复。
func (s *Service) LoadWallet(ctx context.Context, userID int64) (Wallet, error) {
	const energyPerInterval = walletEnergyPerInterval
	const energyMax = walletEnergyMax
	//
	// ⚠️ 第 86 轮：`energy_updated_at` 必须按**整间隔**推进，而不是推到 now()。
	//
	// # 缺陷：每次推进都丢掉不足一格的时间
	//
	// 原写法：
	//
	//	energy_updated_at = CASE WHEN elapsed >= interval THEN now() ELSE energy_updated_at END
	//
	// `now()` 落在下一次读取的时刻上，于是**两次读取之间不足一格的余数
	// 被永久丢弃**。
	//
	// 客户端每次进页面都 `fetchWallet`，所以读取间隔（3~5 分钟）
	// **短于**回复间隔（6 分钟）—— 正是最容易丢的形态。
	//
	// 实测（每 5 分钟读一次，一小时的账）：
	//
	//	t=0     at=0
	//	t=300   +0  at=0      （300 < 360，不推进）
	//	t=600   +1  at=600    ← 余数 240 被吞
	//	t=900   +0  at=600
	//	t=1200  +1  at=1200   ← 又吞 240
	//	…
	//	3600 分钟内共 12 次读取 → 只回 6 点
	//
	// 而 1 小时应当回 10 点 —— **少回 40%**。
	//
	// # 修法
	//
	// 推进量与加点量用**同一个**整格数，且推进量是 `interval` 的整数倍：
	//
	//	energy += k        （k = FLOOR(elapsed / interval)）
	//	energy_updated_at += k * interval
	//
	// 这样余数留在 `energy_updated_at` 里，下一次继续累积，
	// 长时间看总量精确等于 `FLOOR(总时长 / interval)`。
	//
	// 顺带：`LEAST($2::int, …)` 之外还要保证**扣能量时不回推时间戳** ——
	// 原写法本来就没回推，保持不变。
	const energyIntervalSecs = int64(energyPerInterval / time.Second)
	// 2026-10-25（R3）：体力恢复 UPDATE 与随后的读钱包 SELECT **合成一条**
	// （UPDATE ... RETURNING）。两者本就是同一行、同一时刻的状态，
	// 分两次往返纯属历史拆分；本函数挂在每次进页面都会拉的
	// fetchWallet 上，省下的是最热路径的一次往返。
	//
	// 2026-10-29：**没有恢复量时不写库**。
	//
	// 原写法无条件 `SET updated_at = now()`，于是即使 `n = 0`（距上次恢复
	// 不足一格）也每次产生一个新元组 + WAL + 行锁。客户端 3~5 分钟拉一次钱包，
	// 而恢复间隔是 6 分钟 —— 绝大多数读取都是「n = 0」，等于把最热的读端点
	// 变成持续的写放大源（`user_wallets` 的 dead tuple 与 autovacuum 压力）。
	//
	// 现在用 `cur` 先算 n，只有 `n > 0` 才走 `regen` 分支写库；`n = 0` 直接
	// 返回 `cur` 的现有值。仍是**一条语句、一次往返**，语义逐位保持：
	//   - 行不存在 → cur 为空 → 两个分支都无行 → ErrNoRows → ErrNotFound，
	//     与原「UPDATE 命中 0 行」落到同一个分支；
	//   - 有恢复 → 返回 RETURNING 的**更新后**值（energy 与 energy_updated_at
	//     都含本次恢复），与原 SELECT 读到的一致；
	//   - `updated_at` 的语义修正为「数据真的变了」——读一次不再算一次修改。
	//
	// 满体力时仍然推进时间戳（`n > 0` 就写）：否则玩家消耗体力后会按
	// 「上次满体力那一刻」起算，瞬间回满。
	var w Wallet
	// 2026-10-31（新一轮第 4 轮）：道具余额查询与钱包主查询**并行执行**。
	//
	// TokenBalance 读 `user_tokens`，主查询读/写 `user_wallets` ——
	// 两张表、互不依赖，此前却串行：`LoadWallet` 挂在每个页面都会拉的
	// fetchWallet 上，串行意味着每次都要白等第二次往返。
	// 这里先发起 TokenBalance，主查询完成后再收结果；主查询失败也先
	// `wg.Wait()` 再返回，不让 goroutine 泄漏。
	var (
		tokens map[string]int64
		tokErr error
	)
	var wg sync.WaitGroup
	wg.Add(1)
	go func() {
		defer wg.Done()
		tokens, tokErr = s.TokenBalance(ctx, userID, WalletTokenKinds)
	}()

	// R99：并发安全的两段式 regen。
	//
	// 原实现用 `WITH cur AS (SELECT …)` 先按**语句快照**算 n，再
	// `UPDATE … FROM cur`。同一 user 的两个 LoadWallet 并发时，第二个事务
	// 在行锁上等待；恢复后 PostgreSQL 的 EPQ 用**新行**的
	// energy/energy_updated_at，但 `cur.n` 仍是旧快照 —— 同一段离线时间
	// 被算两次：体力多加 n，时间戳也被推进两次。
	// 故障注入（r99_regen_race_test）：离线 720s（2 格）、20 并发 →
	// 体力 4（应为 2），第二笔的 energy_updated_at 已越过 now。
	//
	// 现在：
	//   1) 先无锁读。`n = 0` 的绝大多数请求仍是**一次往返、不抢锁**
	//      （2026-10-29 的读优化逐位不变）；
	//   2) 只有 `n > 0` 才进事务：`FOR UPDATE` 锁住钱包行，**用锁定后的
	//      新值重算 n** 再 UPDATE。锁一直持有到事务提交，并发的第二笔
	//      会在行锁上等，拿到第一笔的提交结果后 n = 0 → 只读不写。
	//
	// 不能把 SELECT FOR UPDATE 与 UPDATE 分成两个自动提交语句：
	// SELECT 结束即释放行锁，两个请求仍可能各自算出同一个 n 再加两次。
	const loadWalletSQL = `SELECT coin, gem, energy, keys, energy_updated_at,
		         GREATEST(0, FLOOR(EXTRACT(EPOCH FROM (now() - energy_updated_at)) / $2))::int AS n
		    FROM user_wallets WHERE user_id = $1`

	var n int
	err := s.pool.QueryRow(ctx, loadWalletSQL, userID, energyIntervalSecs).
		Scan(&w.Coin, &w.Gem, &w.Energy, &w.Keys, &w.EnergyUpdatedAt, &n)
	if err == nil && n > 0 {
		err = s.DB.Tx(ctx, func(tx txType) error {
			var lockedN int
			if err := tx.QueryRow(ctx, loadWalletSQL+` FOR UPDATE`, userID, energyIntervalSecs).
				Scan(&w.Coin, &w.Gem, &w.Energy, &w.Keys, &w.EnergyUpdatedAt, &lockedN); err != nil {
				return err
			}
			if lockedN <= 0 {
				// 并发的另一笔已经恢复过：返回它提交后的值，不再写。
				return nil
			}
			// GREATEST(energy, LEAST(cap, energy+n))：上限只约束**回复量**。
			// 直接 LEAST(cap, energy+n) 是整体夹取，会把上限之上的体力
			// （商城/签到/任务/邮件/后台发的）回收掉 —— 玩家买了体力，
			// 下一次被动回复反而变少。
			return tx.QueryRow(ctx, `
				UPDATE user_wallets
				   SET energy = GREATEST(energy, LEAST($3::int, energy + $2)),
				       energy_updated_at = energy_updated_at
				                         + make_interval(secs => ($2 * $4)::double precision),
				       updated_at = now()
				 WHERE user_id = $1
				 RETURNING coin, gem, energy, keys, energy_updated_at`,
				userID, lockedN, energyMax, energyIntervalSecs).
				Scan(&w.Coin, &w.Gem, &w.Energy, &w.Keys, &w.EnergyUpdatedAt)
		})
	}
	wg.Wait()
	if errors.Is(err, pgx.ErrNoRows) {
		return Wallet{}, fmt.Errorf("%w: wallet for user %d", ErrNotFound, userID)
	}
	if err != nil {
		// 恢复与读取已合并，故错误可能来自任一侧——消息里点明，便于排查。
		return Wallet{}, fmt.Errorf("regen+load wallet: %w", err)
	}
	if tokErr != nil {
		return Wallet{}, tokErr
	}
	// 道具余额：未持有过的补 0（TokenBalance 内部按传入列表补齐）。
	//
	// 为什么 0 也要出现：客户端要靠「键在不在」区分「0 个」与
	// 「这个道具不存在」，而后者只可能是服务端漏了下发。
	w.Tokens = tokens
	return w, nil
}

// LoadWalletReadOnly 读钱包**不写库**，体力按同一公式**投影**出「此刻应有的值」。
//
// 为什么需要它（2026-10-25，R3，LY-GAP-2）：
//
// 后台玩家详情是 GET，却经 LoadWallet 触发了体力 regen 的 UPDATE——
// 读端点带写副作用有三个具体坏处：
//  1. `readonly` 角色的运营账号本应完全无写权（requireWritable 的语义），
//     但这个写发生在 GET 里，绕过了那层门；
//  2. 只读副本/读路由下会失败（写语句打不出去）；
//  3. 审计面「谁改了什么」出现没人主动触发的写入。
//
// 语义选择：**投影**而不是「直接显示落库值」——否则运营看到的是
// 「玩家说还有 20 点，后台显示 5 点」这种对不上账的形态。投影用的是
// LoadWallet 同一组常量与同一公式（不结算、不推进 energy_updated_at），
// 所以显示值与玩家侧结算后会看到的一致。
//
// 不返回 Tokens：调用方（后台详情）只用 coin/gem/energy/keys，
// 省掉一次 TokenBalance 往返。
func (s *Service) LoadWalletReadOnly(ctx context.Context, userID int64) (Wallet, error) {
	intervalSecs := int64(walletEnergyPerInterval / time.Second)
	var w Wallet
	err := s.pool.QueryRow(ctx, `
		SELECT coin, gem,
		       GREATEST(energy,
		                LEAST($2::int, energy + GREATEST(0, FLOOR(EXTRACT(EPOCH FROM (now() - energy_updated_at)) / $3))::int)) AS energy,
		       keys, energy_updated_at
		  FROM user_wallets WHERE user_id = $1`,
		userID, walletEnergyMax, intervalSecs).
		Scan(&w.Coin, &w.Gem, &w.Energy, &w.Keys, &w.EnergyUpdatedAt)
	if errors.Is(err, pgx.ErrNoRows) {
		return Wallet{}, fmt.Errorf("%w: wallet for user %d", ErrNotFound, userID)
	}
	if err != nil {
		return Wallet{}, fmt.Errorf("load wallet (read-only): %w", err)
	}
	return w, nil
}

// WalletTokenKinds 是随钱包下发的道具白名单。
//
// 从 `walletTokens` 派生而不是再抄一份名单：两处名单一旦漂移，
// 商店里能买到的东西在钱包里看不到，而**没有任何测试会红**。
//
// 排序只为让下发顺序稳定（客户端落缓存时字节可比对），不承载语义。
var WalletTokenKinds = func() []string {
	out := make([]string, 0, len(walletTokens))
	for k := range walletTokens {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}()

// --- 配置下发 ---

// GameConfig 是客户端一次拉取所需的全部内容。
//
// ⚠️ **Version 与 ServerTime 语义相反，别混**：
//   - `Version` 是**内容哈希**，只在配置内容真的变了才变。
//     客户端据此判断本地缓存还能不能用（见 LoadGameConfig 的注释）。
//   - `ServerTime` 每次请求都可能不同（服务端当时挂钟），
//     客户端拿它校准本地时钟偏移。
//
// 曾经 `Version` 是 `time.Now().Unix() % 100000` —— 每秒都在变，
// 「版本没变就不用刷新」这个判断从来没被实现过。现在是 SHA-256 前 16 位十六进制。
type GameConfig struct {
	Version string `json:"version"`
	// RequireLogin 告诉客户端「本环境要求账号登录」。
	//
	// ⚠️ 它**不在**内容哈希里（version 只覆盖游戏内容），
	// 所以客户端持久化的旧配置副本里这个值可能是过期的。
	// 因此客户端不能只靠它做判断 —— 服务端在 /auth/guest 上还会
	// 硬拦一道（403 login_required），那条才是权威判据。
	// 这个字段只是让客户端**少走一次冤枉路**。
	RequireLogin bool `json:"require_login"`
	// Levels 是**列表摘要**（不含 waves）。
	//
	// 为什么不是 GeneratedLevel：`waves` 占这个字段的 75%（实测 93,338 字节），
	// 而客户端只有「防线挑战的标准战场」一处要它 —— 那一处走
	// `GET /api/v1/levels/:id` 按需取。详见 domain.LevelSummary 的注释。
	Levels    []domain.LevelSummary  `json:"levels"`
	Enemies   []domain.SeedEnemy     `json:"enemies"`
	Skills    []domain.SeedSkill     `json:"skills"`
	Composite []domain.SeedSkill     `json:"composite_skills"`
	Recipes   []domain.SeedRecipe    `json:"recipes"`
	Equipment []domain.SeedEquipment `json:"equipment"`
	Gems      []domain.SeedGem       `json:"gems"`
	Qualities []QualityInfo          `json:"gem_qualities"`
	Skins     []domain.SeedSkin      `json:"skins"`
	Mastery   []domain.MasteryFamily `json:"mastery_families"`
	Reactions []domain.ReactionSpec  `json:"reactions"`
	Chapters  []ChapterInfo          `json:"chapters"`
	RatingW   domain.RatingWeights   `json:"rating_weights"`
	// ScoreRules 是分数规则。客户端引擎的加分逻辑必须用这一份，
	// 不能自己硬编码 500/5000/100 —— 漂移了星级就会与实际表现不符，
	// 而两端各自都「自洽」，没有任何测试会发现。
	ScoreRules domain.ScoreRules `json:"score_rules"`
	// DropRates 是掉落表（2026-10-21 P4-6）。
	//
	// 此前它只在服务端，客户端**不知道通关会返还 5 点体力** ——
	// 于是选关页显示「体力消耗 6」，实际净消耗是 1。
	// 玩家看到的数与实际付出的数不是一回事。
	DropRates domain.DropRates `json:"drop_rates"`
	// SkillRules 是技能升级规则（等级上限 / 每级伤害系数 / 费用基数）。
	//
	// 客户端的升级按钮要显示费用与「已满级」，战斗要按等级缩放伤害，
	// 所以这三个数**必须**下发而不是各端硬编码。
	// 照 ScoreRules 的先例：Go 侧是唯一定义点，客户端 `DEFAULT_SKILL_RULES`
	// 只是离线兜底，由 TestSkillRulesMatchServerContract 守卫两者不漂移。
	SkillRules domain.SkillRules `json:"skill_rules"`
	// Season 是当前启用赛季的静态信息（t369）：没有启用赛季时省略。
	// 剩余时间**不**下发（会每秒变版本），客户端用 ServerTime 自己算。
	Season     *SeasonInfo `json:"season,omitempty"`
	ServerTime time.Time   `json:"server_time"`
}

// SeasonInfo 是 /config 里的赛季静态信息。StartsOn/EndsOn 是业务日（Asia/Shanghai）的
// YYYY-MM-DD；窗口是 [starts_on 00:00, ends_on+1 00:00)。
type SeasonInfo struct {
	Code     string `json:"code"`
	Name     string `json:"name"`
	StartsOn string `json:"starts_on"`
	EndsOn   string `json:"ends_on"`
	Enabled  bool   `json:"enabled"`
}

// QualityInfo 是宝石品质信息。
type QualityInfo struct {
	Name  string `json:"name"`
	Count int    `json:"affix_count"`
	Mult  int64  `json:"mult"`
}

// ChapterInfo 是章节元信息（客户端地图页用）。
type ChapterInfo struct {
	ID        int    `json:"id"`
	Name      string `json:"name"`
	Start     int    `json:"start_level"`
	End       int    `json:"end_level"`
	Terrain   string `json:"terrain_kind"`
	BossEnemy int    `json:"boss_enemy_id"`
}

// LoadGameConfig 组装配置下发包。
//
// 一次全量下发而非多次增量：实测未压缩 **167,124 字节**（163 KB），
// 其中 `levels` 一个字段就占 123,717 字节（74%）。
// 一次请求比七次增量更简单也更快，且关卡数据变化不频繁。
//
// ⚠️ 这里原来写的是「压缩后约 60KB」—— **那个数字是错的**（实测 163KB），
// 而且「压缩后」指的是压缩前就已存在的 JSON 体积，不是 gzip 之后的。
// 现已按实测数字改写，量级由 `internal/httpapi` 的
// `TestConfigVolumeIsKnown` 守着。
//
// 传输侧由 `middleware/compress` 兜住：gzip 后 23,964 字节（14.3%）。
//
// ## 第 150 轮：`version` 从「每秒都变的时间戳」改成「内容哈希」
//
// 原实现是 `int(time.Now().Unix() % 100000)`，于是：
//
//  1. 它**从不稳定**，客户端无法据此判断「内容变没变」；
//  2. 客户端**根本不读它**（`store/game.ts` 的 `loadConfig()` 只有
//     `if (config.value) return` 这个内存内缓存，`config.version` 全仓库零引用）——
//     也就是说「版本没变就不用刷新」这个判断从来没被实现过；
//  3. 配置里还有 `server_time: time.Now()`，两次响应本来就不相同。
//
// 现在三件事一起做了（只做 a 是「只写不读」，还会给最热的端点
// 加上「marshal 167KB + 哈希」的每请求 CPU，所以这里连缓存一起做）：
//
//	a. `version` = 静态内容的 SHA-256 前 16 位十六进制（哈希时
//	   `version`/`server_time` 取零值，天然被排除）；
//	b. 静态部分进程内只组装一次（`staticConfig`）——
//	   原来每个请求都重跑 `GenerateAllLevels()`，那是白花的 CPU；
//	c. 客户端把配置**持久化**（`uni.setStorageSync`）并按 version 比对，
//	   条件请求见 `httpapi.getConfig` 的 `?if_version=`。
//
// 返回的 GameConfig 是**浅拷贝**：slice 头指向缓存里的同一批数据。
// 因此调用方必须把它当只读（`/config` 的 handler 只 marshal）。
// 若将来有调用方要改配置内容，必须先改成深拷贝 —— 否则会污染缓存，
// 而且症状是「配置在运行中慢慢变了」，极难排查。
func (s *Service) LoadGameConfig(ctx context.Context) GameConfig {
	cfg := s.gameConfig(ctx)
	// 唯一每请求不同的字段：服务端当时挂钟，客户端拿它校准本地时钟偏移。
	cfg.ServerTime = time.Now()
	// ⚠️ 这一条**依赖实例**（config 里来的开关），所以不能放进 staticConfig
	// —— 那个 OnceValue 是全局静态的，与 Service 实例无关。
	cfg.RequireLogin = s.Cfg().PlayerLoginRequired
	return cfg
}

// gameConfig 组装不含每请求字段（ServerTime/RequireLogin）的配置。
// D1 表权威后关卡摘要来自 levels 表；读库失败且无缓存时退回纯生成器，
// 保持 /config「绝不失败」的历史约定。
func (s *Service) gameConfig(ctx context.Context) GameConfig {
	base := staticConfig()
	var gen uint64
	if s.levelAuthority != nil {
		levels, g, err := s.levelAuthority.summaryLevelsWithGen(ctx)
		gen = g
		if err == nil && len(levels) > 0 {
			base.Levels = levels
		}
	}
	// 赛季是动态数据：读失败时按「无赛季」降级（客户端看不到赛季区），
	// 与其它可选配置一致，不让 /config 整体 500。
	season, seasonErr := s.CurrentSeason(ctx)
	if seasonErr != nil {
		season = nil
	}
	seasonKey := ""
	if season != nil {
		base.Season = &SeasonInfo{
			Code:     season.Code,
			Name:     season.Name,
			StartsOn: season.StartsOn.Format("2006-01-02"),
			EndsOn:   season.EndsOn.Format("2006-01-02"),
			Enabled:  season.Enabled,
		}
		seasonKey = fmt.Sprintf("%d|%s|%s|%s|%s", season.ID, season.Code, season.Name,
			season.StartsOn.Format("2006-01-02"), season.EndsOn.Format("2006-01-02"))
	}
	// #773：技能 name/descr 可由后台改表，但 /config 原本只用静态生成器且 version 不变。
	// 这里叠加 DB 文案，并把技能文案指纹纳入 memo key/version 输入，保证修改后客户端能感知。
	skills, composites, skillDocKey := s.loadSkillDocOverlay(ctx, base.Skills, base.Composite)

	// 关卡快照代次不变 ⇒ 摘要与内容版本都不变，直接复用上次结果。
	s.configMemo.mu.Lock()
	if s.configMemo.valid && s.configMemo.gen == gen && s.configMemo.seasonKey == seasonKey && s.configMemo.skillDocKey == skillDocKey {
		base.Levels = s.configMemo.levels
		base.Skills = s.configMemo.skills
		base.Composite = s.configMemo.composite
		base.Version = s.configMemo.version
		s.configMemo.mu.Unlock()
		return base
	}
	s.configMemo.mu.Unlock()

	base.Skills = skills
	base.Composite = composites
	// 关卡内容进入版本哈希：运营改表后 version 变化，客户端按 if_version
	// 能拿到新的 /config；哈希本身仍排除 version/server_time 两个易变字段。
	// ⚠️ staticConfig() 自带一份旧的 content hash；configVersionHash 的契约是
	// 「调用点 Version/ServerTime 必须为零值」，所以哈希前先清掉旧 Version，
	// 否则算的是「含旧哈希的哈希」，与置零后的内容哈希永远对不上。
	base.Version = ""
	version := configVersionHash(base)

	s.configMemo.mu.Lock()
	s.configMemo.valid = true
	s.configMemo.gen = gen
	s.configMemo.seasonKey = seasonKey
	s.configMemo.skillDocKey = skillDocKey
	s.configMemo.levels = base.Levels
	s.configMemo.skills = base.Skills
	s.configMemo.composite = base.Composite
	s.configMemo.version = version
	s.configMemo.mu.Unlock()

	base.Version = version
	return base
}

func (s *Service) loadSkillDocOverlay(ctx context.Context, baseSkills, baseComposite []domain.SeedSkill) ([]domain.SeedSkill, []domain.SeedSkill, string) {
	type skillDoc struct {
		name  string
		descr string
	}
	docs := map[int]skillDoc{}
	// 无 DB 的纯静态配置 Service（如 /config 压缩单测）不得因读技能文案而崩溃。
	if s.pool == nil || s.pool.Raw() == nil {
		return baseSkills, baseComposite, ""
	}
	rows, err := s.pool.Query(ctx, `SELECT id, name, descr FROM skills`)
	if err != nil {
		return baseSkills, baseComposite, ""
	}
	defer rows.Close()
	for rows.Next() {
		var id int
		var name, descr string
		if err := rows.Scan(&id, &name, &descr); err != nil {
			return baseSkills, baseComposite, ""
		}
		docs[id] = skillDoc{name: name, descr: descr}
	}
	if rows.Err() != nil {
		return baseSkills, baseComposite, ""
	}
	if len(docs) == 0 {
		return baseSkills, baseComposite, ""
	}
	apply := func(in []domain.SeedSkill) []domain.SeedSkill {
		out := append([]domain.SeedSkill(nil), in...)
		for i := range out {
			if d, ok := docs[out[i].ID]; ok {
				out[i].Name = d.name
				out[i].Descr = d.descr
			}
		}
		return out
	}
	outSkills := apply(baseSkills)
	outComposite := apply(baseComposite)
	// 指纹只包含可被后台改动的 name/descr（按 id 排序），避免把整份静态配置重复哈希。
	ids := make([]int, 0, len(docs))
	for id := range docs {
		ids = append(ids, id)
	}
	sort.Ints(ids)
	h := fnv.New64a()
	for _, id := range ids {
		d := docs[id]
		fmt.Fprintf(h, "%d\x00%s\x00%s\x00", id, d.name, d.descr)
	}
	return outSkills, outComposite, fmt.Sprintf("%x", h.Sum64())
}

// gameConfigMemo 是 gameConfig 的记忆化槽位（零值可用）。
// gen 来自关卡快照代次；不匹配就重算并覆盖。
type gameConfigMemo struct {
	mu    sync.Mutex
	valid bool
	gen   uint64
	// seasonKey 是赛季静态信息的指纹：赛季改了也要重算版本（gen 只看关卡）。
	seasonKey string
	// skillDocKey 是 DB skills.name/descr 的指纹：后台改技能文案后 /config 版本必须变化（#773）。
	skillDocKey string
	levels      []domain.LevelSummary
	skills      []domain.SeedSkill
	composite   []domain.SeedSkill
	version     string
}

// staticConfig 是 /config 的静态部分，进程内只组装一次。
//
// 它 99% 的内容与请求无关（100 关由 LCG 生成 + 22 敌人 + 42 技能
// + 18 配方 + 18 装备 + 8 宝石 + 6 皮肤 + 96 专精节点 + 5 反应），
// 而 /config 是最热的端点（每次冷启动一次，H5 刷新页面也是）。
// 原来每个请求都重新生成一遍 —— 那是纯浪费。
//
// 用 `sync.OnceValue` 而不是 `Service` 的字段：本函数一次库都不查、
// 一个配置项都不读，是**全局静态数据**，与 Service 实例无关。
// 挂在字段上还得处理「Service 被拷贝时 Once 被一起拷」的问题。
var staticConfig = sync.OnceValue(func() GameConfig {
	cfg := GameConfig{
		Levels: domain.SummarizeAll(domain.GenerateAllLevels()),
		// ⚠️ 分数规则必须下发，不能让客户端自己写死
		ScoreRules: domain.DefaultScoreRules(),
		// 平衡缩放在这里统一应用（见 content.go 的 EnemyHpScale /
		// SkillProjectileScale）。客户端引擎读到的就是缩放后的数值，
		// 而 content.go 的数据表保留可读的基准值。
		// ⚠️ 任何新的下发路径都必须用 Scale* 而不是直接引用 Seed*。
		Enemies:    domain.ScaleAllEnemies(),
		Skills:     domain.ScaleAllSkills(),
		Composite:  domain.ScaleAllCompositeSkills(),
		Recipes:    domain.SeedRecipes,
		Equipment:  domain.SeedEquipmentList,
		Gems:       domain.SeedGems,
		Skins:      domain.SeedSkins,
		Mastery:    domain.AllMasteryFamilies(),
		Reactions:  domain.AllReactionSpecs(),
		RatingW:    domain.DefaultRatingWeights(),
		SkillRules: domain.DefaultSkillRules(),
		// 2026-10-21（P4-6）：掉落表随 config 下发，
		// 客户端才能算出「通关净消耗多少体力」（成本 - 通关返还）。
		DropRates: domain.DefaultDropRates(),
	}
	for _, q := range domain.GemQualities {
		cfg.Qualities = append(cfg.Qualities, QualityInfo{q.Name, q.Count, q.Mult})
	}
	for _, c := range domain.AllChapters() {
		cfg.Chapters = append(cfg.Chapters, ChapterInfo{
			ID: c.ID, Name: c.Name, Start: c.StartLevel, End: c.EndLevel,
			Terrain: c.TerrainKind, BossEnemy: c.BossEnemyID,
		})
	}
	// 内容哈希：Version 与 ServerTime 都还是零值，所以「哈希时排除它们」
	// 这件事由零值天然完成，不需要额外构造一份剔除后的拷贝。
	cfg.Version = configVersionHash(cfg)
	return cfg
})

// ConfigVersion 返回 /config 的内容版本（304 条件请求的判定值）。
func (s *Service) ConfigVersion(ctx context.Context) string { return s.gameConfig(ctx).Version }

// configJSONCache 是 /config 序列化字节的缓存位（零值可用）。
//
// R66 审计：`prefix` / `suffix` 只被读取，输出缓冲每次新建（`ConfigJSON`
// 里 append 到新切片），不存在对共享字节的就地写入。
type configJSONCache struct {
	mu           sync.Mutex
	requireLogin bool
	version      string
	// prefix 以 `"server_time":"` 结尾；suffix 以值的收尾引号开头。
	prefix, suffix []byte
}

// buildConfigJSONParts 把 /config 的序列化输出在 **server_time 的值**处切开。
// 这是 /config 唯一每请求不同的字节区（Version/RequireLogin 由缓存键覆盖）。
func (s *Service) buildConfigJSONParts(ctx context.Context, requireLogin bool) (prefix, suffix []byte, err error) {
	cfg := s.gameConfig(ctx)
	cfg.RequireLogin = requireLogin
	// ServerTime 零值：占位内容不重要，只为让 MarshalJSON 把值区写进字节流。
	body, err := json.Marshal(cfg)
	if err != nil {
		return nil, nil, fmt.Errorf("marshal game config: %w", err)
	}
	const marker = `"server_time":"`
	i := bytes.Index(body, []byte(marker))
	if i < 0 {
		// fail-loud：GameConfig 的形状变了（字段改名/自定义 MarshalJSON），
		// 切分点失效 —— 宁可每次全量序列化也不能下发错字节。
		return nil, nil, fmt.Errorf("marshal game config: server_time 字段未找到")
	}
	valStart := i + len(marker)
	closeIdx := bytes.IndexByte(body[valStart:], '"')
	if closeIdx < 0 {
		return nil, nil, fmt.Errorf("marshal game config: server_time 值未闭合")
	}
	return body[:valStart], body[valStart+closeIdx:], nil
}

// ConfigJSON 返回 /config 的完整 JSON 字节（第 11 轮）。
//
// # 为什么缓存序列化字节
//
// /config 的响应体实测 167KB：此前**每次请求**都 json.Marshal 一遍
// （大量的关卡/敌人/技能数组，纯 CPU + 分配），而内容里随请求变的
// 只有 server_time 一个字段。序列化结果在 (version, requireLogin)
// 不变时是同一份字节 —— 在 server_time 值处把字节流切成 prefix/suffix
// 缓存起来，每请求只需拼上当前时间戳（json.Marshal(time.Now()) 与
// 全量序列化走同一条 time.Time MarshalJSON 路径，格式逐字节一致）。
//
// # 失效
//
//   - version 变（内容哈希，随静态内容变化）→ 重建；
//   - requireLogin 变（配置热加载可切）→ 重建；
//   - 进程重启 → version 全新，天然重建。
//
// 字节不变性由 TestConfigJSONBytesMatchesStructMarshal 钉住：缓存拼装
// 的输出必须与 json.Marshal(LoadGameConfig()) 逐字节相同。
func (s *Service) ConfigJSON(ctx context.Context) ([]byte, error) {
	rl := s.Cfg().PlayerLoginRequired
	cfg := s.gameConfig(ctx)
	version := cfg.Version

	s.configJSON.mu.Lock()
	if s.configJSON.prefix == nil || s.configJSON.requireLogin != rl || s.configJSON.version != version {
		prefix, suffix, err := s.buildConfigJSONParts(ctx, rl)
		if err != nil {
			s.configJSON.mu.Unlock()
			return nil, err
		}
		s.configJSON.requireLogin = rl
		s.configJSON.version = version
		s.configJSON.prefix = prefix
		s.configJSON.suffix = suffix
	}
	prefix, suffix := s.configJSON.prefix, s.configJSON.suffix
	s.configJSON.mu.Unlock()

	stamp, err := json.Marshal(time.Now())
	if err != nil {
		return nil, fmt.Errorf("marshal server time: %w", err)
	}
	// 手写的容量提示 `len(prefix)+len(stamp)-2+len(suffix)` 在极端长度下会
	// 回绕成负数（CodeQL: Size computation for allocation may overflow），
	// 而 `-2` 本身也让它看起来可能为负。slices.Concat 按各段实际长度分配，
	// 输出字节与原来的 prefix + stamp[1:len-1] + suffix 完全相同。
	return slices.Concat(prefix, stamp[1:len(stamp)-1], suffix), nil
}

// configVersionHash 对配置内容取内容哈希。
//
// `GameConfig.Version` 与 `ServerTime` 在调用点都必须是零值 ——
// 它们是唯一随时间变的两个字段，零值即「被排除」。
//
// ⚠️ 这个函数是 `version` 语义的全部：一旦有人在里面加入
// 时间戳/随机数/指针地址，「版本没变就不用刷新」立刻失效，
// 而失效方式是**客户端永远拿到新版本**（性能回归）。
// `TestConfigVersionIsStableAndContentDerived` 分别钉住这两半边。
func configVersionHash(cfg GameConfig) string {
	// 取 16 位十六进制而不是全文：64 位空间下，配置内容从「发布一次」
	// 变成「不同」的概率可以忽略；而短版本号在日志/客户端缓存里可读。
	// 判断口径是**字符串全等**，所以位数短不影响正确性。
	sum := sha256.Sum256(mustMarshalJSON(cfg))
	return hex.EncodeToString(sum[:8])
}

// orEmptyMap 把 nil map 换成空 map。
//
// ## 为什么需要它
//
// `json.Marshal(map[string]int(nil))` 返回 `[]byte("null")`，
// 存进 jsonb 列就是 jsonb `null`（注意不是 SQL NULL）。
//
// 而 jsonb `null` 有两个实际危害（都实测过）：
//
//  1. `null <> '{}'::jsonb` 在 SQL 里求值为 **NULL 而不是 true**，
//     所以 `WHERE reactions_used <> '{}'` 会**静默排除**这些行。
//     实测 58 行里 8 行（13.8%）的反应分布没进后台看板。
//  2. `jsonb_each_text(jsonb 'null')` 直接**报错**
//     （「不能在非对象上调用」），任何 JSONB 聚合 SQL 都会崩。
//
// 空 map 序列化成 `{}`，两条都不会发生，且语义完全正确
// （「本局没用到任何反应」就是 `{}`）。
func orEmptyMap(m map[string]int) map[string]int {
	if m == nil {
		return map[string]int{}
	}
	return m
}

// orEmptySlice 把 nil slice 换成空 slice（`[]` 而不是 `null`）。
//
// 理由同 orEmptyMap。
func orEmptySlice[T any](s []T) []T {
	if s == nil {
		return []T{}
	}
	return s
}

// marshalJSON 是带错误传播的 JSON 编码辅助。
func marshalJSON(v any) ([]byte, error) {
	b, err := json.Marshal(v)
	if err != nil {
		return nil, fmt.Errorf("marshal json: %w", err)
	}
	return b, nil
}
