// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strconv"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"

	"github.com/laiyipao/server/internal/domain"
)

// code2Session 调用微信 jscode2session 换取 openid。
//
// 真实接入需要 AppID/Secret；未配置时 WechatLogin 会先行拒绝，
// 所以这里只在配置完整时才会被调用。
func (s *Service) code2Session(ctx context.Context, code string) (string, error) {
	q := url.Values{}
	q.Set("appid", s.Cfg().WechatAppID)
	q.Set("secret", s.Cfg().WechatAppSecret)
	q.Set("js_code", code)
	q.Set("grant_type", "authorization_code")

	req, err := http.NewRequestWithContext(ctx, http.MethodGet,
		s.Cfg().WechatEndpoint+"?"+q.Encode(), nil)
	if err != nil {
		return "", fmt.Errorf("build wechat request: %w", err)
	}
	reqCtx, cancel := context.WithTimeout(ctx, 8*time.Second)
	defer cancel()

	resp, err := http.DefaultClient.Do(req.WithContext(reqCtx))
	if err != nil {
		return "", fmt.Errorf("call wechat: %w", err)
	}
	defer resp.Body.Close()

	body, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return "", fmt.Errorf("read wechat response: %w", err)
	}

	var payload struct {
		OpenID     string `json:"openid"`
		UnionID    string `json:"unionid"`
		SessionKey string `json:"session_key"`
		ErrCode    int    `json:"errcode"`
		ErrMsg     string `json:"errmsg"`
	}
	if err := json.Unmarshal(body, &payload); err != nil {
		return "", fmt.Errorf("parse wechat response: %w", err)
	}
	if payload.ErrCode != 0 {
		return "", fmt.Errorf("%w: 微信返回 errcode=%d %s", ErrForbidden, payload.ErrCode, payload.ErrMsg)
	}
	if payload.OpenID == "" {
		return "", fmt.Errorf("%w: 微信未返回 openid", ErrForbidden)
	}
	return payload.OpenID, nil
}

// --- 排行榜 ---

// LeaderboardEntry 是一条榜单记录。
type LeaderboardEntry struct {
	Rank      int    `json:"rank"`
	UserID    int64  `json:"user_id"`
	Nickname  string `json:"nickname"`
	AvatarURL string `json:"avatar_url"`
	Score     int64  `json:"score"`
	Detail    string `json:"detail,omitempty"`
}

// leaderboardCacheRows 是缓存里存的行数（也是单次查询取的行数）。
//
// 取 200 与 `limit` 的上界一致。做法是「总是取满 200 行、再按 limit 切片」：
// 这样每个榜只有**一个**缓存条目，不必为 limit=10 / limit=50 各存一份。
// 多取的 150 行是 150 个 `(id,nickname,avatar,score)`，代价可以忽略，
// 换来的是「缓存键只有 kind」这件简单的事。
const leaderboardCacheRows = 200

// Leaderboard 返回指定榜单。
//
// 三种榜单对应三种不同的"强"：战力榜=资源总量，效率榜=技巧，
// 关卡榜=进度。分开排才能让低养成高技巧的玩家也有位置。
//
// # 缓存（2026-10-23）
//
// 三个榜都是 `level_stars JOIN users` 的全表 `GROUP BY` + 排序。
// 玩家每进一次排行页就算一次，而 15 秒的陈旧没人察觉。
// 取舍与关闭方式见 `config.LeaderboardCacheTTL`。
func (s *Service) Leaderboard(ctx context.Context, kind string, limit int) ([]LeaderboardEntry, error) {
	kind = normalizeLeaderboardKind(kind)
	limit = clampLimit(limit, 50, 200)
	all, err := s.leaderboardAll(ctx, kind)
	if err != nil {
		return nil, err
	}
	// R66 审计：返回的切片与缓存共享底层数组，元素是值类型（字符串/整数）。
	// 这里刻意**不深拷贝** 200 条：所有消费方只做 JSON 编码（只读），
	// 而 25k QPS 下每请求复制是可见开销。`append` 安全由三索引切片保证
	// （见 sliceLeaderboard）；对元素就地写入仍属禁用操作。
	return sliceLeaderboard(all, limit), nil
}

// leaderboardAll 取榜单全量（固定 leaderboardCacheRows 行）。
//
// cached 的 kind 走 singleflight —— TTL 到期那一刻的并发未命中只查一次库，
// 不再惊群；未知 kind（不在 leaderboardCache 里）直接查库、不缓存，
// 与旧行为逐字一致。
func (s *Service) leaderboardAll(ctx context.Context, kind string) ([]LeaderboardEntry, error) {
	if c, ok := s.leaderboardCache[kind]; ok {
		return c.getOrLoad(ctx, time.Now(), s.Cfg().LeaderboardCacheTTL, func(ctx context.Context) ([]LeaderboardEntry, error) {
			return s.leaderboardQuery(ctx, kind)
		})
	}
	return s.leaderboardQuery(ctx, kind)
}

// leaderboardQuery 是真正的榜单查询。缓存与单飞逻辑只在上面一层，
// 这样「查什么」与「缓存多久 / 是否单飞」不互相纠缠。
//
// R131：先取「分数前 N 的 user_id」（走物化列上的排名索引，只扫 N 行），
// 再 JOIN users 拿昵称/头像。旧写法把 JOIN 放进排序里，派生榜要排序
// 整个 1M 行聚合结果；现在排序对象固定是 200 行。
func (s *Service) leaderboardQuery(ctx context.Context, kind string) ([]LeaderboardEntry, error) {
	rows, err := s.pool.Query(ctx, `
		WITH top AS (`+leaderboardScoresSQL(kind)+`
			ORDER BY score `+leaderboardOrderSQL(kind)+`, user_id ASC
			LIMIT $1)
		SELECT u.id, u.nickname, u.avatar_url, t.score
		FROM top t JOIN users u ON u.id = t.user_id
		ORDER BY t.score `+leaderboardOrderSQL(kind)+`, t.user_id ASC`, leaderboardCacheRows)
	if err != nil {
		return nil, fmt.Errorf("leaderboard %s: %w", kind, err)
	}
	defer rows.Close()

	out := make([]LeaderboardEntry, 0, leaderboardCacheRows)
	rank := 1
	for rows.Next() {
		var e LeaderboardEntry
		if err := rows.Scan(&e.UserID, &e.Nickname, &e.AvatarURL, &e.Score); err != nil {
			return nil, err
		}
		e.Rank = rank
		rank++
		out = append(out, e)
	}
	if err := rows.Err(); err != nil {
		return nil, err
	}
	return out, nil
}

// sliceLeaderboard 按 limit 截断。
//
// ⚠️ 用的是**三索引切片** `all[:limit:limit]`，不是 `all[:limit]`。
//
// 后者的 cap 仍是 200，于是调用方一旦 `append`，就会写进缓存那份底层数组的
// 第 limit+1 个位置 —— 榜单内容随机变化，且没有任何报错。
// `ttlcache` 的「调用方必须只读」是**口头契约**，编译器不检查；
// 三索引切片把它变成**结构约束**（append 会分配新数组）。
// `TestSliceLeaderboard` 有一条 `cap(got) == limit` 钉住这一点。
func sliceLeaderboard(all []LeaderboardEntry, limit int) []LeaderboardEntry {
	if limit >= len(all) {
		return all[:len(all):len(all)]
	}
	return all[:limit:limit]
}

// leaderboardScoreColumn 是「该榜分数物化在 user_progress 的哪一列 + 参与条件」。
//
// 返回值只可能是字面量（会被拼进 SQL）：**不能**接受任何外部输入。
// 列名与迁移 00028 一一对应：
//
//	power      level_exp             参与条件为空（0 分也在榜上）
//	stage      clear_stage_max       >0 才参与（0 = 从未通关）
//	eff        min_power_clear_ever  >0 才参与（0 = 无成绩）
func leaderboardScoreColumn(kind string) (column, participation string) {
	switch kind {
	case "stage":
		return "clear_stage_max", "clear_stage_max > 0"
	case "efficiency":
		return "min_power_clear_ever", "min_power_clear_ever > 0"
	default: // "power"
		return "level_exp", ""
	}
}

// leaderboardScoresSQL 是「用户 → 该榜分数」的**唯一**定义。
//
// # 为什么抽出来（2026-10-23）
//
// 这一段的三个分支此前**内联在 Leaderboard 里**。加 `/me/rank` 时如果照抄一份，
// 就会出现两份「效率榜取 MIN、其余取 MAX」的实现 —— 而它们只在
// 「排序方向」与「过滤条件」上分叉。分叉之后**症状是静默的**：
// 榜单按 A 规则排、我的名次按 B 规则算，玩家看到「我在榜上第 3，
// 但榜上第 3 不是我」，且没有任何报错。
//
// 现在两个端点共用这一个字符串，排序方向也共用 `leaderboardOrderSQL`。
// 判据由 `TestMyRankMatchesLeaderboardOrder` 钉住（三榜各一次）。
//
// # R131：分数已物化（迁移 00028）
//
// 派生两榜原来每次请求都做 1M 行 GROUP BY（efficiency 名次 316ms、
// total 239ms）。现在分数由迁移在同一事务内维护到 user_progress 两列，
// 这里只做点查/索引范围扫描；口径逐字不变（回填与触发器用同一表达式）。
func leaderboardScoresSQL(kind string) string {
	column, participation := leaderboardScoreColumn(kind)
	sql := `SELECT user_id, ` + column + `::bigint AS score FROM user_progress`
	if participation != "" {
		sql += ` WHERE ` + participation
	}
	return sql
}

// leaderboardOrderSQL 是排序方向。返回值只可能是两个字面量之一 ——
// 它会被拼进 SQL，**不能**接受任何外部输入。
func leaderboardOrderSQL(kind string) string {
	if kind == "efficiency" {
		return "ASC"
	}
	return "DESC"
}

// MyRank 是「我在榜上的位置」（2026-10-23）。
//
// # 它补的是什么
//
// `Leaderboard` 只回前 N 条，而 `rank.vue` 的「是我」高亮**只在前 50 内有效**。
// 未进前 50 的玩家在榜上找不到自己，也不知道总共有多少人 ——
// 这是「有榜单但玩家用不上」的典型形态。
//
// # 为什么是独立端点而不是给 `/leaderboard` 加可选鉴权
//
// `/leaderboard` 是公开端点。给它加「带了 token 就多返回 me」会让同一个
// URL 因请求头不同而返回不同形状 —— 缓存、调试、契约测试都要跟着分叉。
// 独立端点挂在 `/me` 下，鉴权是它的全部意义，不引入隐式分支。
//
// `rank = 0` 表示**无有效成绩**（例如从未通关时的关卡榜）。
// 不能返回 1：那会让「没成绩的人」看起来是榜首。
type MyRank struct {
	Kind  string `json:"kind"`
	Rank  int    `json:"rank"`
	Total int64  `json:"total"`
	Score int64  `json:"score"`
}

