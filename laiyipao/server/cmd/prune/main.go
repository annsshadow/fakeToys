// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// Package prune 按保留期清理历史数据（2026-10-23）。
//
// # 为什么需要它
//
// `battle_records` / `replay_verifications` / `admin_audit_logs` 都是
// **只增不减**的表，仓库里此前没有任何清理、归档或分区机制。
// 它们的增长速度是「每局一条」量级，半年后备份体积与索引膨胀会先于
// 功能问题暴露出来 —— 而那时再补，第一批要删的数据已经在生产里了。
//
// # 为什么默认 dry-run
//
// 清理是**不可逆**的，而这个命令最可能被这样使用：
//
//	ssh prod
//	go run ./cmd/prune --days=30        ← 忘了加 --apply 才好
//
// 默认只打印「会删多少行」，`--apply` 才真的删。宁可多一次确认，
// 不要一次「顺手跑一下」。
//
// # 为什么 --days 没有默认值且必须 >= 7
//
// 给默认值等于允许「什么都不想就删」。而下限 7 天是因为：
// 战报要支撑「验真 / 回放 / 客服申诉」三条业务，7 天是能覆盖
// 一次完整申诉周期的最短窗口。
//
// # 为什么不删 wallet_flows
//
// 它是经济系统的**原始凭证**：每一笔货币增减都在这里，删掉之后
// 「这个玩家的金币怎么来的」永远无法追。要压缩它应当归档到冷表
// （见 docs/laiyipao/OPERATIONS.md 的「数据保留」），不是删除。
//
// # wallet_flows 的归档（2026-10-30 实质优化第 10 轮）
//
// 冷表 `wallet_flows_archive` 的结构与主表一致（`LIKE wallet_flows
// INCLUDING ALL`，外键除外 —— LIKE 不复制 REFERENCES）。归档用
// `--archive-wallet-flows` 显式开启：把 `created_at < cutoff` 的行
// 在**同一批事务**里 DELETE RETURNING 后 INSERT 进冷表。同样默认
// dry-run（只统计将归档多少行），`--apply` 才真的搬。
//
// 注意：`--table=wallet_flows` 依然被拒绝 —— 归档不等于把主表放进
// 删除白名单，「删流水」这条路永远不开放。
//
// # 过期登录令牌
//
// refresh_tokens / admin_tokens 每次登录或刷新都会插一行，过期后只是
// 再也验证不通过，却没有任何代码删除它们 —— 表只增不减。它们不是业务
// 数据，过期即无用，所以按 `expires_at < now()` 清理、与 --days 无关；
// 同样默认 dry-run，`--expired-tokens` 显式开启。
//
// # 埋点明细
//
// client_events 是只增不减的埋点明细，但日汇总 client_events_daily 在
// 写入时已同事务累加，明细本身只用于排查与回溯。保留期与战报不同，
// 用独立的 `--client-events-days`（0 = 不清理，显式给值才删）。
// 它有独立下限：不得短于 domain.TelemetryDetailRetentionDays（90 天，
// 与 00032 迁移的表注释和接收侧的迟到判定同源）。
//
// # --table 的作用范围
//
// `--table` 只处理它选中的那一张表，对上面每一个块都生效
// （主白名单、过期令牌、埋点明细）。wallet_flows 仍然不可选：
// 它只能通过 `--archive-wallet-flows` 归档。
package main

import (
	"context"
	"flag"
	"fmt"
	"io"
	"os"
	"time"

	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/store"
)

// pruneTarget 是一张可清理的表。
type pruneTarget struct {
	table string
	// why 说明这张表为什么可以删 —— 运维在 dry-run 输出里会看到它。
	// 不写清楚的话，下一个人只会看到一串表名，然后凭感觉加表或删表。
	why string
}

// pruneTargets 是**白名单**。不在这个列表里的表一律不碰 ——
// 包括 wallet_flows（理由见包注释）。
var pruneTargets = []pruneTarget{
	{
		table: "battle_records",
		why:   "战报正文。删除会连带 replay_verifications（ON DELETE CASCADE），且旧战报的回放/验真永久失效",
	},
	{
		table: "replay_verifications",
		why:   "验真记录。仅用于运营排查「谁在什么时候验过哪一场」，不参与结算",
	},
	{
		table: "admin_audit_logs",
		why:   "后台操作审计。保留期应不短于内部合规要求（默认 30 天对多数场景偏短，请按需调大）",
	},
}

