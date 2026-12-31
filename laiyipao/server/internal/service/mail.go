// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"strconv"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

// mailTemplate 是服务内固定周期邮件的模板（#559 收敛后不再有通用发信入口）。
type mailTemplate struct {
	Code       string
	Title      string
	Body       string
	Period     string
	RewardJSON string
}

// ClaimMailInput 带 user_id 是为了让领取路径始终在用户身份下执行。
type ClaimMailInput struct {
	MailboxID int64 `json:"mailbox_id"`
	UserID    int64 `json:"user_id"`
}

func isWalletKey(k string) bool {
	switch k {
	case "coin", "gem", "energy", "keys":
		return true
	}
	return isWalletToken(k)
}

// periodicMailTemplates 是服务内固定的周期邮件模板（每日补给 / 周常宝箱）。
// 奖励只用钱包白名单键，不含任何设备/位置/凭据字段。
var periodicMailTemplates = []mailTemplate{
	{Code: "DAILY_SUPPLY", Title: "每日补给", Body: "指挥官，今日补给已送达。", Period: "daily", RewardJSON: `{"coin":100}`},
	{Code: "WEEKLY_CHEST", Title: "周常宝箱", Body: "本周作战奖励，请查收。", Period: "weekly", RewardJSON: `{"gem":20}`},
}

// ensurePeriodicMails 在读取邮件时按 Asia/Shanghai 自然日/周幂等补足周期邮件。
// 唯一索引 (user_id, code, period_start) 保证同一周期只发一次；不触碰结算/score/loot。
func (s *Service) ensurePeriodicMails(ctx context.Context, userID int64) error {
	now := nowFunc()
	daily, weekly := periodicMailTemplates[0], periodicMailTemplates[1]
	// #559：本作没有补偿发信入口、没有每日领取上限，user_daily_state 从来没有被读取，
	// 因此不再在热路径里写它（此前每读一次邮件就多一行永久垃圾）。
	_, err := s.pool.Exec(ctx, `
		INSERT INTO mailboxes (user_id, code, title, body, period, period_start, reward_json)
		VALUES ($1,$2,$3,$4,$5,$6,$7), ($1,$8,$9,$10,$11,$12,$13)
		ON CONFLICT (user_id, code, period_start) WHERE period <> 'onetime' DO NOTHING`,
		userID,
		daily.Code, daily.Title, daily.Body, daily.Period, periodStart(now, daily.Period), daily.RewardJSON,
		weekly.Code, weekly.Title, weekly.Body, weekly.Period, periodStart(now, weekly.Period), weekly.RewardJSON)
	return err
}

// MailItem 是客户端可见的邮件行；reward_json 已通过发信白名单校验。
type MailItem struct {
	ID       int64  `json:"id"`
	Code     string `json:"code"`
	Title    string `json:"title"`
	Body     string `json:"body"`
	Period   string `json:"period"`
	Reward   string `json:"reward_json"`
	Claimed  bool   `json:"claimed"`
	CreateAt string `json:"created_at"`
}

// ListMails 只返回当前用户邮件，绝不跨域。
func (s *Service) ListMails(ctx context.Context, userID int64, limit int) ([]MailItem, error) {
	if userID <= 0 {
		return nil, fmt.Errorf("%w: 非法用户", ErrBadInput)
	}
	if err := s.ensurePeriodicMails(ctx, userID); err != nil {
		return nil, err
	}
	if limit <= 0 || limit > 50 {
		limit = 50
	}
	rows, err := s.pool.Query(ctx, `
		SELECT m.id, m.code, m.title, m.body, m.period, m.reward_json,
		       COALESCE(i.claimed, false), m.created_at
		FROM mailboxes m
		LEFT JOIN mail_items i ON i.mailbox_id = m.id AND i.user_id = m.user_id
		WHERE m.user_id=$1 ORDER BY m.created_at DESC, m.id DESC LIMIT $2`, userID, limit)
	if err != nil {
		return nil, err
	}
	defer rows.Close()
	items := make([]MailItem, 0, limit)
	for rows.Next() {
		var m MailItem
		var createdAt time.Time
		if err := rows.Scan(&m.ID, &m.Code, &m.Title, &m.Body, &m.Period, &m.Reward, &m.Claimed, &createdAt); err != nil {
			return nil, err
		}
		m.CreateAt = createdAt.In(businessLocation).Format("2006-01-02 15:04:05")
		items = append(items, m)
	}
	return items, rows.Err()
}

// MailPage 是 /api/v1/mail/ 的分页响应。items 与旧版一致，cursor 为可选的
// 键集翻页游标（created_at|id 的 base64url 编码），按 (created_at DESC, id DESC) 稳定排序。
type MailPage struct {
	Items      []MailItem `json:"items"`
	NextCursor string     `json:"next_cursor,omitempty"`
	HasMore    bool       `json:"has_more"`
	Total      int        `json:"total"`
	Unclaimed  int        `json:"unclaimed_count"`
}

func encodeMailCursor(createdAt time.Time, id int64) string {
	return base64.RawURLEncoding.EncodeToString([]byte(createdAt.UTC().Format(time.RFC3339Nano) + "|" + strconv.FormatInt(id, 10)))
}

func parseMailCursor(raw string) (time.Time, int64, error) {
	decoded, err := base64.RawURLEncoding.DecodeString(raw)
	if err != nil {
		return time.Time{}, 0, fmt.Errorf("%w: 非法邮件游标", ErrBadInput)
	}
	parts := strings.SplitN(string(decoded), "|", 2)
	if len(parts) != 2 {
		return time.Time{}, 0, fmt.Errorf("%w: 非法邮件游标", ErrBadInput)
	}
	ts, err := time.Parse(time.RFC3339Nano, parts[0])
	id, err2 := strconv.ParseInt(parts[1], 10, 64)
	if err != nil || err2 != nil || id <= 0 {
		return time.Time{}, 0, fmt.Errorf("%w: 非法邮件游标", ErrBadInput)
	}
	return ts.UTC(), id, nil
}