// MyRank 计算玩家在指定榜单上的名次。
//
// # 名次口径：必须与 Leaderboard 的列表下标逐字一致
//
// `Leaderboard` 的名次是**行号**（1,2,3…），排序是
// `ORDER BY s.score <dir>, u.id ASC`。所以「优于我」不能只比分数 ——
// 同分时 id 小的排在我前面。
//
// 第一版只比了分数（`s.score > me.score`），于是并列同分的两人
// **都拿到第 1 名**，而列表里一个是第 1、一个是第 2。
// 玩家会看到「我的排名 第 1」而榜上自己高亮在第 2 条 ——
// 效率榜（`MIN(min_power_clear)`）并列极常见，这条不是理论问题。
//
// 现在的判据是**双键**，与 `ORDER BY` 的两列一一对应：
//
//	DESC 榜：s.score > me.score OR (s.score = me.score AND s.user_id < $1)
//	ASC  榜：s.score < me.score OR (s.score = me.score AND s.user_id < $1)
//
// 于是 rank 恒等于「我在完整榜上的下标 + 1」，由
// `TestMyRankMatchesLeaderboardOrder`（含同分用例）钉住。
// normalizeLeaderboardKind 把未知 kind 统一归入 power，保证 Leaderboard 与 MyRank
// 的数据源、缓存键与响应口径一致（#512）。
func normalizeLeaderboardKind(kind string) string {
	if kind != "stage" && kind != "efficiency" {
		return "power"
	}
	return kind
}

func (s *Service) MyRank(ctx context.Context, userID int64, kind string) (MyRank, error) {
	// 与 Leaderboard 同源：分数定义 + 排序方向都不在这里另写一份。
	scores := leaderboardScoresSQL(kind)
	// ⚠️ 未知 kind 必须**规范化**成 power，而不是「用 power 的数据 + 回显原始 kind」。
	// `routes.go` 里同一条纪律：响应里的 type 必须与实际返回的数据是同一件事，
	// 否则调用方会在「日榜」标题下显示战力榜数据且无法察觉。
	kind = normalizeLeaderboardKind(kind)
	cmp := ">"
	if leaderboardOrderSQL(kind) == "ASC" {
		// 效率榜「分数越低越好」，所以优于我 = 比我小
		cmp = "<"
	}
	// 2026-10-31（新一轮第 9 轮）：scores 从 CTE 改为**内联子查询**。
	//
	// 原实现把 `scores` 写成 CTE —— PostgreSQL 会把它**物化**成临时表，
	// 于是 `COUNT(*)` 与名次比较永远在物化结果上全表扫描，
	// `user_progress (level_exp, user_id)` 索引（迁移 00022）根本用不上。
	// 改成 FROM 子查询后，planner 会把无聚合的 power 子查询**拉平**成
	// 直接对表的引用，`level_exp` 上的索引随即可用。
	// 分数定义仍来自 `leaderboardScoresSQL`，没有另写一份。
	//
	// 2026-11-05（第 130 轮）：把一条大 SQL 拆成「分数 / 人数 / 名次」三读。
	//
	// 原实现把 total 也当场算一遍：power 是一次全表 COUNT（1M 行约 40~75ms），
	// 关卡/效率榜是**第二次** GROUP BY（与名次计数那次重复，合计 500~580ms）。
	// 第 130 轮让 total 走进程内缓存；第 131 轮起分数与直方图已物化
	// （迁移 00028），total/名次都变成小表聚合或索引范围计数（各 <2ms），
	// 于是撤销那层缓存 —— 精确且便宜的数没有理由再允许陈旧。
	out := MyRank{Kind: kind}

	// ① 我的分数。无成绩时 rank=0（哨兵），但 total 仍返回真实人数。
	scoreQuery := `SELECT score FROM (` + scores + `) scores WHERE user_id = $1`
	// #733：分数/总人数/名次三次读取必须来自同一快照，否则并发提交会出现 rank>2,total=1。
	// 这里用 REPEATABLE READ 只读事务固定快照；直方图与进度在同一事务内维护，快照内 rank<=total。
	tx, err := s.pool.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.RepeatableRead, AccessMode: pgx.ReadOnly})
	if err != nil {
		return MyRank{}, fmt.Errorf("my rank tx %s: %w", kind, err)
	}
	defer tx.Rollback(ctx)

	err = tx.QueryRow(ctx, scoreQuery, userID).Scan(&out.Score)
	hasScore := true
	switch {
	case errors.Is(err, pgx.ErrNoRows):
		hasScore = false
		out.Score = 0
	case err != nil:
		return MyRank{}, fmt.Errorf("my rank score %s: %w", kind, err)
	}

	// ② 参与人数：直方图求和（≤5000 行，perf 库实测 0.6ms）。
	// R131 起不再走 rankTotalCache：那层缓存是为了躲开 1M 行 COUNT(*)/GROUP BY，
	// 现在这个数本身就是精确的小表聚合（同一事务内维护），再缓存只会引入陈旧。
	var total int64
	if err := tx.QueryRow(ctx,
		`SELECT COALESCE(SUM(cnt),0) FROM leaderboard_score_counts WHERE kind = $1`, kind).Scan(&total); err != nil {
		return MyRank{}, fmt.Errorf("my rank total %s: %w", kind, err)
	}
	out.Total = total
	if !hasScore {
		if err := tx.Commit(ctx); err != nil {
			return MyRank{}, fmt.Errorf("my rank commit %s: %w", kind, err)
		}
		return out, nil
	}

	// ③ 名次：双键口径不变，但两半各走一条便宜路径。
	//   better = 直方图里「分数严格优于我」的各档人数之和（不扫 1M 行）；
	//   tie    = 同分且 user_id 小于我的人数（(score, user_id) 索引范围计数）。
	// 分数快照与直方图在同一事务内维护，读到的两个数始终是同一时点，
	// 因此 rank ≤ total 恒成立，不再需要「用名次兜底 total」的补丁。
	column, participation := leaderboardScoreColumn(kind)
	tieWhere := column + ` = $2 AND user_id < $1`
	if participation != "" {
		tieWhere += ` AND ` + participation
	}
	var better, tie int64
	err = tx.QueryRow(ctx, `
		SELECT
		    (SELECT COALESCE(SUM(cnt),0) FROM leaderboard_score_counts
		      WHERE kind = $3 AND score `+cmp+` $2),
		    (SELECT COUNT(*) FROM user_progress WHERE `+tieWhere+`)`,
		userID, out.Score, kind).Scan(&better, &tie)
	if err != nil {
		return MyRank{}, fmt.Errorf("my rank count %s: %w", kind, err)
	}
	if err := tx.Commit(ctx); err != nil {
		return MyRank{}, fmt.Errorf("my rank commit %s: %w", kind, err)
	}
	out.Rank = int(better+tie) + 1
	return out, nil
}

// MyRedemptionItem 是玩家兑换记录的一行（2026-10-30 实质优化第 21 轮）。
type MyRedemptionItem struct {
	ID        int64          `json:"id"`
	Code      string         `json:"code"`
	Reward    map[string]int `json:"reward"`
	CreatedAt time.Time      `json:"created_at"`
}

// MyRedemptions 返回当前玩家最近的兑换码使用记录。
//
// `redeem_usages` 记录了玩家每次兑换（哪个码、拿到什么、何时），
// 但玩家端只有输入框、没有任何历史入口。这里补上玩家视角的兑换记录。
func (s *Service) MyRedemptions(ctx context.Context, userID int64, limit int) ([]MyRedemptionItem, error) {
	limit = clampLimit(limit, 20, 50)
	rows, err := s.pool.Query(ctx,
		`SELECT ru.id, rc.code, rc.reward, ru.created_at
		 FROM redeem_usages ru
		 JOIN redeem_codes rc ON rc.id = ru.code_id
		 WHERE ru.user_id = $1
		 ORDER BY ru.created_at DESC
		 LIMIT $2`, userID, limit)
	if err != nil {
		return nil, fmt.Errorf("my redemptions: %w", err)
	}
	defer rows.Close()

	out := []MyRedemptionItem{}
	for rows.Next() {
		var it MyRedemptionItem
		var rewardRaw []byte
		if err := rows.Scan(&it.ID, &it.Code, &rewardRaw, &it.CreatedAt); err != nil {
			return nil, fmt.Errorf("scan redemption: %w", err)
		}
		if err := json.Unmarshal(rewardRaw, &it.Reward); err != nil {
			return nil, fmt.Errorf("unmarshal redemption reward: %w", err)
		}
		out = append(out, it)
	}
	return out, rows.Err()
}

// --- 签到 / 离线 / 兑换 / 商店 ---

// SignInResult 是签到结果。
type SignInResult struct {
	Already  bool           `json:"already"`
	DayIndex int            `json:"day_index"`
	Reward   map[string]int `json:"reward"`
	Wallet   Wallet         `json:"wallet"`
}

// SignInCalendarDay 是七日签到日历的一行（第 N 天给什么奖励）。
type SignInCalendarDay struct {
	Day    int            `json:"day_index"`
	Reward map[string]int `json:"reward"`
}