// tokenTarget 是一张按过期时间清理的令牌表。
type tokenTarget struct {
	table string
	// why 同 pruneTarget.why：dry-run 输出里要说明为什么可以删。
	why string
}

// tokenTargets 是过期令牌的白名单。它们不涉及业务保留期：
// 过期之后无论保留多久都不会再被验证通过。
var tokenTargets = []tokenTarget{
	{
		table: "refresh_tokens",
		why:   "玩家刷新令牌。过期后不会再被验证通过，保留只会让表和索引无限增长",
	},
	{
		table: "admin_tokens",
		why:   "后台登录令牌。同上，过期即无用",
	},
}

// opts 是命令行解析结果。
type opts struct {
	Days          int
	Apply         bool
	Batch         int
	Target        string // 空 = 全部；否则只清理这一张
	ArchiveWallet bool   // 开启后把老 wallet_flows 搬到冷表（不是删除）
	ExpiredTokens bool   // 开启后清理已过期的登录令牌（与 Days 无关）
	ClientEvents  int    // >0 时按 occurred_at 清理埋点明细（天）
}

// minRetentionDays 是 --days 的硬下限（见包注释）。
const minRetentionDays = 7

// maxBatch 防止一次 DELETE 锁表太久。
const maxBatch = 50000

// parseOpts 解析并校验参数。
//
// 抽成函数是为了能在**没有数据库**的情况下测（本机与 CI 都可能没有 PG，
// 而参数校验恰恰是最该被测的部分 —— 它决定了「误删」能不能发生）。
func parseOpts(args []string) (opts, error) {
	return parseOptsTo(args, os.Stderr)
}

// parseOptsTo 与 parseOpts 相同，但可指定 flag 的输出目标（测试用 io.Discard）。
func parseOptsTo(args []string, out io.Writer) (opts, error) {
	fs := flag.NewFlagSet("prune", flag.ContinueOnError)
	fs.SetOutput(out)
	days := fs.Int("days", 0, "保留天数（必填，>= 7）")
	apply := fs.Bool("apply", false, "真的执行删除/归档（默认只统计）")
	batch := fs.Int("batch", 5000, "每批处理行数（避免长事务锁表）")
	target := fs.String("table", "", "只清理这一张表（留空 = 全部白名单表）")
	archiveWallet := fs.Bool("archive-wallet-flows", false,
		"把超过保留期的 wallet_flows 归档到冷表 wallet_flows_archive（与 --days 共用截止时间）")
	expiredTokens := fs.Bool("expired-tokens", false,
		"清理已过期的登录令牌（refresh_tokens / admin_tokens，按 expires_at，与 --days 无关）")
	clientEvents := fs.Int("client-events-days", 0,
		"埋点明细 client_events 的保留天数（0 = 不清理；不得短于 90 天）")
	if err := fs.Parse(args); err != nil {
		return opts{}, err
	}
	if *days == 0 {
		return opts{}, fmt.Errorf("必须显式指定 --days（不给默认值是为了避免「顺手跑一下」删掉数据）")
	}
	if *days < minRetentionDays {
		return opts{}, fmt.Errorf("--days 不得小于 %d（战报要支撑验真/回放/申诉，短于此值会删掉仍在用的数据）",
			minRetentionDays)
	}
	if *batch <= 0 || *batch > maxBatch {
		return opts{}, fmt.Errorf("--batch 必须在 1..%d 之间，实际 %d", maxBatch, *batch)
	}
	if *target != "" && !isSelectableTable(*target) {
		if *target == "wallet_flows" {
			return opts{}, fmt.Errorf("--table=wallet_flows 不被接受：经济流水是原始凭证，" +
				"只能用 --archive-wallet-flows 归档，永不删除")
		}
		return opts{}, fmt.Errorf("未知表 %q（--table 可选：%v）", *target, selectableTables())
	}
	// --table 只处理这一张：对应的操作开关必须同时给，否则什么都不会发生。
	if *target == clientEventsTable && *clientEvents == 0 {
		return opts{}, fmt.Errorf("--table=%s 需要同时给 --client-events-days", clientEventsTable)
	}
	if isTokenTable(*target) && !*expiredTokens {
		return opts{}, fmt.Errorf("--table=%s 需要同时给 --expired-tokens", *target)
	}
	// 反过来：--table 选了别的表时，这些开关会被静默跳过，直接拒绝更诚实。
	if *target != "" && *expiredTokens && !isTokenTable(*target) {
		return opts{}, fmt.Errorf("--expired-tokens 与 --table=%s 冲突：--table 只处理这一张表", *target)
	}
	if *target != "" && *clientEvents > 0 && *target != clientEventsTable {
		return opts{}, fmt.Errorf("--client-events-days 与 --table=%s 冲突：--table 只处理这一张表", *target)
	}
	if *target != "" && *archiveWallet {
		return opts{}, fmt.Errorf("--archive-wallet-flows 不能与 --table 同用：" +
			"wallet_flows 不在 --table 的可选表里")
	}
	if *clientEvents != 0 && *clientEvents < domain.TelemetryDetailRetentionDays {
		return opts{}, fmt.Errorf("--client-events-days 必须为 0（不清理）或不小于 %d，实际 %d"+
			"（埋点明细的设计保留期；短于此迟到事件的 DAU 去重会失效）",
			domain.TelemetryDetailRetentionDays, *clientEvents)
	}
	return opts{
		Days: *days, Apply: *apply, Batch: *batch, Target: *target,
		ArchiveWallet: *archiveWallet, ExpiredTokens: *expiredTokens, ClientEvents: *clientEvents,
	}, nil
}

