// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package store

import (
	"context"
	"database/sql"
	"database/sql/driver"
	"errors"
	"math"
	"path/filepath"
	"strings"
	"testing"

	"github.com/pressly/goose/v3"
)

// TestAllMigrationsParse 用 goose 自己的解析器读一遍 migrations 目录。
//
// 缺 `-- +goose Up` 的迁移只在真正 migrate 时才炸：00043 曾因此在
// goose v3.30.2 下解析失败（parser 在 start 状态遇到 SQL 行即报错），
// 而 README/迁移数/其它测试全都看不出来。这里不需要可用的数据库：
// goose 的执行顺序是「先解析、后连库」，所以给一个必然连不上的
// 假驱动，解析错误会原样暴露，合法迁移只会停在执行阶段。
func TestAllMigrationsParse(t *testing.T) {
	dir := filepath.Join("..", "..", "migrations")
	ms, err := goose.CollectMigrations(dir, 0, math.MaxInt64)
	if err != nil {
		t.Fatalf("收集迁移失败：%v", err)
	}
	// 00043 是本仓库现存的最后一个迁移；少于这个数说明目录找错了，
	// 空目录也能“收集成功”，不能让它冒充 PASS。
	if len(ms) < 43 {
		t.Fatalf("只收集到 %d 个迁移，期望至少 43 个（目录不对？）", len(ms))
	}

	db := sql.OpenDB(noDBConnector{})
	defer db.Close()
	for _, m := range ms {
		// 会先解析；解析通过后才会碰 db（假驱动在这里返回错误）。
		err := m.Up(db)
		if err != nil && strings.Contains(err.Error(), "failed to parse SQL migration file") {
			t.Errorf("%s 解析失败（缺 -- +goose Up/Down 注解？）：%v", m.Source, err)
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