// SignInCalendar 返回服务端权威的七日签到奖励表。
//
// ⚠️ 第 135 轮：客户端此前的 7 天奖励预览是**本地硬编码公式**
// （miniapp signin.vue 的 rewardFor：coin=1000×天、第 3/7 天 gem、第 7 天
// 体力）。它与 seeder 写入 sign_in_calendar 的公式**今天**恰好一致，
// 但那是两份独立定义 —— 运营重灌/调节日历后，客户端预览会静默漂移，
// 与玩家实际拿到的 `SignInResult.Reward` 对不上。
// 故把日历作为权威来源下发，客户端预览改读它。
func (s *Service) SignInCalendar(ctx context.Context) ([]SignInCalendarDay, error) {
	// 2026-10-30（实质优化第 17 轮）：日历是 seeder 写入的静态配置
	// （后台没有修改入口），每次签到页打开都查库是纯浪费。
	// TTL 缓存 + singleflight；0 = 关闭缓存（见 config.SignInCalendarCacheTTL）。
	days, err := s.signInCalendarCache.getOrLoad(ctx, time.Now(), s.Cfg().SignInCalendarCacheTTL, func(ctx context.Context) ([]SignInCalendarDay, error) {
		rows, err := s.pool.Query(ctx,
			`SELECT day_index, reward FROM sign_in_calendar ORDER BY day_index`)
		if err != nil {
			return nil, fmt.Errorf("load sign-in calendar: %w", err)
		}
		defer rows.Close()
		out := []SignInCalendarDay{}
		for rows.Next() {
			var d SignInCalendarDay
			var rewardRaw []byte
			if err := rows.Scan(&d.Day, &rewardRaw); err != nil {
				return nil, err
			}
			if err := json.Unmarshal(rewardRaw, &d.Reward); err != nil {
				return nil, fmt.Errorf("unmarshal sign-in reward day %d: %w", d.Day, err)
			}
			out = append(out, d)
		}
		return out, rows.Err()
	})
	if err != nil {
		return nil, err
	}
	// R66：`Reward` 是 map，缓存值与所有并发请求共享。返回私有副本，
	// 调用方（含 handler 的反射归一化）就地改写时不会污染缓存，
	// 也不会与别人的遍历并发（并发 map 读写在 Go 里是 fatal，不是 panic）。
	return cloneSignInCalendar(days), nil
}

// SignIn 执行每日签到。
//
// 同一天只能签一次：靠 user_sign_ins 的 (user_id, sign_date) 主键保证，
// 不做"先查后写"的两步判断 —— 那是并发下的经典重复领取漏洞。
func (s *Service) SignIn(ctx context.Context, userID int64) (SignInResult, error) {
	res := SignInResult{}
	err := s.DB.Tx(ctx, func(tx pgx.Tx) error {
		var dayIndex int
		var rewardRaw []byte
		if err := tx.QueryRow(ctx,
			`SELECT day_index, reward FROM sign_in_calendar
			 WHERE day_index = (
			   SELECT COALESCE(MAX(day_index), 0) + 1 FROM user_sign_ins WHERE user_id = $1)`,
			userID).Scan(&dayIndex, &rewardRaw); err != nil {
			if err == pgx.ErrNoRows {
				res.Already = true // 七天已签完或今天已签
				return nil
			}
			return err
		}

		// ⚠️ 第 89 轮：日界由 **Go** 单层决定，不再交给 PG 去折算。
		//
		// 原来这里写的是 `time.Now()`，落进 `sign_date DATE` 时由
		// **PG 会话时区**做 timestamptz -> date 的隐式转换。
		// 而「同一天只能签一次」完全靠 `PRIMARY KEY (user_id, sign_date)` 保证，
		// 所以「今天几号」这件事由**两个不同的层**各算一半：
		//
		//	每日任务：Go 的 `periodStart(now, "daily")`（用 `time.Local`）
		//	每日签到：PG 会话时区
		//
		// # 实测（本地环境）
		//
		//	PG session TimeZone = "Asia/Shanghai"   与 Go 本地 +08:00 一致
		//
		// 所以**当前部署下两者一致，这不是正在发生的 bug** ——
		// 但正确性**依赖一条没有任何东西钉住的配置**：
		// 只要 PG 的会话时区是 UTC（托管实例的常见默认值），
		// 签到的「天」就会在北京时间 **08:00** 翻页 ——
		// 同一个自然日可以签两次，而每日任务却还在前一天。
		//
		// # 另一层证据：这段代码原本是打算在 Go 里算的
		//
		// 改前有一行 `today := time.Now().Truncate(24 * time.Hour)`
		// 紧接着 `_ = today` —— 算完就扔。
		//
		// 而 `Truncate` 本身也是 **UTC 对齐**的（它按零时刻起算，忽略 Location），
		// 所以即使当初保留它，得到的也不是「本地零点」。
		// 意图是对的，实现两头都不对。
		//
		// 本轮改用 `periodStart(time.Now(), "daily")` —— 与每日任务同一个函数，
		// 同一个 Location 口径。这样「今天几号」只由一处决定，
		// 而 `sign_date` 存的就是那个 date（不再是 timestamptz）。
		//
		// ⚠️ 必须传**字符串**而不是 time.Time —— 这是本轮的第二步。
		//
		// 我第一版改成 `periodStart(time.Now(), "daily")` 就以为完事了，
		// 结果守卫立刻抓到它仍然是错的：
		//
		//	today = 2026-10-06 00:00:00 +08:00   （Go 本地零点）
		//	pgx 按 timestamptz 发送
		//	PG 用**会话时区**把它折成 DATE：
		//	  会话时区 = Asia/Shanghai -> 2026-10-06  ✅
		//	  会话时区 = UTC           -> 2026-10-05  ❌ 差一天！
		//
		// 也就是说只要传 time.Time，**会话时区仍然在决定日界** ——
		// 我只是把「PG 折算 now()」换成了「PG 折算 Go 的本地零点」，
		// 而后者同样会被会话时区二次偏移。
		//
		// 传 `YYYY-MM-DD` 字符串则完全绕开 timestamptz：
		// PG 只需要把它当字面量写进 DATE 列，不做任何时区换算。
		// 这才是「日界由 Go 单层决定」的真含义。
		// R92：同一个请求只取一次时钟 —— 「签到落在哪一天」与
		// 「每日签到任务推进到哪一天」必须用**同一个时刻**，否则
		// 恰好在午夜翻页时会出现「签到算今天、任务算昨天」。
		now := nowFunc()
		today := periodStart(now, "daily").Format("2006-01-02")
		if _, err := tx.Exec(ctx,
			`INSERT INTO user_sign_ins (user_id, sign_date, day_index, reward) VALUES ($1,$2,$3,$4)`,
			userID, today, dayIndex, rewardRaw); err != nil {
			//
			// ⚠️ 第 115 轮：只有「唯一键冲突」才是「今日已签到」。
			// 修前把 INSERT 的**任何**错误（连接抖断、锁超时、
			// 磁盘满、死锁……）都报成「今日已签到」——
			// 事务回滚、奖励没发，用户却被告知「已签到」，
			// 以为当天领过了，不会重试，7 日奖励静默漏发。
			// 「如实报错」永远比「谎报已签」便宜。
			// 判据落在**错误码**上（23505 = unique_violation），
			// 而不是「跑了没成功就当已签」。
			var pgErr *pgconn.PgError
			if errors.As(err, &pgErr) && pgErr.Code == "23505" &&
				(pgErr.TableName == "user_sign_ins" || pgErr.ConstraintName == "user_sign_ins_pkey") {
				return fmt.Errorf("%w: 今日已签到", ErrForbidden)
			}
			return err
		}

		// ⚠️ 第 91 轮：签到必须推进 `signin` 指标的任务。
		//
		// # 缺陷：任务「每日签到」永远无法推进、永远领不到
		//
		// 种子里有这条任务：
		//
		//	{4, 1, "daily_signin", "完成每日签到", "daily", "signin", …}
		//
		// 而 `bumpTasks` 全仓库**只有一个调用点**（`game.go` 的结算路径），
		// 它传的 metric 只有 4 个：`kills` / `clears` / `reactions` / `max_stage`。
		// **没有 `signin`** —— 于是这条任务的 `progress` 永远是 0，
		// 玩家每天签到、每天都看到它卡在 0/1、永远领不到那 500 金币。
		//
		// # 为什么没被测出来
		//
		// 既有测试都是「造一行 progress 然后 ClaimTask」，
		// **绕过了 bump 这一步** —— 于是「bump 从不发生」这件事完全不可见。
		//
		// 与第 76 轮（周任务 `task_date` 写死 daily）同族：
		// 那次是**找错了行**，这次是**根本没人写那一行**。
		//
		// 守卫：`task_metric_coverage_test.go` —— 种子里出现的每个 metric
		// 都必须在某个 `bumpTasks` 调用点出现。
		if err := s.bumpTasks(ctx, tx, userID,
			map[string]int64{"signin": 1}, now); err != nil {
			return err
		}

		var reward map[string]int
		if err := json.Unmarshal(rewardRaw, &reward); err != nil {
			return err
		}
		deltas := map[string]int64{}
		for k, v := range reward {
			deltas[k] = int64(v)
		}
		if err := s.grantWallet(ctx, tx, userID, deltas, "signin", int64(dayIndex)); err != nil {
			return err
		}
		res.DayIndex = dayIndex
		res.Reward = reward
		return nil
	})
	if err != nil {
		return SignInResult{}, err
	}
	w, err := s.LoadWallet(ctx, userID)
	if err != nil {
		return SignInResult{}, err
	}
	res.Wallet = w
	return res, nil
}

// SignInStatus 是签到页「初始展示」回读到的签到状态（第 141 轮）。
type SignInStatus struct {
	// 本周期已签天数（user_sign_ins 的 MAX(day_index)，没签过为 0）。
	// 客户端用它点亮「已签」天并标出「今天」该是第几天。
	ClaimedCount int `json:"claimed_count"`
	// 今天是否已签（按 SignIn 同一日界口径）。
	SignedToday bool `json:"signed_today"`
	// 今天还能不能签：今日未签 且 七日周期未满。
	CanSign bool `json:"can_sign"`
}

// SignInStatus 返回玩家当前签到状态，供签到页挂载时做**权威**初始展示。
//
// ⚠️ 第 141 轮：修前小程序签到页把 claimedCount=0 / canSign=true 写死，
// 挂载后从不回读 —— 玩家当天已签到（甚至周期已签完）后重进页面，
// 仍显示「今天还没签 / 可领取」，点按钮才吃一个「今日已签到」的错。
// 「今天」的日界口径与 SignIn 完全相同（periodStart(now,"daily") 的 DATE 串），
// 否则两处对「今天几号」的判断会裂开。
func (s *Service) SignInStatus(ctx context.Context, userID int64) (SignInStatus, error) {
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")
	var claimed int
	var signedToday bool
	if err := s.pool.QueryRow(ctx, `
		SELECT COALESCE(MAX(day_index), 0),
		       EXISTS (SELECT 1 FROM user_sign_ins WHERE user_id = $1 AND sign_date = $2)
		FROM user_sign_ins
		WHERE user_id = $1`, userID, today).Scan(&claimed, &signedToday); err != nil {
		return SignInStatus{}, fmt.Errorf("load signin status: %w", err)
	}

	// 周期是否签满：下一行（claimed+1）在日历里不存在即满（与 SignIn 的
	// 「MAX+1 查不到行 → Already」同口径，避免本地再数一个 7）。
	//
	// 2026-10-31（新一轮第 5 轮）：日历行数不再单独查库 ——
	// `SignInCalendar` 已有 TTL 缓存（seeder 静态配置），直接复用其长度，
	// 每次 `GET /signin/status` 少一次 `COUNT(*) FROM sign_in_calendar` 往返。
	// 缓存命中时零查库；未命中时加载整份日历（7 行）也只等于原 COUNT
	// 一次查询的代价，不会更差。
	days, err := s.SignInCalendar(ctx)
	if err != nil {
		return SignInStatus{}, fmt.Errorf("count signin calendar: %w", err)
	}
	cycleLen := len(days)
	return SignInStatus{ClaimedCount: claimed, SignedToday: signedToday, CanSign: !signedToday && claimed < cycleLen}, nil
}