// clientEventsTable 是埋点明细表名（独立保留期，见包注释）。
const clientEventsTable = "client_events"

func isTokenTable(t string) bool {
	for _, tt := range tokenTargets {
		if tt.table == t {
			return true
		}
	}
	return false
}

// isSelectableTable 报告 --table 能否选这张表。
func isSelectableTable(t string) bool {
	if t == "" || t == clientEventsTable || isTokenTable(t) {
		return true
	}
	for _, p := range pruneTargets {
		if p.table == t {
			return true
		}
	}
	return false
}

func selectableTables() []string {
	out := make([]string, 0, len(pruneTargets))
	for _, p := range pruneTargets {
		out = append(out, p.table)
	}
	for _, p := range tokenTargets {
		out = append(out, p.table)
	}
	out = append(out, clientEventsTable)
	return out
}

func main() {
	os.Exit(runCLI(os.Args[1:], os.Stdout, os.Stderr))
}

// runCLI 返回**退出码**，而不是自己调 os.Exit。
//
// # 为什么要这么拆
//
// 退出码是这个命令的对外契约：脚本里 `if [ $? -eq 2 ]` 用它区分
// 「参数错了」（不要重试）与「执行失败」（可以重试）。
// 而 `os.Exit` 无法在测试里断言 —— 第一版把 `os.Exit(2)` 写在 main 里，
// 于是「退出码 2」这条判据只测到了 `parseOpts` 的 error，
// 有人把 2 改成 1 时测试全绿、脚本静默失效。
//
// 现在 `main` 只剩一行，测试直接断言返回值。
//
// ⚠️ 参数校验必须**先于**连库：否则没配 DATABASE_URL 的机器上
// 会把「参数错了」报成「连不上库」（退出码 1），而运维会去查网络。
func runCLI(args []string, stdout, stderr io.Writer) int {
	o, err := parseOptsTo(args, stderr)
	if err != nil {
		fmt.Fprintln(stderr, "参数错误:", err)
		return 2
	}

	cfg := config.Load()
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Minute)
	defer cancel()

	db, err := store.Open(ctx, cfg)
	if err != nil {
		fmt.Fprintln(stderr, "连接数据库失败:", err)
		return 1
	}
	defer db.Close()

	if err := run(ctx, db, o, stdout); err != nil {
		fmt.Fprintln(stderr, "FATAL:", err)
		return 1
	}
	return 0
}

