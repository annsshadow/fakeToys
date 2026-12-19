// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// Package config 从环境变量读取运行时配置，提供开发环境默认值。
package config

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
	"sync/atomic"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// overlay 是**配置文件覆盖层**（nil = 只读环境变量）。
//
// # 为什么需要它
//
// 本服务的配置全部来自环境变量，而运行中的进程**改不了自己的环境**
// —— 于是「SIGHUP 重读配置」在纯环境变量模型下是空操作，热加载会变成
// 一场表演（运维以为生效了，其实什么都没变）。要让热加载真的成立，
// 必须有一个进程能重新读的**文件**来源。
//
// 用法：`CONFIG_FILE` 指向一个扁平 JSON（键名与环境变量同名），
// 启动时读一次，SIGHUP 时重读。文件里出现的键**覆盖**同名环境变量；
// 没出现的键仍走环境变量。
//
// 空字符串按「未设置」处理（与 env* 辅助函数既有的 `TrimSpace != ""` 口径
// 一致），所以把某个键写成 "" 等于回退到环境变量。
var overlay atomic.Pointer[map[string]string]

// rawEnv 读一个配置键：覆盖层优先，其次环境变量。
//
// 覆盖层里的**空值视为未设置**（与 env* 辅助函数既有的 `TrimSpace != ""`
// 口径一致）：否则把某个键写成 "" 会得到「配置为空」而不是「回退」，
// 而后者才是运维改配置时想要的语义。
func rawEnv(key string) string {
	if m := overlay.Load(); m != nil {
		if v, ok := (*m)[key]; ok && strings.TrimSpace(v) != "" {
			return v
		}
	}
	return os.Getenv(key)
}

// ApplyOverlay 安装配置文件覆盖层。传 nil 或空 map 即清除。
//
// 并发安全：整体替换指针，读方永远看到一份完整覆盖层。
func ApplyOverlay(m map[string]string) {
	if len(m) == 0 {
		overlay.Store(nil)
		return
	}
	cp := make(map[string]string, len(m))
	for k, v := range m {
		cp[k] = v
	}
	overlay.Store(&cp)
}

// OverlaySnapshot 返回当前覆盖层的副本（nil = 没有覆盖）。
//
// 用途只有一个：重载失败时把覆盖层回滚到上一次成功的那一份 ——
// 否则「读到了坏文件」会留下一个半生效的覆盖层，比直接失败更难看懂。
func OverlaySnapshot() map[string]string {
	m := overlay.Load()
	if m == nil {
		return nil
	}
	cp := make(map[string]string, len(*m))
	for k, v := range *m {
		cp[k] = v
	}
	return cp
}

// LoadFile 读取扁平 JSON 配置文件（键名与环境变量同名）。
//
// 只接受**标量值**：嵌套对象/数组一律报错而不是猜一个序列化形式 ——
// 猜错的形状会在某个 envList 上静默变成「一个元素」，而配置错误本该
// 在启动时就吵起来（AGENTS #11 fail loud）。
func LoadFile(path string) (map[string]string, error) {
	raw, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("读配置文件 %s: %w", path, err)
	}
	var parsed map[string]any
	if err := json.Unmarshal(raw, &parsed); err != nil {
		return nil, fmt.Errorf("解析配置文件 %s（需要扁平 JSON 对象）: %w", path, err)
	}
	out := make(map[string]string, len(parsed))
	for k, v := range parsed {
		switch val := v.(type) {
		case string:
			out[k] = val
		case bool:
			out[k] = strconv.FormatBool(val)
		case float64:
			// JSON 只有一种数字：整数值不带小数点，避免 "1.000000" 这种
			// 进 Atoi 失败后静默回退默认值。
			if val == math.Trunc(val) && math.Abs(val) < 1e15 {
				out[k] = strconv.FormatInt(int64(val), 10)
			} else {
				out[k] = strconv.FormatFloat(val, 'f', -1, 64)
			}
		case nil:
			out[k] = ""
		default:
			return nil, fmt.Errorf("配置文件 %s 的键 %q 不是标量（%T）：配置只支持扁平键值", path, k, v)
		}
	}
	return out, nil
}

// BusinessTimeZone 是**业务日界的唯一时区来源**（R92）。
//
// 「今天」= 该时区的自然日。任务周期、签到、每日限购、防御挑战次数、
// 运营看板的「今日」全部必须指向同一个自然日，否则玩家会在
// 「任务已刷新、商城还没刷新」这类半翻页状态里被算错。
//
// 之所以收敛到一处而不是散在各处：此前 Go 用 `time.Local`
// （容器里常为 UTC）、PG 用会话时区（默认 Asia/Shanghai），
// 两者在北京时间 00:00–08:00 差一天 —— 同一个自然日可以签到两次。
//
// ⚠️ 唯一来源是 domain.BusinessTimeZone（埋点的日界归一也在 domain 里，
// 两处各写一份字面量时改一处另一处不跟着变、也不报错）。
// 这里只转发；改业务时区 = 改 domain 的那个常量。
// 它引用的地方：service 的 periodStart、store 的会话时区默认值、
// stats SQL 的显式时区、domain.TelemetryDay。
const BusinessTimeZone = domain.BusinessTimeZone