// --- 离线（挂机）收益 ---

// OfflineRewardStatus 是离线收益的查询结果（2026-10-31 新一轮第 7 轮）。
type OfflineRewardStatus struct {
	// Coin 是当前可领取的金币（0 = 还没攒够或刚领过）。
	Coin int64 `json:"coin"`
	// ElapsedHours 是距上次领取已累计的小时数（已按上限封顶）。
	ElapsedHours float64 `json:"elapsed_hours"`
	// CapHours 是累计上限（小时）。
	CapHours int `json:"cap_hours"`
	// LastClaimAt 是上次领取时间。
	LastClaimAt time.Time `json:"last_claim_at"`
}

// offlineRewardFor 按「距上次领取的时长」结算金币，并封顶。
//
// 口径（2026-10-31 新一轮第 7 轮）：`offline_rewards.last_claim_at`
// 是上次领取时刻，收益 = 经过时长 × 每小时速率，**领取时清零**。
// 在线挂机同样累计（GAME_DESIGN 对离线收益的定位就是「挂机产出」）。
// 上限由 `OfflineCapHours` 约束；`OfflineCapHours <= 0` 视为不封顶，
// `OfflineCoinPerHour <= 0` 则恒为 0 收益。
func (s *Service) offlineRewardFor(lastClaimAt time.Time, now time.Time) (coin int64, elapsed time.Duration) {
	elapsed = now.Sub(lastClaimAt)
	// 时钟回拨 / DB now() 领先 Go 时钟时 last_claim_at 可能落在未来，
	// 负时长会让前端展示负金币；按 0 处理（暂无可领收益，也不吞掉已有挂机时间）。
	if elapsed < 0 {
		elapsed = 0
	}
	if cap := s.Cfg().OfflineCapHours; cap > 0 {
		capDur := time.Duration(cap) * time.Hour
		if elapsed > capDur {
			elapsed = capDur
		}
	}
	rate := s.Cfg().OfflineCoinPerHour
	if rate <= 0 {
		return 0, elapsed
	}
	// 整数运算：整秒数 × rate / 3600。
	// 此前走 float64 —— 大数值在双精度下会丢低位精度，金币被悄悄算错；
	// 整数除法的截断误差最多 1，可接受。
	coin = int64(elapsed/time.Second) * int64(rate) / int64(time.Hour/time.Second)
	return coin, elapsed
}

// OfflineRewardStatus 返回当前玩家可领取的离线收益。
//
// 老用户可能没有 `offline_rewards` 行（迁移上线前注册）。
// 第 15 轮起读路径**先 SELECT，缺行才补**：此前每次 GET 都跑
// data-modifying CTE（INSERT ON CONFLICT DO NOTHING）—— 对绝大多数
// 请求那是纯写放大（initNewUser 已保证新号有行，缺行只存在于迁移前
// 注册的极小集合），读路径的 WAL / 行锁 / 元组版本开销归零。
// 补行语义保持幂等（ON CONFLICT DO NOTHING），首次访问仍不报 404。
func (s *Service) OfflineRewardStatus(ctx context.Context, userID int64) (OfflineRewardStatus, error) {
	var lastClaimAt time.Time
	err := s.pool.QueryRow(ctx,
		`SELECT last_claim_at FROM offline_rewards WHERE user_id = $1`, userID).Scan(&lastClaimAt)
	if errors.Is(err, pgx.ErrNoRows) {
		if _, ierr := s.pool.Exec(ctx,
			`INSERT INTO offline_rewards (user_id) VALUES ($1) ON CONFLICT (user_id) DO NOTHING`,
			userID); ierr != nil {
			return OfflineRewardStatus{}, fmt.Errorf("load offline reward: ensure row: %w", ierr)
		}
		if err := s.pool.QueryRow(ctx,
			`SELECT last_claim_at FROM offline_rewards WHERE user_id = $1`, userID).Scan(&lastClaimAt); err != nil {
			return OfflineRewardStatus{}, fmt.Errorf("load offline reward: %w", err)
		}
	} else if err != nil {
		return OfflineRewardStatus{}, fmt.Errorf("load offline reward: %w", err)
	}
	// 与领取路径同一时钟（nowFunc）：结算与落库不能一个用 Go 时钟、一个用 DB 时钟。
	coin, elapsed := s.offlineRewardFor(lastClaimAt, nowFunc())
	return OfflineRewardStatus{
		Coin:         coin,
		ElapsedHours: elapsed.Hours(),
		CapHours:     s.Cfg().OfflineCapHours,
		LastClaimAt:  lastClaimAt,
	}, nil
}

// ClaimOfflineReward 领取离线收益：发金币并清零计时。
//
// 并发安全：事务内 `SELECT ... FOR UPDATE` 锁行 —— 两个并发领取
// 串行化，后到者在锁释放后读到已清零的 last_claim_at，收益为 0，
// 不会重复发奖。
//
// 收益为 0 时**不清零**（玩家离线不足一小时就点领取，不应把已累计的
// 时间吞掉），返回 `{"coin": 0}`。
func (s *Service) ClaimOfflineReward(ctx context.Context, userID int64) (map[string]int64, error) {
	var reward map[string]int64
	err := s.DB.Tx(ctx, func(tx pgx.Tx) error {
		var lastClaimAt time.Time
		err := tx.QueryRow(ctx,
			`SELECT last_claim_at FROM offline_rewards WHERE user_id = $1 FOR UPDATE`, userID).Scan(&lastClaimAt)
		if errors.Is(err, pgx.ErrNoRows) {
			// 老用户首次领取：先补行，再锁。
			if _, ierr := tx.Exec(ctx,
				`INSERT INTO offline_rewards (user_id) VALUES ($1) ON CONFLICT (user_id) DO NOTHING`, userID); ierr != nil {
				return fmt.Errorf("init offline reward: %w", ierr)
			}
			if err := tx.QueryRow(ctx,
				`SELECT last_claim_at FROM offline_rewards WHERE user_id = $1 FOR UPDATE`, userID).Scan(&lastClaimAt); err != nil {
				return fmt.Errorf("lock offline reward: %w", err)
			}
		} else if err != nil {
			return fmt.Errorf("lock offline reward: %w", err)
		}

		// 结算与下面的落库用**同一个时刻**：旧实现这里用 time.Now()、
		// 落库用 DB 的 now()，两钟有偏差时 last_claim_at 会被推到未来，
		// 下一次 elapsed<0 夹成 0，那段时间的挂机收益被吞。
		now := nowFunc()
		coin, _ := s.offlineRewardFor(lastClaimAt, now)
		if coin <= 0 {
			reward = map[string]int64{"coin": 0}
			return nil
		}
		// 发金币（grantWallet 写 wallet_flows，reason=offline_reward）
		if err := s.grantWallet(ctx, tx, userID, map[string]int64{"coin": coin}, "offline_reward", 0); err != nil {
			return err
		}
		if _, err := tx.Exec(ctx,
			`UPDATE offline_rewards SET last_claim_at = $2 WHERE user_id = $1`, userID, now); err != nil {
			return fmt.Errorf("update offline reward: %w", err)
		}
		reward = map[string]int64{"coin": coin}
		return nil
	})
	if err != nil {
		return nil, err
	}
	return reward, nil
}

// Redeem 兑换兑换码。
func (s *Service) Redeem(ctx context.Context, userID int64, code string) (map[string]int, error) {
	var out map[string]int
	err := s.DB.Tx(ctx, func(tx pgx.Tx) error {
		var codeID int
		var rewardRaw []byte
		if err := tx.QueryRow(ctx,
			`SELECT id, reward FROM redeem_codes
			 WHERE code = $1 AND enabled AND (expires_at IS NULL OR expires_at > now())
			   AND used_count < max_uses`, code).Scan(&codeID, &rewardRaw); err != nil {
			if err == pgx.ErrNoRows {
				return fmt.Errorf("%w: 兑换码无效或已用尽", ErrBadInput)
			}
			return err
		}
		// 先占位：唯一键保证一个用户一个码只能用一次
		tag, err := tx.Exec(ctx,
			`INSERT INTO redeem_usages (code_id, user_id) VALUES ($1,$2)
			 ON CONFLICT (code_id, user_id) DO NOTHING`, codeID, userID)
		if err != nil {
			return err
		}
		if tag.RowsAffected() == 0 {
			return fmt.Errorf("%w: 你已经使用过该兑换码", ErrForbidden)
		}
		// ⚠️ 条件 UPDATE + 检查 RowsAffected 才是互斥点。
		//
		// 上面的 `used_count < max_uses` 只是前置 SELECT，在并发下是**无效预检**：
		// N 个并发事务全部在对方提交前读到 used_count=0，于是全部通过。
		// 旧实现是无条件 `used_count = used_count + 1 WHERE id = $1`，
		// 于是 used_count 一路冲过 max_uses，最终靠 redeem_codes 上的
		// CHECK (used_count <= max_uses) 整笔回滚。
		//
		// 资源上没超发，但代价有三个：
		//  1) 客户端收到 SQLSTATE 23514（数据库约束名），而不是"兑换码已被抢完"
		//  2) 一旦有人迁移掉那条 CHECK（它只是"恰好"存在，不是并发设计），立刻变成无限超发
		//  3) 报错信息泄露内部表结构
		//
		// 与 Buy 的 FOR UPDATE、ClaimTask 的 claimed_at IS NULL 是同一个模式：
		// 让数据库的条件写充当互斥量，用 RowsAffected 判断是否真的抢到。
		// R23：条件里必须**重判** enabled/expires_at。上面的 SELECT 只是前置
		// 预检；READ COMMITTED 下，运营在两条语句之间停用/让码到期，旧谓词
		// （只有 used_count < max_uses）仍会放行 → 停用后仍被兑走一次。
		// 把启用状态与过期时间放进同一个条件写，让「停用」对在途兑换也生效。
		tag, err = tx.Exec(ctx,
			`UPDATE redeem_codes SET used_count = used_count + 1
			 WHERE id = $1 AND used_count < max_uses AND enabled
			   AND (expires_at IS NULL OR expires_at > now())`, codeID)
		if err != nil {
			return err
		}
		if tag.RowsAffected() == 0 {
			// 零行有三种原因（抢完 / 停用 / 期间到期）。再读一次当前状态给出
			// 可操作的原因，而不是笼统一句「已被抢完」。
			var enabledNow, expired bool
			var used, maxUses int
			if qerr := tx.QueryRow(ctx,
				`SELECT enabled, (expires_at IS NOT NULL AND expires_at <= now()),
				        used_count, max_uses
				   FROM redeem_codes WHERE id = $1`, codeID).
				Scan(&enabledNow, &expired, &used, &maxUses); qerr == nil {
				switch {
				case !enabledNow:
					return fmt.Errorf("%w: 兑换码已停用", ErrBadInput)
				case expired:
					return fmt.Errorf("%w: 兑换码已过期", ErrBadInput)
				case used >= maxUses:
					return fmt.Errorf("%w: 兑换码已被抢完", ErrBadInput)
				}
			}
			return fmt.Errorf("%w: 兑换码已被抢完", ErrBadInput)
		}
		var reward map[string]int
		if err := json.Unmarshal(rewardRaw, &reward); err != nil {
			return err
		}
		deltas := map[string]int64{}
		for k, v := range reward {
			deltas[k] = int64(v)
		}
		if err := s.grantWallet(ctx, tx, userID, deltas, "redeem", int64(codeID)); err != nil {
			return err
		}
		out = reward
		return nil
	})
	return out, err
}