// run 执行清理与归档。返回错误时退出码 1。
func run(ctx context.Context, db *store.DB, o opts, out io.Writer) error {
	cutoff := time.Now().AddDate(0, 0, -o.Days)
	mode := "DRY-RUN（不会删除任何数据）"
	if o.Apply {
		mode = "APPLY（会真的删除/归档）"
	}
	fmt.Fprintf(out, "保留期：%d 天，截止 %s\n模式：%s\n\n", o.Days, cutoff.Format(time.RFC3339), mode)

	// want 表达 --table 的语义：只处理选中的那一张表（空 = 全部）。
	want := func(table string) bool { return o.Target == "" || o.Target == table }

	for _, t := range pruneTargets {
		if !want(t.table) {
			continue
		}
		// 表名来自白名单常量，不来自用户输入 —— 这里的拼接是安全的。
		var n int64
		if err := db.Pool.QueryRow(ctx,
			`SELECT COUNT(*) FROM `+t.table+` WHERE created_at < $1`, cutoff).Scan(&n); err != nil {
			return fmt.Errorf("统计 %s 失败: %w", t.table, err)
		}
		fmt.Fprintf(out, "%-22s 待删 %8d 行\n    %s\n", t.table, n, t.why)
		if !o.Apply || n == 0 {
			continue
		}
		deleted, err := deleteInBatches(ctx, db, t.table, cutoff, o.Batch)
		if err != nil {
			return fmt.Errorf("清理 %s 失败（已删 %d 行）: %w", t.table, deleted, err)
		}
		fmt.Fprintf(out, "%-22s 已删 %8d 行\n", t.table, deleted)
	}

	// wallet_flows 归档：默认不碰（它是经济审计原始凭证），
	// 只有显式 `--archive-wallet-flows` 才把老流水搬到冷表。
	if o.ArchiveWallet {
		var n int64
		if err := db.Pool.QueryRow(ctx,
			`SELECT COUNT(*) FROM wallet_flows WHERE created_at < $1`, cutoff).Scan(&n); err != nil {
			return fmt.Errorf("统计 wallet_flows 失败: %w", err)
		}
		fmt.Fprintf(out, "\n%-22s 待归档 %8d 行\n    %s\n", "wallet_flows",
			n, "经济流水原始凭证：不删除，搬到冷表 wallet_flows_archive（不进任何查询，只解决体积）")
		if o.Apply && n > 0 {
			archived, err := archiveWalletFlows(ctx, db, cutoff, o.Batch)
			if err != nil {
				return fmt.Errorf("归档 wallet_flows 失败（已归档 %d 行）: %w", archived, err)
			}
			fmt.Fprintf(out, "%-22s 已归档 %8d 行\n", "wallet_flows", archived)
		}
	}

	// 过期令牌：与 --days 无关（过期即无用），显式 --expired-tokens 才处理。
	if o.ExpiredTokens {
		for _, t := range tokenTargets {
			if !want(t.table) {
				continue
			}
			var n int64
			if err := db.Pool.QueryRow(ctx,
				`SELECT COUNT(*) FROM `+t.table+` WHERE expires_at < now()`).Scan(&n); err != nil {
				return fmt.Errorf("统计过期令牌 %s 失败: %w", t.table, err)
			}
			fmt.Fprintf(out, "\n%-22s 待删（已过期） %8d 行\n    %s\n", t.table, n, t.why)
			if !o.Apply || n == 0 {
				continue
			}
			deleted, err := deleteExpiredInBatches(ctx, db, t.table, o.Batch)
			if err != nil {
				return fmt.Errorf("清理过期令牌 %s 失败（已删 %d 行）: %w", t.table, deleted, err)
			}
			fmt.Fprintf(out, "%-22s 已删 %8d 行\n", t.table, deleted)
		}
	}

	// 埋点明细：保留期与 --days 无关（日汇总已落库，明细只用于回溯）。
	if o.ClientEvents > 0 && want(clientEventsTable) {
		cutoff := time.Now().AddDate(0, 0, -o.ClientEvents)
		var n int64
		if err := db.Pool.QueryRow(ctx,
			`SELECT COUNT(*) FROM client_events WHERE occurred_at < $1`, cutoff).Scan(&n); err != nil {
			return fmt.Errorf("统计 client_events 失败: %w", err)
		}
		fmt.Fprintf(out, "\n%-22s 待删 %8d 行（保留 %d 天）\n    %s\n", "client_events", n, o.ClientEvents,
			"埋点明细。日汇总 client_events_daily 在写入时已累加，明细只用于排查与回溯")
		if o.Apply && n > 0 {
			deleted, err := deleteClientEventsInBatches(ctx, db, cutoff, o.Batch)
			if err != nil {
				return fmt.Errorf("清理 client_events 失败（已删 %d 行）: %w", deleted, err)
			}
			fmt.Fprintf(out, "%-22s 已删 %8d 行\n", "client_events", deleted)
		}
	}

	if !o.Apply {
		fmt.Fprintln(out, "\n以上为统计结果。确认无误后加 --apply 执行。")
		fmt.Fprintln(out, "⚠️ 删除不可逆：battle_records 一旦删除，对应战报的回放与验真将永久失效。")
	}
	return nil
}