// ListMailsPage 在 ListMails 的基础上提供稳定键集分页与全量未读计数。
// 游标指向上一页最后一条 (created_at, id)，不存在 50 封上限截断导致的旧邮件不可达。
func (s *Service) ListMailsPage(ctx context.Context, userID int64, limit int, cursor string) (MailPage, error) {
	if userID <= 0 {
		return MailPage{}, fmt.Errorf("%w: 非法用户", ErrBadInput)
	}
	if err := s.ensurePeriodicMails(ctx, userID); err != nil {
		return MailPage{}, err
	}
	if limit <= 0 || limit > 50 {
		limit = 50
	}
	query := `
		SELECT m.id, m.code, m.title, m.body, m.period, m.reward_json,
		       COALESCE(i.claimed, false), m.created_at
		FROM mailboxes m
		LEFT JOIN mail_items i ON i.mailbox_id = m.id AND i.user_id = m.user_id
		WHERE m.user_id=$1`
	args := []any{userID}
	if cursor != "" {
		ts, cid, err := parseMailCursor(cursor)
		if err != nil {
			return MailPage{}, err
		}
		query += ` AND (m.created_at, m.id) < ($2, $3)`
		args = append(args, ts, cid)
	}
	query += ` ORDER BY m.created_at DESC, m.id DESC LIMIT $` + strconv.Itoa(len(args)+1)
	args = append(args, limit+1)
	rows, err := s.pool.Query(ctx, query, args...)
	if err != nil {
		return MailPage{}, err
	}
	defer rows.Close()
	items := make([]MailItem, 0, limit)
	createdTimes := make([]time.Time, 0, limit)
	for rows.Next() {
		var m MailItem
		var createdAt time.Time
		if err := rows.Scan(&m.ID, &m.Code, &m.Title, &m.Body, &m.Period, &m.Reward, &m.Claimed, &createdAt); err != nil {
			return MailPage{}, err
		}
		m.CreateAt = createdAt.In(businessLocation).Format("2006-01-02 15:04:05")
		items = append(items, m)
		createdTimes = append(createdTimes, createdAt)
	}
	if err := rows.Err(); err != nil {
		return MailPage{}, err
	}
	page := MailPage{Items: items}
	if len(items) > limit {
		page.Items = items[:limit]
		page.HasMore = true
		page.NextCursor = encodeMailCursor(createdTimes[limit-1], page.Items[limit-1].ID)
	}
	if err := s.pool.QueryRow(ctx, `
		SELECT COUNT(*), COUNT(*) FILTER (WHERE COALESCE(i.claimed, false) = false)
		FROM mailboxes m
		LEFT JOIN mail_items i ON i.mailbox_id = m.id AND i.user_id = m.user_id
		WHERE m.user_id=$1`, userID).Scan(&page.Total, &page.Unclaimed); err != nil {
		return MailPage{}, err
	}
	return page, nil
}

// ClaimMail 原子领取：一次事务内锁定未领取行、只改这一行，并按 reward_json 入账。
// 重复领取返回 ErrBadInput（由 handler 映射为 400），不会二次发奖。
func (s *Service) ClaimMail(ctx context.Context, in ClaimMailInput) (map[string]int64, error) {
	if in.UserID <= 0 || in.MailboxID <= 0 {
		return nil, fmt.Errorf("%w: 非法领取参数", ErrBadInput)
	}
	tx, err := s.pool.Begin(ctx)
	if err != nil {
		return nil, err
	}
	defer tx.Rollback(ctx)
	var rewardJSON string
	err = tx.QueryRow(ctx, `
		SELECT m.reward_json FROM mailboxes m
		LEFT JOIN mail_items i ON i.mailbox_id=m.id AND i.user_id=m.user_id
		WHERE m.id=$1 AND m.user_id=$2 AND COALESCE(i.claimed,false)=false
		FOR UPDATE OF m SKIP LOCKED`, in.MailboxID, in.UserID).Scan(&rewardJSON)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, fmt.Errorf("%w: 邮件不存在或已领取", ErrBadInput)
	}
	if err != nil {
		return nil, err
	}
	var raw map[string]int64
	if err := json.Unmarshal([]byte(rewardJSON), &raw); err != nil {
		return nil, fmt.Errorf("%w: 邮件奖励损坏", ErrBadInput)
	}
	deltas := make(map[string]int64, len(raw))
	for k, v := range raw {
		if !isWalletKey(k) || v <= 0 {
			return nil, fmt.Errorf("%w: 邮件奖励键非法", ErrBadInput)
		}
		deltas[k] = v
	}
	tag, err := tx.Exec(ctx, `
		INSERT INTO mail_items (mailbox_id, user_id, claimed, claimed_at)
		VALUES ($1,$2,true,now())
		ON CONFLICT (mailbox_id, user_id) DO UPDATE SET claimed=true, claimed_at=now()
		WHERE mail_items.claimed=false`, in.MailboxID, in.UserID)
	if err != nil {
		return nil, err
	}
	if tag.RowsAffected() != 1 {
		return nil, fmt.Errorf("%w: 邮件领取状态不一致", ErrBadInput)
	}
	if err := s.grantWallet(ctx, tx, in.UserID, deltas, "mail_claim", in.MailboxID); err != nil {
		return nil, err
	}
	if err := tx.Commit(ctx); err != nil {
		return nil, err
	}
	return deltas, nil
}