// ShopItemView 是商城条目。
type ShopItemView struct {
	ID       int            `json:"id"`
	Code     string         `json:"code"`
	Name     string         `json:"name"`
	Category string         `json:"category"`
	Price    map[string]int `json:"price"`
	Payload  map[string]int `json:"payload"`
	Limit    int            `json:"limit_per_day"`
	Bought   int            `json:"bought_today"`
	// Owned 表示当前用户已拥有该商品对应的唯一装备（payload 含 equipment_<id> 时生效）。
	// 非装备商品始终为 false。
	Owned    bool           `json:"owned,omitempty"`
}

// shopItem 是商城条目的**静态部分**（缓存用，不含 per-user 购买数）。
type shopItem struct {
	ID       int            `json:"id"`
	Code     string         `json:"code"`
	Name     string         `json:"name"`
	Category string         `json:"category"`
	Price    map[string]int `json:"price"`
	Payload  map[string]int `json:"payload"`
	Limit    int            `json:"limit_per_day"`
}

// LoadShop 返回商城，附带玩家今日已购次数。
func (s *Service) LoadShop(ctx context.Context, userID int64) ([]ShopItemView, error) {
	// ⚠️ 第 97 轮：`purchase_date` 改由 **Go** 决定，与任务/签到同一个口径。
	//
	// 原来三处都用 `CURRENT_DATE`，由 **PG 会话时区**折算 ——
	// 商城**内部**因此是自洽的，但它与每日任务的日界**不是同一套**：
	//
	//	每日任务：Go 的 `periodStart(now, "daily")`（用 `time.Local`）
	//	商城限购：PG 会话时区
	//
	// 第 90 轮把 PG 会话时区钉成 `Asia/Shanghai`，但**没有钉 Go 那一侧** ——
	// 容器里 `time.Local` 常常是 UTC。
	// 两者不一致时，商城的「今日」与任务的「今日」在不同时刻翻页：
	// 玩家早上 8 点看到任务已刷新，商城却还显示昨天的限购次数。
	//
	// 传**日期字面量**（与第 89 轮签到同一手法）让日界只由一处决定。
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")

	// 2026-10-31（新一轮第 6 轮）：商品静态部分走 TTL 缓存。
	//
	// 原查询对每个商品各做一次关联子查询（`user_purchases` 按
	// user+item+today 计数），还要每次重新读整张 `shop_items` 配置表。
	// `shop_items` 是 seeder 写入的配置（后台仅有低频运营修改），
	// 商品列表拆进缓存（TTL 见 config.ShopCacheTTL，0 = 关闭），
	// 玩家今日已购次数改为**一条分组查询** —— 商品数越多省得越多。
	//
	// ⚠️ 静态列表缓存的是 `shopItem`（无 Bought），per-user 计数绝不缓存。
	items, err := s.shopCache.getOrLoad(ctx, time.Now(), s.Cfg().ShopCacheTTL, func(ctx context.Context) ([]shopItem, error) {
		rows, err := s.pool.Query(ctx, `
			SELECT id, code, name, category, price, payload, limit_per_day
			FROM shop_items WHERE enabled ORDER BY sort_order`)
		if err != nil {
			return nil, fmt.Errorf("load shop: %w", err)
		}
		defer rows.Close()

		out := []shopItem{}
		for rows.Next() {
			var v shopItem
			var priceRaw, payloadRaw []byte
			if err := rows.Scan(&v.ID, &v.Code, &v.Name, &v.Category, &priceRaw, &payloadRaw, &v.Limit); err != nil {
				return nil, err
			}
			// 第 148 轮：fail-loud（AGENTS #11）。price/payload 是 jsonb 经济字段，
			// `_ =` 会把坏数据静默吞成空 map —— 商品显示成「0 金 / 无内容」。
			// 购买路径（Buy）本就 fail-loud，这里列表读侧也应同口径报错，
			// 让坏商品在后台/客户端可见，而不是无声显示成「免费/空包」。
			if err := json.Unmarshal(priceRaw, &v.Price); err != nil {
				return nil, fmt.Errorf("load shop: 商品 %d 的 price 非法 jsonb: %w", v.ID, err)
			}
			if err := json.Unmarshal(payloadRaw, &v.Payload); err != nil {
				return nil, fmt.Errorf("load shop: 商品 %d 的 payload 非法 jsonb: %w", v.ID, err)
			}
			out = append(out, v)
		}
		return out, rows.Err()
	})
	if err != nil {
		return nil, err
	}
	// R66：缓存里的 `Price` / `Payload` 是 map，且被所有并发请求共享。
	// 先克隆成私有副本再拼响应；handler 之后的反射归一化（NormalizeNilSlices）
	// 只写这份副本，缓存对象永远只读（R64 的 fatal 就是这么触发的）。
	items = cloneShopItems(items)

	// 玩家今日已购次数：一条分组查询替代原来每个商品的关联子查询。
	bought := map[int]int{}
	rows, err := s.pool.Query(ctx, `
		SELECT item_id, COUNT(*) FROM user_purchases
		WHERE user_id = $1 AND purchase_date = $2
		GROUP BY item_id`, userID, today)
	if err != nil {
		return nil, fmt.Errorf("load shop bought: %w", err)
	}
	defer rows.Close()
	for rows.Next() {
		var itemID, n int
		if err := rows.Scan(&itemID, &n); err != nil {
			return nil, fmt.Errorf("scan shop bought: %w", err)
		}
		bought[itemID] = n
	}
	if err := rows.Err(); err != nil {
		return nil, fmt.Errorf("scan shop bought: %w", err)
	}

	// #674：唯一装备商品需要向前端暴露“已拥有”状态，避免可购买/推荐误导。
	ownedEquip := map[int]bool{}
	eqIDs := make([]int, 0, 4)
	seenEq := map[int]bool{}
	for _, it := range items {
		for k := range it.Payload {
			if eqID, ok := equipmentPayloadID(k); ok && !seenEq[eqID] {
				seenEq[eqID] = true
				eqIDs = append(eqIDs, eqID)
			}
		}
	}
	if len(eqIDs) > 0 {
		rows, err := s.pool.Query(ctx, `SELECT equipment_id FROM user_equipment WHERE user_id = $1 AND equipment_id = ANY($2)`, userID, eqIDs)
		if err != nil {
			return nil, fmt.Errorf("load shop owned equipment: %w", err)
		}
		defer rows.Close()
		for rows.Next() {
			var eqID int
			if err := rows.Scan(&eqID); err != nil {
				return nil, fmt.Errorf("scan shop owned equipment: %w", err)
			}
			ownedEquip[eqID] = true
		}
		if err := rows.Err(); err != nil {
			return nil, fmt.Errorf("scan shop owned equipment: %w", err)
		}
	}

	out := make([]ShopItemView, 0, len(items))
	for _, it := range items {
		owned := false
		for k := range it.Payload {
			if eqID, ok := equipmentPayloadID(k); ok && ownedEquip[eqID] {
				owned = true
				break
			}
		}
		out = append(out, ShopItemView{
			ID: it.ID, Code: it.Code, Name: it.Name, Category: it.Category,
			Price: it.Price, Payload: it.Payload, Limit: it.Limit,
			Bought: bought[it.ID], Owned: owned,
		})
	}
	return out, nil
}

// Buy 购买商城商品（不带幂等键的老路径）。
//
// 同一请求连发两次会**扣两次钱**，这是 R134-B 实证过的缺陷；
// 需要去重的调用方走 BuyIdem（带 `Idempotency-Key`）。
func (s *Service) Buy(ctx context.Context, userID, itemID int64) (map[string]int, error) {
	var out map[string]int
	err := s.DB.Tx(ctx, func(tx pgx.Tx) error {
		var err error
		out, err = s.buyTx(ctx, tx, userID, itemID)
		return err
	})
	return out, err
}