// Config 是后端全部运行时配置。所有敏感项（数据库口令、JWT 密钥、微信 AppSecret）
// 只从环境变量读取，仓库内不保存任何真实值。
type Config struct {
	Addr     string
	Env      string // dev / prod
	LogLevel string

	DatabaseURL    string
	DBMaxConns     int32
	DBMinConns     int32
	DBConnLifetime time.Duration
	// DBConnIdleTime 是连接空闲回收时间（0 = 用 pgx 默认 30m）。
	DBConnIdleTime time.Duration
	// DBStatementTimeout 是单条 SQL 的服务端执行上限（0 = 不限）。
	// 详见 store.Open 的注释。
	DBStatementTimeout time.Duration
	// DBLockTimeout 是**等待任何一把锁**的预算（R94，默认 2s，0 = 不限）。
	//
	// # 为什么单独一个，而不是复用 statement_timeout
	//
	// `statement_timeout` 计量的是「整条语句从发出到结束」—— 它要够大，
	// 才能容下正常的慢查询（看板聚合、大导出，默认 30s）。
	// 而「等一把锁」在正常情况下应当**几乎为零**：等待说明别人正在持锁
	// 写同一行/同一张表，那本身就是故障形态（R89 F2 实测：锁 users 15s，
	// 241 个请求挂起 p95=15032ms）。
	//
	// 用同一个 30s 上限去管锁等待，等于故障期每个请求都要挂 30s 才终局，
	// 远超客户端 10s 超时 —— 终局来时客户端早已断开，503 无人接收。
	//
	// 所以锁等待单独给 2s 预算：
	//   - 正常短事务持锁毫秒级，2s 是正常等待的 ~3 个数量级；
	//   - 2s < 客户端 10s 超时，503 + Retry-After 返回时客户端还活着；
	//   - 超时错误码 57014（lock_timeout 与 statement_timeout 同码），
	//     R67 的 IsTransientDependency 已映射为 503，错误路径零改动。
	//
	// ⚠️ 迁移不经过这个预算（R103）：`store.Migrate` 使用独立的迁移连接池，
	// 显式 `lock_timeout=0`，迁移结束即关闭；这里的 2s 只约束运行期请求。
	DBLockTimeout time.Duration
	// DBAcquireTimeout 是从池里**等一条连接**的上限（R90，默认 5s，
	// 必须为正）——不含语句执行时间（那是 DB_STATEMENT_TIMEOUT 的事）。
	//
	// # 依据（不是拍脑袋）
	//
	// 正常负载下 Acquire 排队几乎为零：R90 实测 20 并发抢 10 连接的
	// 全链路 p99=61ms（含执行与调度噪声）。5s 是正常 p99 的 ~80 倍，
	// 只有真故障（慢锁/慢查询占满池）才会触达；同时 5s < 客户端
	// 典型超时（小程序 10s+），503 + Retry-After 返回时客户端还活着、
	// 来得及按 R67 契约重试。
	//
	// ⚠️ **设得太短会把正常突发变成假失败**：合法流量让池打满时，
	// 排队超过阈值的请求会拿到 503，客户端重试放大流量——比挂起更糟。
	// 阈值与「正常排队 p99」之间必须留数量级余量，调小之前先看
	// R90 台账的实测分布。
	//
	// ⚠️ 不设上限（R89 F2 实测）时，池耗尽的请求挂起时长完全由故障
	// 持有时间决定（20/241 个请求挂起 15.0s、p95=15032ms），且挂起
	// 期间没有任何一层掐断。
	DBAcquireTimeout time.Duration
	// ExportMaxConcurrency 是同一时刻允许执行的 CSV 导出数量（默认 2）。
	// 单次导出最多物化 10 万行、独占一条池连接最长 DBStatementTimeout，
	// 不限并发时几个大导出就能吃满连接池与内存，把普通玩家请求拖垮。
	ExportMaxConcurrency int
	// ExportWait 是导出排队等槽位的上限（默认 3s）。
	// 排不上返回 503 export_busy（可重试），而不是无限期挂住请求。
	ExportWait time.Duration
	// ExportMaxBytes 是单次 CSV 导出允许物化的**字节**上限（默认 64 MiB，
	// 0 = 不限）。
	//
	// 行数上限（10 万行）挡不住单行很大或行宽不均的表：100k 行 × 每行 1KB
	// 就是 100MB，而导出是全量物化进内存后再写响应，进程会被几次并发导出
	// 直接打爆。字面上「没超过行数上限」而实际已经 OOM，是行数上限覆盖不到
	// 的盲区；超过字节预算时返回 413 export_too_large（可分类），而不是
	// 静默截断或等 OOM。
	ExportMaxBytes int
	// DBTimeZone 是连接会话时区（第 90 轮新增）。
	// 详见 Config.DBTimeZone 的注释。
	DBTimeZone       string
	MigrationsOnBoot bool

	// MigrateTimeout 是**一次启动迁移过程**的总预算（R103，默认 0 = 不限）。
	//
	// # 为什么必须与启动 ctx 分开
	//
	// 修前 `cmd/api` 把启动 ctx（60s，用于连库/探测）直接传给
	// `db.Migrate`，于是任何超过 60s 的合法迁移都会被砍断，报成
	// `context deadline exceeded`；而 60s 内被 `DB_LOCK_TIMEOUT`(2s) 砍断的
	// DDL 又报成 55P03。两种「超时」与「SQL 写错」在日志里难以分辨
	// （R103 实测两条原始错误都贴着 timeout 标签，见台账）。
	//
	// 迁移是**部署动作**，不是请求：它的合理耗时由数据量（大表回填）
	// 决定，只能由运维显式给预算，不能沿用请求/启动的阈值。
	//
	// 默认 0 = 不限：任何固定默认值（哪怕 1h）都会在更大的回填上重演
	// 同一类缺陷。需要兜底时设 `MIGRATE_TIMEOUT=30m` 这类值；
	// 不限意味着「迁移卡住不会自动退出」，这是把控制权交还给运维的
	// 明确取舍，不是遗漏。
	MigrateTimeout time.Duration

	JWTSecret  string
	AccessTTL  time.Duration
	RefreshTTL time.Duration

	// ShareSignKey 是分享码 HMAC 签名密钥（t386）。
	//
	// 空默认：分享是可选功能，未配置时分享端点 fail-loud（不静默用弱密钥）。
	// 真值只从 SHARE_SIGN_KEY 环境注入，仓库内不保存任何实际值（AGENTS.md）。
	ShareSignKey string

	// ShareCodeTTLDays 是分享码有效期天数（t517），默认 domain.ShareCodeTTLDefaultDays=30。
	// <=0 关闭过期判断（兼容旧码/测试档）；从 SHARE_CODE_TTL_DAYS 注入。
	ShareCodeTTLDays int

	// 微信登录：AppID / AppSecret 未配置时登录走游客通道，
	// /api/v1/auth/wechat 返回 501 而不是静默失败（fail loud）。
	WechatAppID     string
	WechatAppSecret string
	WechatEndpoint  string

	// CORSAllowOrigins 是允许跨域访问的来源白名单。
	//
	// ⚠️ 语义与「空 = 全放行」**相反**：
	//
	//   - dev 且未设置   → `*`（前后端不同端口，必须放行）
	//   - prod 且未设置  → **一条 CORS 头都不发**（等价只允许同源）
	//
	// 取反向默认值的理由：本项目不用 cookie 存凭证（纯 Bearer 头），
	// 所以 `*` 眼下**不构成**带凭证的跨域读 —— 把它报成严重漏洞是错的。
	// 真正的风险是「将来有人加了 cookie 登录」，那时 `*` 立刻变成全站沦陷，
	// 且没有任何东西会提醒。所以默认取安全的一侧，
	// 需要跨域（后台与 H5 不同域名）就显式配置 —— 那是一个需要人做的决定。
	CORSAllowOrigins []string

	// SettleRecomputeMode 是服务端重算的处置档位：off / shadow / enforce。
	//
	// ⚠️ 默认 **enforce**，这是刻意的，也是本轮改过一次的地方。
	//
	// 第一版默认值定的是 `off`，理由是「引擎会漂移，enforce 会误伤」。
	// 现有测试立刻把它打红了 —— `replay_skills_e2e_test.go` 断言伪造的
	// `replay_skills` **必须**被拒。而那条校验早就在生产上跑着。
	//
	// 那个理由把两类重算混为一谈了：
	//
	//   - 整局引擎（尚未移植）：不符**有歧义**，可能是漂移 → 所以要先 shadow。
	//   - S 段 replay_skills（已在跑）：不符**无歧义**就是作弊 —— 服务端与
	//     客户端读同一份 DB 数据，中间没有第二个实现，不存在「算错」这一说。
	//
	// 对第二类默认 off 等于**新装部署出厂即关闭反作弊校验**。
	// 「尚未启用的功能」和「已在运行的防护」不能共用一个默认值。
	//
	// 所以：默认 enforce（保持现状），引擎接进来时再**主动**切到 shadow 观察。
	// 「先观察再收紧」是接入引擎时的动作，不是新装部署的默认状态。
	//
	// 切档**不需要发版**：改环境变量重启即可。
	SettleRecomputeMode string

	// SettleSlowMs 是慢结算日志阈值（毫秒，R80；0=关闭日志，聚合仍记）。
	SettleSlowMs int

	// RateLimitScale 按比例缩放全部限流阈值（R82；默认 1.0=不缩放）。
	//
	// # 为什么存在
	//
	// 两个正当用途：
	//   1. 压测/SLO 基线测量：要测的是**路径本身**的延迟，不是限流阈值。
	//      阈值是编译期 var（R72 为了让 e2e 改小而选 var），运行中的
	//      二进制改不了 —— 没有缩放开关时，压测打出的全是 429，
	//      延迟样本被错误响应污染。
	//   2. 运维临时放宽：可预期的突发（活动、开服高峰）期间临时上调，
	//      过后调回 1.0 —— 这是需要人做的决定，所以走显式环境变量。
	//
	// ⚠️ 它不是「关闭限流」：合法范围钳在 [0.01, 100000]，0 或负数
	// 回退 1.0。上限为什么这么大：压测单 IP 闭环 QPS 可达数千
	// （RT 3ms × 20 并发 ≈ 6600/s），per-IP 60/分 × 100000 才压得住 ——
	// 上限防的是手滑多打零，不是安全边界（本 env 只在显式设置时生效，
	// 生产默认 1.0；压测口径见 cmd/playertest 文件头）。
	RateLimitScale float64

	// 战斗结算上限校验
	BattleTokenTTL    time.Duration
	MinBattleDuration time.Duration

	// 离线收益
	// OfflineCapHours 是离线（挂机）收益的累计上限（小时）。
	// 2026-10-31（新一轮第 7 轮）起由 OfflineReward 端点消费。
	OfflineCapHours int

	// OfflineCoinPerHour 是离线（挂机）收益的每小时金币速率
	// （2026-10-31 新一轮第 7 轮）。
	//
	// 收益按「距上次领取经过的时长」结算（在线挂机也累计，领取时清零），
	// 上限由 OfflineCapHours 约束。默认每小时 600 金币：12 小时上限
	// 7200 金币，约等于每日任务+签到的半天产出，作为挂机收益不破坏经济。
	OfflineCoinPerHour int

	// DashboardCacheTTL / LeaderboardCacheTTL 是看板与榜单的进程内缓存有效期
	// （2026-10-23）。
	//
	// # 为什么这两个端点是「可以旧 30 秒」的
	//
	//   - 看板：运营看的是趋势与异常，30 秒前的数字不改变任何决策；
	//     而它每次要跑 9 段全表聚合（5 个 COUNT(*)、14 桶 DAU、100 关漏斗）。
	//   - 榜单：玩家看的是名次，15 秒的陈旧不会有人察觉；
	//     而它是 `level_stars JOIN users` 的全表 GROUP BY。
	//
	// # 为什么用环境变量而不是写死
	//
	// 设成 `0` 即**关闭缓存**（`ttlCache.get` 对 `ttl <= 0` 恒不命中）。
	// 排查「数字为什么不动」时第一件事就是关掉它 —— 那必须是运维能做、
	// 且不需要发版的动作。
	DashboardCacheTTL   time.Duration
	LeaderboardCacheTTL time.Duration

	// SignInCalendarCacheTTL 是签到日历预览的进程内缓存有效期
	// （2026-10-30 实质优化第 17 轮）。
	//
	// `sign_in_calendar` 是 seeder 写入的**静态配置**（后台没有修改入口），
	// 每次签到页打开都查一次库是纯浪费。60 秒 TTL 完全够；
	// 设成 `0` 即关闭缓存（排查时与其它缓存同一条命令）。
	SignInCalendarCacheTTL time.Duration

	// AnnouncementsCacheTTL 是公告列表的进程内缓存有效期
	// （2026-10-31 实质优化第 22 轮）。
	//
	// 公告是**公开端点**（无鉴权），每次首页首屏都会拉取；
	// 而公告由运营人工发布，变化频率极低。30 秒 TTL 完全够，
	// 设成 `0` 即关闭缓存（排查时与其它缓存同一条命令）。
	AnnouncementsCacheTTL time.Duration

	// ShopCacheTTL 是商城商品列表静态部分的进程内缓存有效期
	// （2026-10-31 新一轮第 6 轮）。
	//
	// `shop_items` 是 seeder 写入的配置表（后台仅有低频的运营修改入口），
	// 每次打开商店页都重新查一遍是纯浪费。30 秒 TTL 完全够；
	// 设成 `0` 即关闭缓存（排查时与其它缓存同一条命令）。
	ShopCacheTTL time.Duration

	// TasksCacheTTL 是任务配置静态部分的进程内缓存有效期
	// （2026-10-31 新一轮第 8 轮）。
	//
	// `tasks` 是 seeder 写入的**纯静态配置**（后台没有修改入口），
	// 任务页（签到/任务/兑换同页）每日高频打开，每次重新读配置表是浪费。
	// 60 秒 TTL 完全够；设成 `0` 即关闭缓存（排查时与其它缓存同一条命令）。
	TasksCacheTTL time.Duration

	// EconomyCacheTTL 是后台经济流水页的进程内缓存有效期
	// （2026-10-31 新一轮第 28 轮）。
	//
	// `AdminEconomy` 每次打开都要对 `wallet_flows`（全游戏增长最快的表）
	// 做一次全表聚合（GROUP BY reason/currency）。运营看经济页是低频操作，
	// 30 秒 TTL 完全够；设成 `0` 即关闭缓存（排查时与其它缓存同一条命令）。
	EconomyCacheTTL time.Duration

	// AdminUsersCountCacheTTL 是后台玩家列表 total 的进程内缓存有效期
	// （2026-11-03 第 61 轮）。
	//
	// # 为什么单独缓存这个 total
	//
	// `/admin/users` 的列表 SQL 实测只要 0.14ms，而 `COUNT(*)` 在 100 万
	// users 上要 32ms（并行 index-only 扫描）—— 20 并发下 p95 136ms，
	// 延迟几乎全部来自这个计数。它每次翻页都重算一次，且翻页本身不会
	// 改变总数，属于纯重复计算。
	//
	// # 为什么允许旧 5 秒
	//
	// total 是分页基准，不是账务数字：5 秒前少算/多算一个新注册用户，
	// 运营的翻页与筛选判断不受影响。**它不会长期漂移**：每个缓存项都有
	// 硬 TTL，到期必然重新 COUNT(*)；`0` 关闭缓存后每次都是真值。
	// 这与「永久漂移的计数器」是两回事，后者才是假数。
	//
	// 缓存按**完整筛选条件**分键（关键词/日期/游客/最后登录/需核查），
	// 键数量上限 64，超限整表清空（只造成一次未命中，不会返回错值）。
	AdminUsersCountCacheTTL time.Duration

	// 默认管理员（仅在 admin_users 为空时引导创建）
	BootstrapAdminUser string
	BootstrapAdminPass string

	// PlayerLoginRequired 开启「玩家必须用账号密码登录」。
	//
	// 缺省关闭：H5/小程序走游客通道（每设备一个游客号，凭证在 localStorage）。
	// 打开后：
	//
	//   - `POST /api/v1/auth/guest` 直接 403（code=login_required）——
	//     连**浏览器里缓存的旧客户端**也建不出新的游客号；
	//   - 启动时引导创建一个共享测试账号（用户名/口令与运营超管一致）。
	//
	// # 为什么服务端也要拦，而不是只改客户端
	//
	// 只改客户端的话，「每个浏览器一个号、测试数据散在各处」这个老问题
	// 会在**看起来已经修好**之后继续存在 ——
	// 因为浏览器里还缓存着旧 bundle，它照样调 /auth/guest 建新号。
	// 服务端开关是唯一能让「开关一拧，所有客户端立刻一致」的地方。
	//
	// # 为什么共享账号的口令与超管一致是**运维选择**而不是模型要求
	//
	// 数据模型上两者完全独立（`users` vs `admin_users`，令牌 kind 不同）。
	// 让它们共用一套口令只是省掉「再记一套测试凭据」，
	// 代价是这个登录端点同时成为**超管口令的爆破面** ——
	// 所以它的限流比游客建号严得多（见 middleware.go 的 playerLoginLimit）。
	PlayerLoginRequired bool

	// MetricsEnabled 打开 `GET /metrics`（Prometheus 文本格式，当前暴露
	// 看板/榜单缓存命中/未命中计数）。默认**关**。
	//
	// 为什么默认关而不是默认开：指标端点虽只含非敏感计数，但「多一个
	// 公开端点就多一个面」，而缓存命中率对**运维**有意义、对公网无意义。
	// 所以由运维显式打开（并配反向代理只放行内网/抓取端）—— 这是一个
	// 需要人做的决定，与 CORS 白名单同一条纪律。
	MetricsEnabled bool
	// SeasonEnabled 是赛季框架的应用级总开关（t369），默认**关**。
	//
	// 双闸：本开关 AND `seasons.enabled`（库里那一行）。任一为假时
	// /config 不下发 season、/tasks?scope=season 返回空列表，现网行为不变。
	// 默认关的理由同 MetricsEnabled：新玩法面要先由运营显式打开。
	SeasonEnabled bool
	// OTLPEndpoint 是 OTLP/OTel 导出端点；空串表示不上报（默认）。
	// C11 纪律：仓库内只保存配置的"形状"，真实端点由部署环境通过
	// OTEL_EXPORTER_OTLP_ENDPOINT 注入；normalizeOTLPEndpoint 只放行 http(s)，
	// 仓库里绝不写真实域名或 IP。
	OTLPEndpoint string

	// PprofAddr 非空时在该地址（建议 `127.0.0.1:6060`）启动一个**独立**的
	// pprof server（net/http/pprof），与主 API 端口分离；默认空 = 不启动。
	//
	// 用独立回环地址而不是挂在主 app 上：profiling 端点绝不该走到公网面，
	// 而主端口是对外的。默认不启动，需要抓 CPU/堆火焰图时由运维显式开。
	PprofAddr string
}

