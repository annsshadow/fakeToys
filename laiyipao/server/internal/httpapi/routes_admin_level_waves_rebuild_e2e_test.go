// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"context"
	"encoding/json"
	"fmt"
	"testing"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/domain"
)

// restoreLevelWaves 用生成器内容直接恢复某关波次（测试清理用，不依赖被测实现）。
func restoreLevelWaves(t *testing.T, e *e2e, levelID int) {
	t.Helper()
	ctx := context.Background()
	gl := domain.GenerateLevel(levelID)
	if _, err := e.pool.Exec(ctx, `DELETE FROM level_waves WHERE level_id = $1`, levelID); err != nil {
		t.Fatalf("清理波次失败：%v", err)
	}
	for _, w := range gl.Waves {
		raw, err := json.Marshal(w.Spawns)
		if err != nil {
			t.Fatalf("序列化生成器波次失败：%v", err)
		}
		if _, err := e.pool.Exec(ctx,
			`INSERT INTO level_waves (level_id, wave_index, spawns) VALUES ($1,$2,$3)`,
			levelID, w.Index, raw); err != nil {
			t.Fatalf("恢复波次失败：%v", err)
		}
	}
	if _, err := e.pool.Exec(ctx,
		`UPDATE levels SET wave_count = $2 WHERE id = $1`, levelID, len(gl.Waves)); err != nil {
		t.Fatalf("恢复 wave_count 失败：%v", err)
	}
}

func TestE2EAdminRebuildLevelWaves(t *testing.T) {
	e := newE2E(t)
	adminID, tok := e.newAdmin(t, "rebuild")
	_, roTok := e.newAdminRole(t, "rebuild_ro", "readonly")

	// 用第 100 关：改脏后无论断言成败，清理都直接按生成器恢复。
	const levelID = 100
	gl := domain.GenerateLevel(levelID)
	t.Cleanup(func() { restoreLevelWaves(t, e, levelID) })

	e.exec(t, `DELETE FROM level_waves WHERE level_id = $1`, levelID)
	e.exec(t, `INSERT INTO level_waves (level_id, wave_index, spawns) VALUES ($1, 0, '[]'::jsonb)`, levelID)
	e.exec(t, `INSERT INTO level_waves (level_id, wave_index, spawns) VALUES ($1, 999, '[]'::jsonb)`, levelID)
	e.exec(t, `UPDATE levels SET wave_count = 1 WHERE id = $1`, levelID)

	// readonly 写入口必须 403，且一行都不动。
	if status, body := e.post(t, fmt.Sprintf("/api/v1/admin/levels/%d/waves/rebuild", levelID), roTok, nil); status != fiber.StatusForbidden {
		t.Fatalf("readonly 重建应 403，实际 %d %v", status, body)
	}
	if got := e.scalarInt(t, `SELECT COUNT(*) FROM level_waves WHERE level_id = $1`, levelID); got != 2 {
		t.Fatalf("403 的请求不应改库，实际波次行数 %d", got)
	}

	// 非法 id：解析失败 400。
	if status, _ := e.post(t, "/api/v1/admin/levels/abc/waves/rebuild", tok, nil); status != fiber.StatusBadRequest {
		t.Errorf("非法 level id 应 400，实际 %d", status)
	}
	// 不存在的关卡：service 的 ErrNotFound 必须折成 404。
	if status, body := e.post(t, "/api/v1/admin/levels/999/waves/rebuild", tok, nil); status != fiber.StatusNotFound {
		t.Errorf("不存在的关卡应 404，实际 %d %v", status, body)
	}

	status, body := e.post(t, fmt.Sprintf("/api/v1/admin/levels/%d/waves/rebuild", levelID), tok, nil)
	if status != fiber.StatusOK {
		t.Fatalf("重建应 200，实际 %d %v", status, body)
	}

	// 响应形状与 GET waves 一致，且内容 == 生成器。
	waves, _ := body["waves"].([]any)
	if len(waves) != len(gl.Waves) {
		t.Fatalf("应返回生成器的 %d 波，实际 %d", len(gl.Waves), len(waves))
	}
	first, _ := waves[0].(map[string]any)
	if int(num(first, "wave_index")) != gl.Waves[0].Index {
		t.Errorf("第 1 波索引应为 %d，实际 %v", gl.Waves[0].Index, first["wave_index"])
	}
	spawns, _ := first["spawns"].([]any)
	if len(spawns) != len(gl.Waves[0].Spawns) {
		t.Errorf("第 1 波刷怪组应为 %d，实际 %d", len(gl.Waves[0].Spawns), len(spawns))
	}

	// 落库：越界波次被清掉、wave_count 同步。
	if got := e.scalarInt(t, `SELECT COUNT(*) FROM level_waves WHERE level_id = $1 AND wave_index = 999`, levelID); got != 0 {
		t.Errorf("重建后不应残留 wave 999，实际 %d", got)
	}
	if got := e.scalarInt(t, `SELECT wave_count FROM levels WHERE id = $1`, levelID); got != len(gl.Waves) {
		t.Errorf("wave_count 应同步为 %d，实际 %d", len(gl.Waves), got)
	}

	// 审计：谁在什么时候重建了哪一关，detail 带前后波数。
	if got := e.scalarInt(t,
		`SELECT COUNT(*) FROM admin_audit_logs WHERE admin_id = $1 AND action = 'rebuild_level_waves' AND target = $2`,
		adminID, fmt.Sprint(levelID)); got != 1 {
		t.Errorf("重建应写 1 条审计，实际 %d", got)
	}
	var detail []byte
	if err := e.pool.QueryRow(context.Background(),
		`SELECT detail FROM admin_audit_logs WHERE action = 'rebuild_level_waves' AND target = $1 ORDER BY id DESC LIMIT 1`,
		fmt.Sprint(levelID)).Scan(&detail); err != nil {
		t.Fatalf("读审计 detail 失败：%v", err)
	}
	var d map[string]any
	if err := json.Unmarshal(detail, &d); err != nil {
		t.Fatalf("审计 detail 不是合法 JSON：%v", err)
	}
	if before, _ := d["before_wave_count"].(float64); int(before) != 2 {
		t.Errorf("审计 before_wave_count 应为 2，实际 %v", d["before_wave_count"])
	}
	if after, _ := d["after_wave_count"].(float64); int(after) != len(gl.Waves) {
		t.Errorf("审计 after_wave_count 应为 %d，实际 %v", len(gl.Waves), d["after_wave_count"])
	}
}
