// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

// MailSendInput 是服务内发信的最小输入。reward_json 只允许钱包白名单键，
// 防止把设备标识、精确位置或凭据塞进奖励载荷（隐私白名单要求）。
type MailSendInput struct {
	Code       string `json:"code"`
	Title      string `json:"title"`
	Body       string `json:"body"`
	Period     string `json:"period"`
	RewardJSON string `json:"reward_json"`
}

// ClaimMailInput 带 user_id 是为了让领取路径始终在用户身份下执行。
type ClaimMailInput struct {
	MailboxID int64 `json:"mailbox_id"`
	UserID    int64 `json:"user_id"`
}

var mailPeriods = map[string]bool{"daily": true, "weekly": true, "onetime": true}

func validateMailSendInput(in MailSendInput) error {
	in.Code, in.Title, in.Body = strings.TrimSpace(in.Code), strings.TrimSpace(in.Title), strings.TrimSpace(in.Body)
	if in.Code == "" || in.Title == "" || in.Body == "" {
		return fmt.Errorf("%w: code/title/body 不能为空", ErrBadInput)
	}
	if !mailPeriods[in.Period] {
		return fmt.Errorf("%w: period 只支持 daily/weekly/onetime", ErrBadInput)
	}
	var raw map[string]any
	if err := json.Unmarshal([]byte(in.RewardJSON), &raw); err != nil || len(raw) == 0 {
		return fmt.Errorf("%w: reward_json 必须是非空 JSON 对象", ErrBadInput)
	}
	for k, v := range raw {
		if !isWalletKey(k) {
			return fmt.Errorf("%w: reward_json 含非钱包键 %q", ErrBadInput, k)
		}
		n, ok := v.(float64)
		if !ok || n <= 0 || n != float64(int64(n)) {
			return fmt.Errorf("%w: 奖励值必须是正整数", ErrBadInput)
		}
	}
	return nil
}

func isWalletKey(k string) bool {
	switch k {
	case "coin", "gem", "energy", "keys":
		return true
	}
	return isWalletToken(k)
}

// SendMail 在服务内发一封模板邮件；幂等键 (user_id, code, period_start) 由库约束兜底。
func (s *Service) SendMail(ctx context.Context, userID int64, in MailSendInput) error {
	if userID <= 0 {
		return fmt.Errorf("%w: 非法用户", ErrBadInput)
	}
	if err := validateMailSendInput(in); err != nil {
		return err
	}
	_, err := s.pool.Exec(ctx, `
		INSERT INTO mailboxes (user_id, code, title, body, period, period_start, reward_json)
		VALUES ($1,$2,$3,$4,$5,$6,$7)
		ON CONFLICT (user_id, code, period_start) WHERE period <> 'onetime' DO NOTHING`,
		userID, in.Code, in.Title, in.Body, in.Period, periodStart(nowFunc(), in.Period), in.RewardJSON)
	return err
}

// periodicMailTemplates 是服务内固定的周期邮件模板（每日补给 / 周常宝箱）。
// 奖励只用钱包白名单键，不含任何设备/位置/凭据字段。
var periodicMailTemplates = []MailSendInput{
	{Code: "DAILY_SUPPLY", Title: "每日补给", Body: "指挥官，今日补给已送达。", Period: "daily", RewardJSON: `{"coin":100}`},
	{Code: "WEEKLY_CHEST", Title: "周常宝箱", Body: "本周作战奖励，请查收。", Period: "weekly", RewardJSON: `{"gem":20}`},
}

// ensurePeriodicMails 在读取邮件时按 Asia/Shanghai 自然日/周幂等补足周期邮件。
// 唯一索引 (user_id, code, period_start) 保证同一周期只发一次；不触碰结算/score/loot。
func (s *Service) ensurePeriodicMails(ctx context.Context, userID int64) error {
	now := nowFunc()
	daily, weekly := periodicMailTemplates[0], periodicMailTemplates[1]
	// 一条语句做完三次幂等补足（两封周期邮件 + 当日状态行）。
	// 读邮件是最热路径之一，此前是 3 次串行往返。
	// 数据修改型 CTE 即使不被主查询引用也保证恰好执行一次。
	_, err := s.pool.Exec(ctx, `
		WITH periodic AS (
			INSERT INTO mailboxes (user_id, code, title, body, period, period_start, reward_json)
			VALUES ($1,$2,$3,$4,$5,$6,$7), ($1,$8,$9,$10,$11,$12,$13)
			ON CONFLICT (user_id, code, period_start) WHERE period <> 'onetime' DO NOTHING
		)
		INSERT INTO user_daily_state (user_id, period_start, period, claims)
		VALUES ($1, $14, 'daily', 0)
		ON CONFLICT (user_id, period_start, period) DO NOTHING`,
		userID,
		daily.Code, daily.Title, daily.Body, daily.Period, periodStart(now, daily.Period), daily.RewardJSON,
		weekly.Code, weekly.Title, weekly.Body, weekly.Period, periodStart(now, weekly.Period), weekly.RewardJSON,
		periodStart(now, "daily"))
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

func (s *Service) EnsureMailDailyState(ctx context.Context, userID int64, period string) error {
	if userID <= 0 || !mailPeriods[period] {
		return fmt.Errorf("%w: 非法日/周状态参数", ErrBadInput)
	}
	_, err := s.pool.Exec(ctx, `
		INSERT INTO user_daily_state (user_id, period_start, period, claims)
		VALUES ($1, $2, $3, 0)
		ON CONFLICT (user_id, period_start, period) DO NOTHING`,
		userID, periodStart(nowFunc(), period), period)
	return err
}