func env(key, def string) string {
	if v := strings.TrimSpace(rawEnv(key)); v != "" {
		return v
	}
	return def
}

func envInt(key string, def int) int {
	if v := strings.TrimSpace(rawEnv(key)); v != "" {
		if n, err := strconv.Atoi(v); err == nil {
			return n
		}
	}
	return def
}

// envFloat 读浮点环境变量，非法值回退默认（与 envInt 同口径）。
func envFloat(key string, def float64) float64 {
	if v := strings.TrimSpace(rawEnv(key)); v != "" {
		if f, err := strconv.ParseFloat(v, 64); err == nil {
			return f
		}
	}
	return def
}

// normalizeOTLPEndpoint 只接受 http(s):// 开头的 OTLP 端点或空串（=不上报）。
// 空串/非法 scheme 一律回退空串：宁可"没配置不上报"，也不把误配值当端点。
// 纯函数、无网络副作用，便于无真实端点时单测（C11 禁止真值入库）。
func normalizeOTLPEndpoint(v string) string {
	v = strings.TrimSpace(v)
	if v == "" {
		return ""
	}
	if strings.HasPrefix(v, "http://") || strings.HasPrefix(v, "https://") {
		return v
	}
	return ""
}

// envInt32 带范围裁剪：envInt 返回平台 int（64 位），直接 int32 截断会让
// 越界值（如 DB_MAX_CONNS=99999999999）静默回绕成负数/错值，超界一律回退默认。
func envInt32(key string, def int32) int32 {
	n := envInt(key, int(def))
	if n < math.MinInt32 || n > math.MaxInt32 {
		return def
	}
	return int32(n)
}