// BuyIdem 是 Buy 的幂等版本（R134-B）：带 `Idempotency-Key` 时，
// 24h 窗口内同 key 同端点同请求体只执行一次，第二次重放第一次的响应。
//
// # 为什么复用管理端那套 Idempotency-Key，而不是别的两套
//
// 仓库里已有三套互斥机制，但只有这一套能区分「同一请求重试」和
// 「两次合法的重复购买」：
//
//   - 钱包行锁（`user_wallets ... FOR UPDATE`）：只把同一用户的并发
//     购买串行化，**顺序**连发两次照样扣两次；
//   - `redeem_usages UNIQUE (code_id, user_id)`：语义是「这个码只能用
//     一次」，与「不限购商品本来就该能反复买」正好相反 —— 复用会
//     把「防止重复」做成「禁止再次购买」；
//   - `Idempotency-Key`：客户端给的请求级标识，是唯一能表达
//     「这两个请求是同一笔」的信息。两笔不同购买必然带不同的 key。
//
// # endpoint 为什么要拼 userID
//
// 幂等键由客户端生成，不同用户可能生成相同的 key（UUID 概率低，
// 但**不能靠概率做隔离**）。拼上 uid 后每个用户的键空间独立，
// 避免 A 的 key 撞上 B 的 key 而**重放别人的响应**（那是跨用户信息泄露，
// 比重复扣钱严重）。表名 `admin_idempotency_keys` 是 R86 的历史命名，
// 机制本身与调用方无关，这里按同一张表、同一份口径复用。
func (s *Service) BuyIdem(ctx context.Context, userID, itemID int64,
	key, reqHash string) (body []byte, replayed bool, err error) {
	endpoint := fmt.Sprintf("player.shop.buy:%d", userID)
	return s.RunIdempotent(ctx, endpoint, key, reqHash, func(tx pgx.Tx) (any, error) {
		granted, err := s.buyTx(ctx, tx, userID, itemID)
		if err != nil {
			return nil, err
		}
		// 键序与 handler 的 c.JSON 一致（encoding/json 对 map 按键名排序），
		// 保证「带 key 的第一次响应」与「不带 key 的响应」逐字节相同。
		return map[string]any{"granted": granted}, nil
	})
}

// buyTx 是 Buy 的事务体（普通路径与幂等路径共用，避免两份实现漂移）。
func (s *Service) buyTx(ctx context.Context, tx pgx.Tx, userID, itemID int64) (map[string]int, error) {
	// 第 97 轮：与 LoadShop 同一个口径（Go 的日期字面量），见那里的说明。
	today := periodStart(nowFunc(), "daily").Format("2006-01-02")
	var out map[string]int
	var priceRaw, payloadRaw []byte
	var limit int
	if err := tx.QueryRow(ctx,
		`SELECT price, payload, limit_per_day FROM shop_items WHERE id = $1 AND enabled`,
		itemID).Scan(&priceRaw, &payloadRaw, &limit); err != nil {
		if err == pgx.ErrNoRows {
			return nil, fmt.Errorf("%w: 商品 %d", ErrNotFound, itemID)
		}
		return nil, err
	}

	if limit > 0 {
		// 先锁住该用户的钱包行，再做 COUNT。
		//
		// 「SELECT COUNT(*) 再 INSERT」在并发下是**完全无效**的限购：
		// N 个并发事务全部在对方 INSERT 之前读到 bought=0，于是全部放行。
		// shop_firstpay 价格是 {coin: 0}（首充 0 元购），
		// 并发打 20 个请求就能白拿 20 份 gem/coin/energy。
		//
		// 锁 user_wallets 是因为它必然会被本事务后续的 grantWallet 更新，
		// 提前加锁把同一用户的购买串行化，且不引入新的锁顺序分支
		// （所有路径都是先钱包后 purchases）。
		var lockedUID int64
		if err := tx.QueryRow(ctx,
			`SELECT user_id FROM user_wallets WHERE user_id = $1 FOR UPDATE`,
			userID).Scan(&lockedUID); err != nil {
			if errors.Is(err, pgx.ErrNoRows) {
				return nil, fmt.Errorf("%w: 钱包不存在", ErrNotFound)
			}
			return nil, err
		}
		var bought int
		if err := tx.QueryRow(ctx,
			`SELECT COUNT(*) FROM user_purchases
				 WHERE user_id = $1 AND item_id = $2 AND purchase_date = $3`,
			userID, itemID, today).Scan(&bought); err != nil {
			return nil, err
		}
		if bought >= limit {
			return nil, fmt.Errorf("%w: 今日购买次数已达上限 %d", ErrForbidden, limit)
		}
	}

	var price, payload map[string]int
	if err := json.Unmarshal(priceRaw, &price); err != nil {
		return nil, err
	}
	if err := json.Unmarshal(payloadRaw, &payload); err != nil {
		return nil, err
	}

	// 先扣钱再发货，扣钱失败则整体回滚
	deduct := map[string]int64{}
	for k, v := range price {
		if v > 0 {
			deduct[k] = int64(-v)
		}
	}
	if err := s.grantWallet(ctx, tx, userID, deduct, "shop_buy", itemID); err != nil {
		return nil, err
	}

	grant := map[string]int64{}
	for k, v := range payload {
		if v <= 0 {
			continue
		}
		// ⚠️ `gem_instance` 不是货币：它要造一颗**带随机词条的宝石实体**，
		// 走 grantWallet 会被判成「未知货币」而整笔回滚。
		// 宝石此前拿不到，就是因为没有任何路径能发出它。
		if k == gemInstanceKey {
			if _, _, err := s.mintGem(ctx, tx, userID); err != nil {
				return nil, err
			}
			continue
		}
		// 2026-10-21（P4-1）：`equipment_<id>` 也不是货币 ——
		// 它要发一件**具体装备**到 `user_equipment`。
		//
		// 此前 18 件装备里 16 件玩家永远拿不到：既没有获取途径，
		// 商城里也没有对应的商品。装备的**战斗效果**一直存在
		// （base_armor / base_bonus_pct 会被读进攻方），
		// 但玩家碰不到它 —— 那等于没有（KNOWN_LIMITS 第 25 条）。
		if eqID, ok := equipmentPayloadID(k); ok {
			// ⚠️ 2026-10-21（二轮审计 P2）：多份要**显式拒绝**。
			//
			// `user_equipment` 的主键是 `(user_id, equipment_id)` —— 一个人
			// 不能持有同一件装备的两份。所以第 2、3 次 INSERT 全是
			// `ON CONFLICT DO NOTHING` 的静默 no-op：玩家付了 3 份的钱，
			// 只拿到 1 件，而且**不报任何错**。
			//
			// 装备**没有随机性**（不像宝石要 roll 词条），所以「多份」
			// 是一个**产品决策**而不是数据模型问题 —— 在这里显式拒绝，
			// 让运营改 payload 时立刻知道「这件商品不支持多份」。
			if v > 1 {
				return nil, fmt.Errorf("%w: 装备不支持多份（同一部位只能装一件），请把数量设为 1",
					ErrBadInput)
			}
			inserted, err := mintEquipment(ctx, tx, userID, eqID)
			if err != nil {
				return nil, err
			}
			if !inserted {
				// 限购 3 件不等于「可以买 3 次」：装备是永久的，第 2 次插入是
				// 唯一键 no-op，若继续扣款就是「付 N 份钱只得 1 件」。整单回滚。
				return nil, fmt.Errorf("%w: 已拥有装备 %d，不能重复购买（本次未扣款）",
					ErrBadInput, eqID)
			}
			continue
		}
		grant[k] = int64(v)
	}
	if len(grant) > 0 {
		if err := s.grantWallet(ctx, tx, userID, grant, "shop_buy", itemID); err != nil {
			return nil, err
		}
	}
	if _, err := tx.Exec(ctx,
		`INSERT INTO user_purchases (user_id, item_id, purchase_date, price) VALUES ($1,$2,$3,$4)`,
		userID, itemID, today, priceRaw); err != nil {
		return nil, err
	}
	out = payload
	return out, nil
}

// --- 验真（I-6） ---

// VerifyInput 是验真请求。
type VerifyInput struct {
	BattleID   int64  `json:"battle_id"`
	ReplayHash string `json:"replay_hash"`
}

// VerifyResult 是验真结果。
type VerifyResult struct {
	BattleID int64  `json:"battle_id"`
	Expected string `json:"expected_hash"`
	Actual   string `json:"actual_hash"`
	Matched  bool   `json:"matched"`
	LevelID  int    `json:"level_id"`
	// Seed 必须是字符串：int64 超过 2^53 后 JSON number 在 JS 侧解析即失精，
	// 客户端据此重放会拿到不同的种子，算出的哈希必然对不上（I-6 失效）。
	Seed       string `json:"seed"`
	RecordedAt string `json:"recorded_at"`
}

// VerifyReplay 已迁到 verification.go。
//
// 迁移原因：要新增运营侧验真（AdminVerifyReplay），而两条路径必须在
// 「读哪些列、怎么比、往哪张表写」每一个细节上一致 —— 两份实现只要有一处漂移，
// 就会出现「玩家验真和运营验真结论不同」，而这种 bug 极难发现。
// 所以抽成共用的 compareAndRecord，两侧只差「验真人是谁」。

// ReplayInfo 返回复现一局所需的全部信息（供客户端本地重放）。
type ReplayInfo struct {
	BattleID int64 `json:"battle_id"`
	LevelID  int   `json:"level_id"`
	// Seed 用字符串下发：int64 超过 2^53 后 JSON number 在 JS 侧解析即失精，
	// 客户端拿到的种子与库里那个不是同一个数 → 重放必然算不出相同哈希。
	Seed       string    `json:"seed"`
	Level      LevelResp `json:"level"`
	ReplayHash string    `json:"expected_hash"`
	CreatedAt  string    `json:"created_at"`
	// Build 是该局结算时冻结的构筑快照。
	//
	// ⚠️ 这个字段是 I-6 能否成立的关键：回放哈希由「关卡 + 种子 + 构筑」共同决定，
	// 只给关卡和种子而不给构筑，客户端重放出来的哈希必然对不上，
	// 于是所有正常对局都会被判为"不一致"—— 验真机制就成了纯噪音。
	Build map[string]any `json:"build"`
	// CardPicks 每波选中的手牌索引（-1 = 跳过）。
	//
	// ⚠️ 没有它就复现不出原局：选牌会改变后续战斗（技能升格/属性加成/机制词条）。
	// 服务端存的是逗号分隔的紧凑文本，这里解析成数组下发。
	CardPicks []int `json:"card_picks"`
	// ReactionTimeline 是 R15 逐次反应归因，仅作验真辅助对照线索。
	// 它不参与、不覆盖 replay_hash；权威裁定仍只看 replay_hash matched。
	ReactionTimeline domain.ReactionTimeline `json:"reaction_timeline"`
}

