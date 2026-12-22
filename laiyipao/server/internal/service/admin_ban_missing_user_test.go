// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"strconv"
	"testing"
)

// 封禁一个不存在的用户：必须是 404 语义，且不能留下封禁审计。
//
// 修前：事务里的 UPDATE 影响 0 行也照样提交（连带写进一条 ban_user 审计），
// 之后的回读查不到用户 → pgx.ErrNoRows 被兜底成 500。
// 于是运营看到「服务内部错误」，审计里却有一条对不存在用户的封禁记录。
func TestAdminSetUserStatusMissingUserIsNotFoundWithoutAudit(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	adminID := newAdminUser(t, ts)

	const missing int64 = 987654321
	target := strconv.FormatInt(missing, 10)

	_, err := ts.AdminSetUserStatus(ctx, missing, true, "不存在的用户",
		AdminAuditCtx{AdminID: adminID, IP: "192.0.2.1"})
	if !errors.Is(err, ErrNotFound) {
		t.Fatalf("封禁不存在的用户应返回 ErrNotFound，实际 %v", err)
	}

	var audit int
	if err := ts.pool.QueryRow(ctx,
		`SELECT COUNT(*) FROM admin_audit_logs WHERE action = 'ban_user' AND target = $1`,
		target).Scan(&audit); err != nil {
		t.Fatalf("查审计失败：%v", err)
	}
	if audit != 0 {
		t.Errorf("不存在的用户不应留下封禁审计，实际 %d 行", audit)
	}
}