// envList 读一个逗号分隔的环境变量列表，逐项去空白、丢空项。
//
// # 为什么不能直接 strings.Split 后全塞进去
//
// `CORS_ALLOW_ORIGINS="https://a.com, https://b.com"` 是最自然的写法，
// 第二项会带上前导空格。而 CORS 的 `Origin` 请求头**绝不含空格**，
// 于是那一项永远匹配不上 —— 表现为「配了白名单但某个域名还是被拒」，
// 排查时很难想到是空格。
//
// 丢空项的另一个理由：`"a,,b"` 与 `"a, ,b"` 不该产生空字符串来源，
// 否则中间件里 `allowSet[""] = true` 会让「无 Origin 头」的请求
// 命中白名单分支。
func envList(key string) []string {
	raw := strings.TrimSpace(rawEnv(key))
	if raw == "" {
		return nil
	}
	var out []string
	for _, p := range strings.Split(raw, ",") {
		if p = strings.TrimSpace(p); p != "" {
			out = append(out, p)
		}
	}
	return out
}

func envBool(key string, def bool) bool {
	if v := strings.TrimSpace(rawEnv(key)); v != "" {
		if b, err := strconv.ParseBool(v); err == nil {
			return b
		}
	}
	return def
}

func envDuration(key string, def time.Duration) time.Duration {
	if v := strings.TrimSpace(rawEnv(key)); v != "" {
		if d, err := time.ParseDuration(v); err == nil {
			return d
		}
	}
	return def
}