// archiveWalletFlows 把超过保留期的 wallet_flows 分批搬到冷表。
//
// 冷表结构用 `LIKE wallet_flows INCLUDING ALL` 创建（LIKE 不复制外键，
// 归档表因此可以独立保留）。每批用 CTE 在同一事务里 DELETE RETURNING
// 后 INSERT，保证「搬走即删除」原子 —— 中途失败不会出现两边各一半。
func archiveWalletFlows(ctx context.Context, db *store.DB, cutoff time.Time, batch int) (int64, error) {
	if _, err := db.Pool.Exec(ctx,
		`CREATE TABLE IF NOT EXISTS wallet_flows_archive (LIKE wallet_flows INCLUDING ALL)`); err != nil {
		return 0, fmt.Errorf("创建归档表: %w", err)
	}

	var total int64
	for {
		tag, err := db.Pool.Exec(ctx, `
			WITH moved AS (
				DELETE FROM wallet_flows WHERE id IN (
					SELECT id FROM wallet_flows WHERE created_at < $1 ORDER BY id LIMIT $2
				)
				RETURNING *
			)
			INSERT INTO wallet_flows_archive SELECT * FROM moved`, cutoff, batch)
		if err != nil {
			return total, err
		}
		n := tag.RowsAffected()
		total += n
		if n == 0 {
			return total, nil
		}
		// 每批之间让出一次，避免长时间占住连接池里的同一条连接
		select {
		case <-ctx.Done():
			return total, ctx.Err()
		case <-time.After(50 * time.Millisecond):
		}
	}
}

// deleteInBatches 分批删除，避免一个长事务锁住整张表。
//
// 用 `id IN (SELECT ... LIMIT n)` 而不是 `DELETE ... LIMIT`：
// 后者是 MySQL 方言，PostgreSQL 不支持。
func deleteInBatches(ctx context.Context, db *store.DB, table string, cutoff time.Time, batch int) (int64, error) {
	var total int64
	for {
		// 同样：table 来自白名单常量。
		tag, err := db.Pool.Exec(ctx,
			`DELETE FROM `+table+` WHERE id IN (
			   SELECT id FROM `+table+` WHERE created_at < $1 ORDER BY id LIMIT $2
			 )`, cutoff, batch)
		if err != nil {
			return total, err
		}
		n := tag.RowsAffected()
		total += n
		if n == 0 {
			return total, nil
		}
		// 每批之间让出一次，避免长时间占住连接池里的同一条连接
		select {
		case <-ctx.Done():
			return total, ctx.Err()
		case <-time.After(50 * time.Millisecond):
		}
	}
}

// deleteExpiredInBatches 分批删除过期令牌。
//
// 与 deleteInBatches 的差别只有截止条件：expires_at < now() 而不是
// created_at < cutoff。ORDER BY expires_at 让每批都从索引最左端取，
// 迁移 00038 的 (expires_at) 索引因此是线性推进的。
func deleteExpiredInBatches(ctx context.Context, db *store.DB, table string, batch int) (int64, error) {
	var total int64
	for {
		// 同样：table 来自白名单常量。
		tag, err := db.Pool.Exec(ctx,
			`DELETE FROM `+table+` WHERE id IN (
			   SELECT id FROM `+table+` WHERE expires_at < now() ORDER BY expires_at LIMIT $1
			 )`, batch)
		if err != nil {
			return total, err
		}
		n := tag.RowsAffected()
		total += n
		if n == 0 {
			return total, nil
		}
		// 每批之间让出一次，避免长时间占住连接池里的同一条连接
		select {
		case <-ctx.Done():
			return total, ctx.Err()
		case <-time.After(50 * time.Millisecond):
		}
	}
}

// deleteClientEventsInBatches 分批删除超过保留期的埋点明细。
//
// 按 occurred_at 排序而不是 id：迁移 00039 的 (occurred_at) 索引让每批
// 沿索引前缀推进；按 id 排序会退化成主键扫描。
func deleteClientEventsInBatches(ctx context.Context, db *store.DB, cutoff time.Time, batch int) (int64, error) {
	var total int64
	for {
		tag, err := db.Pool.Exec(ctx,
			`DELETE FROM client_events WHERE event_id IN (
			   SELECT event_id FROM client_events WHERE occurred_at < $1 ORDER BY occurred_at LIMIT $2
			 )`, cutoff, batch)
		if err != nil {
			return total, err
		}
		n := tag.RowsAffected()
		total += n
		if n == 0 {
			return total, nil
		}
		// 每批之间让出一次，避免长时间占住连接池里的同一条连接
		select {
		case <-ctx.Done():
			return total, ctx.Err()
		case <-time.After(50 * time.Millisecond):
		}
	}
}