// parseReplayReactionTimeline 把 battle_records.reaction_timeline JSONB 转成验真辅助线索。
// R17 诚实空态：NULL / 空字节 / 非法 JSON / events 形状错误 / schema 不符
// 一律返回 schema_version=reaction-timeline-v1 + events=[]，不报错、不反推编造。
// 合法包装对象逐字段读取；截断标记保留原值但仅作展示，不参与验真结论。
func parseReplayReactionTimeline(raw []byte) domain.ReactionTimeline {
	empty := domain.ReactionTimeline{
		SchemaVersion: domain.ReactionTimelineSchemaVersion,
		Events:        []domain.ReactionTimelineEvent{},
	}
	trimmed := strings.TrimSpace(string(raw))
	if trimmed == "" || trimmed == "null" {
		return empty
	}
	var obj struct {
		SchemaVersion string                         `json:"schema_version"`
		Events        []domain.ReactionTimelineEvent `json:"events"`
		Truncated     bool                           `json:"truncated"`
		Total         int                            `json:"total"`
	}
	if err := json.Unmarshal(raw, &obj); err != nil || obj.SchemaVersion != domain.ReactionTimelineSchemaVersion {
		return empty
	}
	if obj.Events == nil {
		obj.Events = []domain.ReactionTimelineEvent{}
	}
	for _, ev := range obj.Events {
		// 结构异常（缺字段/非法值）按空态处理：不把半截数据当线索。
		if ev.Wave < 1 || ev.Tick < 0 || ev.Reaction == "" || ev.EnemyUID < 1 || ev.Damage < 0 {
			return empty
		}
	}
	return domain.ReactionTimeline{
		SchemaVersion: obj.SchemaVersion,
		Events:        obj.Events,
		Truncated:     obj.Truncated,
		Total:         obj.Total,
	}
}

// parseCardPicks 解析逗号分隔的选牌序列。空串表示旧记录没有该字段。
func parseCardPicks(raw string) []int {
	if strings.TrimSpace(raw) == "" {
		return nil
	}
	parts := strings.Split(raw, ",")
	out := make([]int, 0, len(parts))
	for _, p := range parts {
		n, err := strconv.Atoi(strings.TrimSpace(p))
		if err != nil {
			// 容忍脏数据：跳过单个坏值，而不是让整条记录不可用
			continue
		}
		out = append(out, n)
	}
	return out
}

// GetReplay 返回复现信息。
//
// # ⚠️ 第 75 轮：补上归属校验
//
// 原来只有 `WHERE br.id = $1`。`battle_records.id` 是连续 BIGSERIAL，
// 任何注册用户都能遍历，于是任何人都能读走任意一局的
// **完整构筑快照** —— 装备、词缀、技能等级，全都是别人的。
//
// 这条路径比 `VerifyReplay` 泄露得更多：它多返回一个 `build_snapshot`，
// 而 `delete(r.Build, "settle_input")` 只剥掉了结算报文，
// **构筑本身还在**。照抄别人的满级装备 + 关卡 + 种子 + card_picks
// 就是一份「不需要自己打出来的高星战报蓝本」。
//
// # 为什么这不破坏验真的设计
//
// 下一行的注释说「这些数据公开是设计使然（否则无人能验真）」——
// 那句话说的是**数据内容**公开，不是**谁的**战报公开。
// 你验证自己的对局本来就不需要读别人的。
// MyBattleHistoryItem 是玩家战报历史的一行（2026-10-30 实质优化第 19 轮）。
type MyBattleHistoryItem struct {
	ID        int64     `json:"id"`
	LevelID   int       `json:"level_id"`
	Result    string    `json:"result"`
	Stars     int       `json:"stars"`
	Score     int64     `json:"score"`
	Kills     int       `json:"kills"`
	Leaked    int       `json:"leaked"`
	CreatedAt time.Time `json:"created_at"`
	// 2026-10-31（实质优化第 35 轮）：回放哈希，供「从战报进入验真」。
	ReplayHash string `json:"replay_hash"`
}

// MyBattleHistoryPage 是玩家战报历史的一页。
//
// HasMore 由查询实际多返回的一行决定（LIMIT 取 limit+1 再裁掉末行）。
type MyBattleHistoryPage struct {
	Items   []MyBattleHistoryItem
	HasMore bool
}

// MyBattleHistory 返回当前玩家最近的战斗记录。
//
// 玩家打完关卡后没有任何历史战报入口（后台有 `AdminListBattles`，
// 玩家侧只有单条验真/回放端点）。这里补上玩家视角的战绩列表。
func (s *Service) MyBattleHistory(ctx context.Context, userID int64, limit, offset int, result string, cursorArg ...int64) ([]MyBattleHistoryItem, error) {
	p, err := s.MyBattleHistoryPage(ctx, userID, limit, offset, result, cursorArg...)
	if err != nil {
		return nil, err
	}
	return p.Items, nil
}

// MyBattleHistoryPage 与 MyBattleHistory 同一查询，额外返回 HasMore。
//
// cursor（R131 审计 G3）：可选 keyset 游标 = 上一页末行的 id。传 cursor 时
// 忽略 offset：翻页期间新插入的战报 id 更大、被游标排除，不会把旧行挤到
// 下一页造成「同一行跨页重复」或漏行。offset 保留兼容（旧前端不改）。
//
// ⚠️ C3（t304 第四轮审计）：**不能假设 id 与 created_at 同序**。created_at
// 由 DB now() 填充，而 PostgreSQL 的 now() 是**事务开始**时间，不是语句时间；
// 一个先开始、后插入的长事务会拿到更大的 id 却配更早的 created_at。
// 本方法的游标是 id，所以排序键也必须用 id（ORDER BY id DESC）：
// 排序与 WHERE 同源，边界处才不会出现「第一页已排除、第二页又被游标排除」的漏行。
// 不用复合游标 (created_at, id)：那要求客户端多带一个字段，破坏既有契约。
func (s *Service) MyBattleHistoryPage(ctx context.Context, userID int64, limit, offset int, result string, cursorArg ...int64) (MyBattleHistoryPage, error) {
	limit = clampLimit(limit, 20, 50)
	// 分页（2026-11-01 新一轮第 55 轮）：负 offset 夹到 0。
	if offset < 0 {
		offset = 0
	}
	var cursor int64
	if len(cursorArg) > 0 {
		cursor = cursorArg[0]
	}
	if cursor > 0 {
		offset = 0 // keyset 模式下 offset 无意义（游标已是位置）
	}
	// 结果筛选（2026-11-01 新一轮第 80 轮）：win / lose，空串不过滤。
	result = strings.TrimSpace(result)
	args := []any{userID, limit + 1, offset}
	where := `user_id = $1`
	if result != "" {
		where += ` AND result = $4`
		args = append(args, result)
	}
	if cursor > 0 {
		where += fmt.Sprintf(` AND id < $%d`, len(args)+1)
		args = append(args, cursor)
	}
	rows, err := s.pool.Query(ctx,
		`SELECT id, level_id, result, stars, score, kills, leaked, replay_hash, created_at
		 FROM battle_records
		 WHERE `+where+`
		 ORDER BY id DESC
		 LIMIT $2 OFFSET $3`, args...)
	if err != nil {
		return MyBattleHistoryPage{}, fmt.Errorf("my battle history: %w", err)
	}
	defer rows.Close()

	out := []MyBattleHistoryItem{}
	for rows.Next() {
		var it MyBattleHistoryItem
		if err := rows.Scan(&it.ID, &it.LevelID, &it.Result, &it.Stars,
			&it.Score, &it.Kills, &it.Leaked, &it.ReplayHash, &it.CreatedAt); err != nil {
			return MyBattleHistoryPage{}, fmt.Errorf("scan battle history: %w", err)
		}
		out = append(out, it)
	}
	if err := rows.Err(); err != nil {
		return MyBattleHistoryPage{}, err
	}
	hasMore := len(out) > limit
	if hasMore {
		out = out[:limit]
	}
	return MyBattleHistoryPage{Items: out, HasMore: hasMore}, nil
}

// BattleDetail 是单局战报的完整详情（2026-10-31 新一轮第 10 轮）。
type BattleDetail struct {
	ID            int64          `json:"id"`
	LevelID       int            `json:"level_id"`
	Result        string         `json:"result"`
	Stars         int            `json:"stars"`
	Score         int64          `json:"score"`
	Kills         int            `json:"kills"`
	Leaked        int            `json:"leaked"`
	HpLeft        int            `json:"hp_left"`
	WaveReached   int            `json:"wave_reached"`
	DurationMs    int            `json:"duration_ms"`
	Shots         int            `json:"shots"`
	Hits          int            `json:"hits"`
	Reactions     int            `json:"reactions"`
	HeatMax       int            `json:"heat_max"`
	ElementsUsed  map[string]int `json:"elements_used"`
	ReactionsUsed map[string]int `json:"reactions_used"`
	TerrainUsed   []string       `json:"terrain_used"`
	// ReactionTimeline 是 R15 逐次反应归因（仅展示，非权威结算数据）。
	ReactionTimeline domain.ReactionTimeline `json:"reaction_timeline"`
	Loot             map[string]int          `json:"loot"`
	ReplayHash       string                  `json:"replay_hash"`
	CreatedAt        time.Time               `json:"created_at"`
}