// envDurationStrict 用于「写错必须启动失败」的键（R90 DB_ACQUIRE_TIMEOUT）：
// 未设置时取 def，设置但无法解析时返回 0（由 Validate 拒绝并点名），
// **不静默回落到默认值**——把 5s 敲成 "5" 或 "5秒" 会让防护悄悄失效。
func envDurationStrict(key string, def time.Duration) time.Duration {
	v := strings.TrimSpace(rawEnv(key))
	if v == "" {
		return def
	}
	d, err := time.ParseDuration(v)
	if err != nil {
		return 0
	}
	return d
}

// Load 组装配置。生产环境（Env=prod）下若 JWT 密钥或数据库 DSN 仍为默认值，
// 直接 panic —— 宁可启动失败，也不要用可预测的密钥上线。
func Load() Config {
	cfg := Config{
		Addr:     env("ADDR", ":8080"),
		Env:      env("APP_ENV", "dev"),
		LogLevel: env("LOG_LEVEL", "info"),

		DatabaseURL:    env("DATABASE_URL", "postgres://postgres@127.0.0.1:5432/laiyipao?sslmode=disable"),
		DBMaxConns:     envInt32("DB_MAX_CONNS", 10),
		DBMinConns:     envInt32("DB_MIN_CONNS", 2),
		DBConnLifetime: envDuration("DB_CONN_LIFETIME", time.Hour),
		DBConnIdleTime: envDuration("DB_CONN_IDLE_TIME", 30*time.Minute),
		// 默认 30s：足够覆盖现有导出（10 万行）与看板聚合，又能在
		// 「某条查询写坏了」时把连接释放出来，而不是拖垮整池。
		DBStatementTimeout: envDuration("DB_STATEMENT_TIMEOUT", 30*time.Second),
		DBLockTimeout:      envDuration("DB_LOCK_TIMEOUT", 2*time.Second),
		DBAcquireTimeout:   envDurationStrict("DB_ACQUIRE_TIMEOUT", 5*time.Second),
		// 导出并发默认 2：给 10 条池连接里的普通请求留足余量。
		ExportMaxConcurrency: envInt("EXPORT_MAX_CONCURRENCY", 2),
		ExportWait:           envDuration("EXPORT_WAIT", 3*time.Second),
		// 64 MiB：10 万行 × 约 600 字节的常见宽度仍在上限内；
		// 超过说明筛选范围过宽或行内容异常，直接 413 比 OOM 好。
		ExportMaxBytes:   envInt("EXPORT_MAX_BYTES", 64<<20),
		DBTimeZone:       env("DB_TIMEZONE", BusinessTimeZone),
		MigrationsOnBoot: envBool("MIGRATIONS_ON_BOOT", true),
		// 0 = 不限（见 MigrateTimeout 的注释：固定默认值会重演 R103）。
		MigrateTimeout: envDuration("MIGRATE_TIMEOUT", 0),

		JWTSecret:    env("JWT_SECRET", "dev-only-insecure-secret-change-me"),
		AccessTTL:    envDuration("ACCESS_TTL", 2*time.Hour),
		RefreshTTL:   envDuration("REFRESH_TTL", 30*24*time.Hour),
		ShareSignKey: env("SHARE_SIGN_KEY", ""),
		// 默认 30 天 = domain.ShareCodeTTLDefaultDays；一致性由 config 测试钉住。
		ShareCodeTTLDays: envInt("SHARE_CODE_TTL_DAYS", 30),

		WechatAppID:     env("WECHAT_APP_ID", ""),
		WechatAppSecret: env("WECHAT_APP_SECRET", ""),
		WechatEndpoint:  env("WECHAT_ENDPOINT", "https://api.weixin.qq.com/sns/jscode2session"),

		CORSAllowOrigins: envList("CORS_ALLOW_ORIGINS"),

		BattleTokenTTL:    envDuration("BATTLE_TOKEN_TTL", 30*time.Minute),
		MinBattleDuration: envDuration("MIN_BATTLE_DURATION", 15*time.Second),

		SettleRecomputeMode: env("SETTLE_RECOMPUTE_MODE", "enforce"),

		// R80：结算慢日志阈值（毫秒）。500ms 约等于「玩家开始感知卡顿」的一半，
		// 低于它不打日志（噪声），达到它说明某分段已经值得归因。
		// 0 = 关闭慢结算日志（聚合统计不受影响）。
		SettleSlowMs: envInt("SETTLE_SLOW_MS", 500),

		RateLimitScale: envFloat("RATE_LIMIT_SCALE", 1.0),

		OfflineCapHours:    envInt("OFFLINE_CAP_HOURS", 12),
		OfflineCoinPerHour: envInt("OFFLINE_COIN_PER_HOUR", 600),

		// 30s / 15s / 60s：见字段注释里的取舍。0 = 关闭缓存。
		DashboardCacheTTL:       envDuration("DASHBOARD_CACHE_TTL", 30*time.Second),
		LeaderboardCacheTTL:     envDuration("LEADERBOARD_CACHE_TTL", 15*time.Second),
		SignInCalendarCacheTTL:  envDuration("SIGNIN_CALENDAR_CACHE_TTL", 60*time.Second),
		AnnouncementsCacheTTL:   envDuration("ANNOUNCEMENTS_CACHE_TTL", 30*time.Second),
		ShopCacheTTL:            envDuration("SHOP_CACHE_TTL", 30*time.Second),
		TasksCacheTTL:           envDuration("TASKS_CACHE_TTL", 60*time.Second),
		EconomyCacheTTL:         envDuration("ECONOMY_CACHE_TTL", 30*time.Second),
		AdminUsersCountCacheTTL: envDuration("ADMIN_USERS_COUNT_CACHE_TTL", 5*time.Second),

		BootstrapAdminUser: env("BOOTSTRAP_ADMIN_USER", "admin"),
		BootstrapAdminPass: env("BOOTSTRAP_ADMIN_PASS", "admin12345"),

		PlayerLoginRequired: envBool("PLAYER_LOGIN_REQUIRED", false),

		MetricsEnabled: envBool("METRICS_ENABLED", false),
		SeasonEnabled:  envBool("SEASON_ENABLED", false),
		OTLPEndpoint:   normalizeOTLPEndpoint(env("OTEL_EXPORTER_OTLP_ENDPOINT", "")),
		PprofAddr:      env("PPROF_ADDR", ""),
	}

	if cfg.Env == "prod" {
		if strings.HasPrefix(cfg.JWTSecret, "dev-only") {
			panic("config: APP_ENV=prod 时必须显式设置 JWT_SECRET")
		}
		if !strings.Contains(cfg.DatabaseURL, "sslmode=") {
			panic("config: APP_ENV=prod 时 DATABASE_URL 必须显式声明 sslmode")
		}
		// ⚠️ 第 67 轮补上这条 —— 它是 prod 守卫**唯一漏掉的密钥**。
		//
		// 上面两条守卫 JWT_SECRET 与 sslmode，而 `BootstrapAdminPass` 与 JWT_SECRET
		// 是同一个函数里的同类默认值（都是"不设就给一个能用的值"），
		// 却被漏掉了。后果不是理论问题：
		//
		//   任何全新 prod 部署（未显式设 BOOTSTRAP_ADMIN_PASS）
		//   首次启动即创建 admin / admin12345
		//
		// 而 `admin12345` 恰好 10 位，**正好通过** `EnsureBootstrapAdmin` 的
		// `len(password) >= 10` 门槛 —— 那个门槛拦不住它。
		//
		// 拿到 admin token 后可做什么（全部是既有端点，无需任何额外漏洞）：
		//   POST /admin/users/:id/grant  给**任意** user_id 发放任意数额货币
		//   封禁任意玩家 / 改商城价格 / 读全部战报与钱包
		// 即完整经济系统与封禁体系的接管。
		//
		// 为什么用「显式声明」而不是「够长就行」：
		// 长不等于安全，而默认值本身就是公开的（在 README 与本文件里），
		// 任何人都能查到。用环境变量是否被设置来判定，语义明确且无法误解。
		if rawEnv("BOOTSTRAP_ADMIN_PASS") == "" {
			panic("config: APP_ENV=prod 时必须显式设置 BOOTSTRAP_ADMIN_PASS（默认值 admin12345 是公开的，不能用于生产）")
		}
	}
	return cfg
}

