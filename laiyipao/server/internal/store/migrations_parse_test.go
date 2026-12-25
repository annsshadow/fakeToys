// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package store

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"errors"
	"math"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/pressly/goose/v3"
)

// downMigrationWhitelist 记录**允许**没有 `-- +goose Down` 的迁移，键是版本号。
//
// 只有最初的 00001–00007 在名单里：它们是 2026 年首次部署时的初始 schema
// （core / game_config / progression / battle / defense / economy / admin），
// 当时就没有写 Down。回滚初始建库等于删库，不是受支持的操作；
// 后续任何迁移都必须可回滚，缺 Down 一律报红。
var downMigrationWhitelist = map[int64]string{
	1: "初始建库 core：回滚等于删库，不支持",
	2: "初始配置 game_config：同 00001",
	3: "初始进度 progression：同 00001",
	4: "初始战斗 battle：同 00001",
	5: "初始防线 defense：同 00001",
	6: "初始经济 economy：同 00001",
	7: "初始后台 admin：同 00001",
}

// TestAllMigrationsHaveDown 保证 00008+ 的每个迁移都有 Down 段且能被 goose 解析。
//
// 为什么需要：`m.Up` 只证明能往前走。迁移写坏 Down（或干脆没写）时，
// 部署一路正常，只有真要回滚的那天才发现退不回去。
// 与 TestAllMigrationsParse 一样不需要数据库：goose 先解析、后连库，
// 假驱动只负责在「执行」阶段失败。
func TestAllMigrationsHaveDown(t *testing.T) {
	dir := filepath.Join("..", "..", "migrations")
	ms, err := goose.CollectMigrations(dir, 0, math.MaxInt64)
	if err != nil {
		t.Fatalf("收集迁移失败：%v", err)
	}
	if len(ms) < 43 {
		t.Fatalf("只收集到 %d 个迁移，期望至少 43 个（目录不对？）", len(ms))
	}

	db := sql.OpenDB(noDBConnector{})
	defer db.Close()

	known := make(map[int64]bool, len(ms))
	for _, m := range ms {
		known[m.Version] = true
		body, err := os.ReadFile(m.Source)
		if err != nil {
			t.Fatalf("读迁移 %s 失败：%v", m.Source, err)
		}
		// goose 把解析结果放在未导出字段里，包外只能从文件原文判断
		// 「有没有 Down 段」；能否解析则交给下面的 m.Down 实证。
		hasDown := strings.Contains(string(body), "-- +goose Down")
		if reason, ok := downMigrationWhitelist[m.Version]; ok {
			if hasDown {
				t.Errorf("%d 已在 Down 白名单（%s），但实际已有 Down：删掉这条过期白名单", m.Version, reason)
			}
			continue
		}
		if !hasDown {
			t.Errorf("%s 缺 -- +goose Down（00008+ 必须可回滚；确有不支持的回滚要进白名单并写理由）", m.Source)
			continue
		}
		// 解析失败必须报红；解析通过后碰假驱动失败是预期的。
		if err := m.Down(db); err != nil && strings.Contains(err.Error(), "failed to parse SQL migration file") {
			t.Errorf("%s 的 Down 解析失败：%v", m.Source, err)
		}
	}
	// 白名单不得残留已删除的迁移号。
	for v := range downMigrationWhitelist {
		if !known[v] {
			t.Errorf("Down 白名单里的 %d 不存在于 migrations 目录", v)
		}
	}
}

// TestMigration00043DownRestoresModeCheck 钉住 00043 的回滚语义：
// Down 必须把 settle_recomputes.mode 的 CHECK 恢复成 00015 的旧值，
// 且注释必须说明「有 off 行时回滚会失败」——否则回滚失败时无从排障。
func TestMigration00043DownRestoresModeCheck(t *testing.T) {
	body, err := os.ReadFile(filepath.Join("..", "..", "migrations", "00043_settle_recomputes_mode_off.sql"))
	if err != nil {
		t.Fatalf("读 00043 失败：%v", err)
	}
	src := string(body)
	i := strings.Index(src, "-- +goose Down")
	if i < 0 {
		t.Fatal("00043 缺 -- +goose Down")
	}
	down := src[i:]
	if !strings.Contains(down, "CHECK (mode IN ('shadow', 'enforce'))") {
		t.Errorf("00043 的 Down 必须恢复旧 CHECK (mode IN ('shadow', 'enforce'))：\n%s", down)
	}
	for _, want := range []string{"off", "回滚", "失败"} {
		if !strings.Contains(down, want) {
			t.Errorf("00043 的 Down 注释缺少 %q：必须说明有 off 行时回滚会失败", want)
		}
	}
}

// noDBConnector 是一个永不成功的 database/sql 连接器：
// 只用于让 goose 走到「解析之后」的执行阶段并失败。
type noDBConnector struct{}

func (noDBConnector) Connect(context.Context) (driver.Conn, error) { return noDBConn{}, nil }
func (noDBConnector) Driver() driver.Driver                        { return noDBDriver{} }

type noDBDriver struct{}

func (noDBDriver) Open(string) (driver.Conn, error) { return noDBConn{}, nil }

type noDBConn struct{}

var errNoDB = errors.New("测试用假驱动：没有数据库")

func (noDBConn) Prepare(string) (driver.Stmt, error) { return nil, errNoDB }
func (noDBConn) Close() error                        { return nil }
func (noDBConn) Begin() (driver.Tx, error)           { return nil, errNoDB }