// MyBattleDetail 返回当前玩家单局战报的完整详情。
//
// 战报列表（`MyBattleHistory`）只有摘要（关卡/结果/星级/分数），
// 玩家想回顾「这局拿了多少掉落、用了什么元素、触发了什么反应」
// 没有任何入口。这里补上单局详情：掉落、元素/反应/地形使用、
// 命中、峰值热量等全部字段。
//
// 归属校验与 `getReplay` 同口径：`WHERE id = $1 AND user_id = $2`，
// 「不存在」与「不是你的」返回同一个 `ErrNotFound`（避免 id 预言机）。
func (s *Service) MyBattleDetail(ctx context.Context, userID, battleID int64) (BattleDetail, error) {
	var d BattleDetail
	var elementsRaw, reactionsRaw, terrainRaw, lootRaw, timelineRaw []byte
	err := s.pool.QueryRow(ctx, `
		SELECT id, level_id, result, stars, score, kills, leaked, hp_left,
		       wave_reached, duration_ms, shots, hits, reactions, heat_max,
		       elements_used, reactions_used, terrain_used, reaction_timeline,
		       loot, replay_hash, created_at
		FROM battle_records
		WHERE id = $1 AND user_id = $2`, battleID, userID).
		Scan(&d.ID, &d.LevelID, &d.Result, &d.Stars, &d.Score, &d.Kills, &d.Leaked, &d.HpLeft,
			&d.WaveReached, &d.DurationMs, &d.Shots, &d.Hits, &d.Reactions, &d.HeatMax,
			&elementsRaw, &reactionsRaw, &terrainRaw, &timelineRaw,
			&lootRaw, &d.ReplayHash, &d.CreatedAt)
	if errors.Is(err, pgx.ErrNoRows) {
		return BattleDetail{}, fmt.Errorf("%w: battle %d", ErrNotFound, battleID)
	}
	if err != nil {
		return BattleDetail{}, fmt.Errorf("load battle detail: %w", err)
	}
	// jsonb 解析：坏数据 fail-loud（AGENTS #11），不静默给空值。
	if err := json.Unmarshal(elementsRaw, &d.ElementsUsed); err != nil {
		return BattleDetail{}, fmt.Errorf("battle %d elements_used 非法 jsonb: %w", battleID, err)
	}
	if err := json.Unmarshal(reactionsRaw, &d.ReactionsUsed); err != nil {
		return BattleDetail{}, fmt.Errorf("battle %d reactions_used 非法 jsonb: %w", battleID, err)
	}
	if err := json.Unmarshal(terrainRaw, &d.TerrainUsed); err != nil {
		return BattleDetail{}, fmt.Errorf("battle %d terrain_used 非法 jsonb: %w", battleID, err)
	}
	if err := json.Unmarshal(lootRaw, &d.Loot); err != nil {
		return BattleDetail{}, fmt.Errorf("battle %d loot 非法 jsonb: %w", battleID, err)
	}
	// R15：NULL/旧行空数组给诚实空态；坏 jsonb 必须报错。
	if len(timelineRaw) == 0 || string(timelineRaw) == "null" {
		timelineRaw = []byte(`[]`)
	}
	if err := json.Unmarshal(timelineRaw, &d.ReactionTimeline); err != nil {
		return BattleDetail{}, fmt.Errorf("battle %d reaction_timeline 非法 jsonb: %w", battleID, err)
	}
	if d.ReactionTimeline.Events == nil {
		d.ReactionTimeline.Events = []domain.ReactionTimelineEvent{}
	}
	// 响应形状稳定：空值给 `{}` / `[]` 而不是 `null`。
	d.ElementsUsed = orEmptyMap(d.ElementsUsed)
	d.ReactionsUsed = orEmptyMap(d.ReactionsUsed)
	d.TerrainUsed = orEmptySlice(d.TerrainUsed)
	d.Loot = orEmptyMap(d.Loot)
	return d, nil
}

// MyPurchaseItem 是玩家购买记录的一行（2026-10-30 实质优化第 20 轮）。
type MyPurchaseItem struct {
	ID           int64          `json:"id"`
	ItemID       int            `json:"item_id"`
	ItemName     string         `json:"item_name"`
	Category     string         `json:"category"`
	Price        map[string]int `json:"price"`
	PurchaseDate string         `json:"purchase_date"`
	CreatedAt    time.Time      `json:"created_at"`
}

// MyPurchases 返回当前玩家最近的商城购买记录。
//
// `user_purchases` 记录了玩家每次商城购买（道具、价格快照、日期），
// 但玩家端没有任何入口 —— 买了什么、花了多少只能靠记忆。
// 这里补上玩家视角的购买历史。
func (s *Service) MyPurchases(ctx context.Context, userID int64, limit int) ([]MyPurchaseItem, error) {
	limit = clampLimit(limit, 20, 50)
	rows, err := s.pool.Query(ctx,
		`SELECT p.id, p.item_id, COALESCE(s.name, ''), COALESCE(s.category, ''),
		        p.price, p.purchase_date::text, p.created_at
		 FROM user_purchases p
		 LEFT JOIN shop_items s ON s.id = p.item_id
		 WHERE p.user_id = $1
		 ORDER BY p.created_at DESC
		 LIMIT $2`, userID, limit)
	if err != nil {
		return nil, fmt.Errorf("my purchases: %w", err)
	}
	defer rows.Close()

	out := []MyPurchaseItem{}
	for rows.Next() {
		var it MyPurchaseItem
		var priceRaw []byte
		if err := rows.Scan(&it.ID, &it.ItemID, &it.ItemName, &it.Category,
			&priceRaw, &it.PurchaseDate, &it.CreatedAt); err != nil {
			return nil, fmt.Errorf("scan purchase: %w", err)
		}
		if err := json.Unmarshal(priceRaw, &it.Price); err != nil {
			return nil, fmt.Errorf("unmarshal purchase price: %w", err)
		}
		out = append(out, it)
	}
	return out, rows.Err()
}

// MyOrderItem 是玩家支付订单的一行（2026-10-31 实质优化第 27 轮）。
type MyOrderItem struct {
	ID          int64      `json:"id"`
	OrderNo     string     `json:"order_no"`
	SKU         string     `json:"sku"`
	Amount      int        `json:"amount"` // 分
	Status      string     `json:"status"`
	Provider    string     `json:"provider"`
	CreatedAt   time.Time  `json:"created_at"`
	DeliveredAt *time.Time `json:"delivered_at"`
}

// MyOrders 返回当前玩家最近的支付订单。
//
// `orders` 记录的是支付订单（当前 mock provider，协议与状态机与真实
// 支付一致）。玩家端此前没有任何入口 —— 订单状态（pending/paid/
// delivered/refunded）玩家完全不可见。
func (s *Service) MyOrders(ctx context.Context, userID int64, limit int) ([]MyOrderItem, error) {
	limit = clampLimit(limit, 20, 50)
	rows, err := s.pool.Query(ctx,
		`SELECT id, order_no, sku, amount, status, provider, created_at, delivered_at
		 FROM orders
		 WHERE user_id = $1
		 ORDER BY created_at DESC
		 LIMIT $2`, userID, limit)
	if err != nil {
		return nil, fmt.Errorf("my orders: %w", err)
	}
	defer rows.Close()

	out := []MyOrderItem{}
	for rows.Next() {
		var it MyOrderItem
		if err := rows.Scan(&it.ID, &it.OrderNo, &it.SKU, &it.Amount, &it.Status,
			&it.Provider, &it.CreatedAt, &it.DeliveredAt); err != nil {
			return nil, fmt.Errorf("scan order: %w", err)
		}
		out = append(out, it)
	}
	return out, rows.Err()
}

func (s *Service) GetReplay(ctx context.Context, userID, battleID int64) (ReplayInfo, error) {
	return s.getReplay(ctx, userID, battleID, true)
}

// AdminGetReplay 是运营侧读任意战报的复现信息（第 75 轮）。
//
// # 为什么单独一个方法而不是给 GetReplay 加个 bool 参数
//
// 与 `verification.go` 里的 `verifier{isAdmin}` 同一思路：
// **归属校验是权限，不是行为开关**。把它做成参数就意味着
// 调用方要自己记得传对，而漏传时是**静默放行**——
// 那正是本轮修掉的那个洞。
//
// 两条路径共用 `getReplay`，所以「读哪些列、怎么剥 settle_input」
// 不会漂。README 记的正是这类漂移：
// 「两份实现只要有一处漂移，就会出现玩家验真和运营验真结论不同」。
func (s *Service) AdminGetReplay(ctx context.Context, battleID int64) (ReplayInfo, error) {
	return s.getReplay(ctx, 0, battleID, false)
}

func (s *Service) getReplay(ctx context.Context, userID, battleID int64, enforceOwner bool) (ReplayInfo, error) {
	var r ReplayInfo
	var createdAt time.Time
	var seed int64
	var cardPicks string
	var timelineRaw []byte
	sql := `SELECT br.level_id, COALESCE(bt.seed, 0), br.replay_hash, br.created_at,
	              br.build_snapshot, COALESCE(br.card_picks, ''), br.reaction_timeline
	       FROM battle_records br
	       LEFT JOIN battle_tokens bt ON bt.id = br.battle_token_id
	       WHERE br.id = $1`
	args := []any{battleID}
	if enforceOwner {
		sql += ` AND br.user_id = $2`
		args = append(args, userID)
	}
	err := s.pool.QueryRow(ctx, sql, args...).
		Scan(&r.LevelID, &seed, &r.ReplayHash, &createdAt, &r.Build, &cardPicks, &timelineRaw)
	if err != nil {
		// 「不存在」与「不是你的」返回**同一个**错误（第 75 轮）。
		//
		// 分开报错就等于一个预言机：`ErrNotFound` vs `ErrForbidden`
		// 让人能二分出「某个 id 是否存在」，在连续 BIGSERIAL 上是 O(1) 的信息。
		//
		// ⚠️ 原来的代码把**任何** err 都报成 ErrNotFound，已经是安全的默认；
		// 本轮只是确认了它，不改它。
		return ReplayInfo{}, fmt.Errorf("%w: battle %d", ErrNotFound, battleID)
	}
	r.BattleID = battleID
	r.Seed = strconv.FormatInt(seed, 10)
	r.CardPicks = parseCardPicks(cardPicks)
	// R17：辅助对照线索；结构异常走诚实空态，绝不让 replay 失败。
	r.ReactionTimeline = parseReplayReactionTimeline(timelineRaw)
	r.CreatedAt = createdAt.UTC().Format(timeFormat)
	// 回放展示的关卡必须与玩家实际打的那一关同源（levels 表权威）。
	// 读库故障或关卡已删时退回生成器：回放是辅助信息，绝不让它失败。
	if gl, glErr := s.PlayerLevel(ctx, r.LevelID); glErr == nil {
		r.Level = NewLevelResp(gl)
	} else {
		r.Level = NewLevelResp(domain.CachedLevel(r.LevelID))
	}

	// ⚠️ 从玩家侧响应里剥离 settle_input。
	//
	// 验真（I-6）只需要 level + seed + build + card_picks ——
	// 这些都是服务端权威数据，公开是设计使然（否则无人能验真）。
	// 但 settle_input 是**客户端上报的原始结算报文**，对验真毫无用处，
	// 却是伪造高分战报的最佳蓝本：照抄一个高星玩家的
	// kills / reactions / duration_ms 就能构造出"合法"的上报。
	//
	// battle_records.id 是连续 BIGSERIAL，任何注册用户都能遍历，
	// 所以这不是理论风险。
	delete(r.Build, "settle_input")
	return r, nil
}

// parseInt64 宽容地把字符串/数字解析为 int64。
func parseInt64(v string) (int64, error) {
	return strconv.ParseInt(v, 10, 64)
}