// DevDefaultWarnings 返回「正在使用开发默认凭证」的清单（第 154 轮）。
//
// # 它解决的问题：默认值本身是**公开的**
//
// prod 分支会在缺失配置时 panic（见上面那段），但那要求 `APP_ENV=prod`
// **被设对了**。`APP_ENV` 的默认值是 `dev` —— 于是「忘设 APP_ENV」的部署
// 会安静地拿到：
//
//	JWT_SECRET = dev-only-insecure-secret-change-me  （写在源码与 README 里）
//	BOOTSTRAP_ADMIN_PASS = admin12345                  （同上）
//
// 后果不是「弱口令」而是**无需爆破**：知道签名的密钥就能直接签一枚
// `{uid:1, kind:...}` 的访问令牌，而默认管理员口令是公开字面量。
// 而这一切在启动日志里**没有任何痕迹** —— 它长得和正常启动一模一样。
//
// # 为什么是告警而不是禁止
//
// 因为「新克隆仓库不设任何环境变量也能起来」是被测试锁住的产品决定
// （见 `TestNonProdStillGetsDevelopmentDefaults` 与 README 快速开始）。
// 禁止默认值会让那条路断掉；而静默又让误配置不可见。
// 告警是两者之间唯一诚实的选项：**默认照常可用，但它不再是隐形的**。
//
// # 判据与 prod 守卫**同源**
//
// 刻意复用 prod 分支完全相同的两个判断（`HasPrefix(JWTSecret,"dev-only")`
// 与 `rawEnv("BOOTSTRAP_ADMIN_PASS") == ""`），而不是另写一套
// 「值是否等于默认字面量」。两套判据迟早会分叉，而分叉之后一定是
// 「prod 会 panic，但这里不告警」那种最坏的组合。
//
// ⚠️ 不要为了让这条更「精确」而把默认值提成常量的同时改掉
// `env("BOOTSTRAP_ADMIN_PASS", "admin12345")` 的字面量形态 ——
// `prod_guard_coverage_test.go` 的 AST 扫描只认 BasicLit，
// 换成标识符会让那个环境变量**从敏感清单里静默消失**。
func (c Config) DevDefaultWarnings() []string {
	var out []string
	if strings.HasPrefix(c.JWTSecret, "dev-only") {
		out = append(out, "JWT_SECRET 未显式声明，正在使用本仓库源码里公开的默认密钥 —— "+
			"任何读到它的人都能伪造任意账号（含管理员）的访问令牌")
	}
	if rawEnv("BOOTSTRAP_ADMIN_PASS") == "" {
		out = append(out, "BOOTSTRAP_ADMIN_PASS 未显式声明，正在使用公开默认口令 admin12345 —— "+
			"首次启动会创建 admin/admin12345")
	}
	return out
}

// WechatEnabled 报告微信登录通道是否可用。
func (c Config) WechatEnabled() bool {
	return c.WechatAppID != "" && c.WechatAppSecret != ""
}

// Redacted 返回可安全打印的配置副本（隐藏密钥）。
func (c Config) Redacted() string {
	return fmt.Sprintf(
		"addr=%s env=%s db=%s wechat_enabled=%t access_ttl=%s refresh_ttl=%s",
		c.Addr, c.Env, redactDSN(c.DatabaseURL), c.WechatEnabled(), c.AccessTTL, c.RefreshTTL,
	)
}

func redactDSN(dsn string) string {
	at := strings.LastIndex(dsn, "@")
	scheme := strings.Index(dsn, "://")
	if at < 0 || scheme < 0 || at < scheme {
		return dsn
	}
	creds := dsn[scheme+3 : at]
	if colon := strings.Index(creds, ":"); colon >= 0 {
		creds = creds[:colon] + ":***"
	}
	return dsn[:scheme+3] + creds + dsn[at:]
}
