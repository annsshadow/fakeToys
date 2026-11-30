// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package main

// 真实 DB + 真实 httptest API 驱动的 playertest 场景测试。
// 只为隔离外部 HTTP 端点使用 httptest（被测函数本身全部真实执行），
// 一次性 scratch 库由 scratchdb 创建。

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/jackc/pgx/v5"
	"strings"
	"golang.org/x/crypto/bcrypt"

	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/domain"
	"github.com/laiyipao/server/internal/seeder"
	"github.com/laiyipao/server/internal/store"
	"github.com/laiyipao/server/internal/testutil/scratchdb"
)

const ptScratchPrefix = "laiyipao_playertest_test_"

// ptDB 建一次性且已灌好 schema/seed 的库（真实迁移 + 真实种子函数）。
func ptDB(t *testing.T) (string, *pgx.Conn) {
	t.Helper()
	dsn, cleanup, err := scratchdb.Open(ptScratchPrefix)
	if err != nil {
		t.Fatalf("建一次性库失败: %v", err)
	}
	ctx, cancel := context.WithTimeout(context.Background(), 180*time.Second)
	defer cancel()
	cfg := config.Load()
	cfg.DatabaseURL = dsn
	db, err := store.Open(ctx, cfg)
	if err != nil {
		t.Fatalf("打开场景库失败: %v", err)
	}
	if err := db.Migrate(ctx); err != nil {
		db.Close()
		t.Fatalf("迁移场景库失败: %v", err)
	}
	if _, err := seeder.Run(ctx, db.Pool.Raw()); err != nil {
		db.Close()
		t.Fatalf("种子写入场景库失败: %v", err)
	}
	db.Close()
	conn, err := pgx.Connect(ctx, dsn)
	if err != nil {
		t.Fatalf("连场景库失败: %v", err)
	}
	t.Cleanup(cleanup)
	t.Cleanup(func() { conn.Close(context.Background()) })
	return dsn, conn
}

// fakeAPI 只隔离外部 HTTP 端点；记录路径与 body 以断言场景真发了请求。
type fakeAPI struct {
	calls   map[string]int
	gt      atomic.Int64
	mu      sync.Mutex
	srv     *httptest.Server
}

func startFakeAPI(t *testing.T) *fakeAPI {
	t.Helper()
	f := &fakeAPI{calls: map[string]int{}}
	f.srv = httptest.NewServer(http.HandlerFunc(f.handle))
	t.Cleanup(f.srv.Close)
	return f
}

func (f *fakeAPI) handle(w http.ResponseWriter, r *http.Request) {
	f.mu.Lock()
	f.calls[r.URL.Path]++
	f.mu.Unlock()
	var body map[string]any
	if r.Body != nil {
		_ = json.NewDecoder(r.Body).Decode(&body)
	}
	auth := r.Header.Get("Authorization")
	if strings.HasPrefix(r.URL.Path, "/api/v1/auth/") {
		switch {
		case strings.HasSuffix(r.URL.Path, "/guest"):
			gt, _ := body["guest_token"].(string)
			if gt == "" {
				gt = fmt.Sprintf("fake_guest_%d", f.gt.Add(1))
			}
			w.Write([]byte(fmt.Sprintf("{\"access_token\":\"at_%s\",\"refresh_token\":\"rt_%s\"}", gt, gt)))
		case strings.HasSuffix(r.URL.Path, "/login"):
			if body["username"] == nil || body["password"] == nil {
				w.WriteHeader(http.StatusBadRequest)
				return
			}
			w.Write([]byte("{\"access_token\":\"at_login\",\"refresh_token\":\"rt_login\"}"))
		case strings.HasSuffix(r.URL.Path, "/refresh"):
			rt, _ := body["refresh_token"].(string)
			if rt == "" {
				w.WriteHeader(http.StatusUnauthorized)
				return
			}
			w.Write([]byte(fmt.Sprintf("{\"access_token\":\"at_new\",\"refresh_token\":\"rt_new_%s\"}", rt)))
		default:
			w.WriteHeader(http.StatusNotFound)
		}
		return
	}
	if auth == "" {
		w.WriteHeader(http.StatusUnauthorized)
		return
	}
	switch r.URL.Path {
	case "/api/v1/signin/":
		w.Write([]byte("{\"ok\":true}"))
	case "/api/v1/tasks/1/claim":
		w.Write([]byte("{\"ok\":true}"))
	case "/api/v1/redeem/":
		w.Write([]byte("{\"ok\":true}"))
	case "/api/v1/me/battles":
		w.Write([]byte("{\"items\":[]}"))
	case "/api/v1/battle/token":
		w.Write([]byte("{\"token_id\":1,\"seed\":\"12345\",\"build\":{\"skills\":{\"1\":{\"id\":1,\"slot\":0,\"level\":1}},\"attacker\":{\"attack\":100},\"active_slots\":1}}"))
	case "/api/v1/battle/settle":
		w.Write([]byte("{\"ok\":true}"))
	default:
		w.WriteHeader(http.StatusNotFound)
	}
}

func sceneTestCtx(t *testing.T, dsn string, api string, c int) *sceneCtx {
	t.Helper()
	conn, err := pgx.Connect(context.Background(), dsn)
	if err != nil {
		t.Fatalf("连场景库失败: %v", err)
	}
	t.Cleanup(func() { conn.Close(context.Background()) })
	return &sceneCtx{api: api, db: conn, c: c, dur: 300 * time.Millisecond, tag: fmt.Sprintf("pt%d", time.Now().UnixNano()%1e9)}
}

// TestPreseedUsersAndSceneLogin 真库预置 + 真 bcrypt 登录场景。
func TestPreseedUsersAndSceneLogin(t *testing.T) {
	_, conn := ptDB(t)
	f := startFakeAPI(t)
	sc := &sceneCtx{api: f.srv.URL, db: conn, c: 2, dur: 150 * time.Millisecond, tag: "lgtest"}
	ids := sc.preseedUsers("r82_ps", 3)
	if len(ids) != 3 {
		t.Fatalf("preseedUsers 应返回 3 个 id，got %v", ids)
	}
	var n int
	if err := conn.QueryRow(context.Background(),
		"SELECT count(*) FROM users u JOIN user_wallets w ON w.user_id=u.id JOIN user_progress p ON p.user_id=u.id WHERE u.id = ANY($1)", ids).
		Scan(&n); err != nil || n != 3 {
		t.Fatalf("钱包/进度未随用户预置: n=%d err=%v", n, err)
	}
	r := sceneLogin(sc)
	f.mu.Lock()
	calls := f.calls["/api/v1/auth/login"]
	f.mu.Unlock()
	if calls == 0 || r.Total == 0 || r.ErrRate != 0 {
		t.Fatalf("sceneLogin 未走真 HTTP 或失败: calls=%d %+v", calls, r)
	}
}

// TestSceneRefreshAndOneShotHelpers 真库预置 + 真链式 refresh + prepareOneShot。
func TestSceneRefreshAndOneShotHelpers(t *testing.T) {
	_, conn := ptDB(t)
	f := startFakeAPI(t)
	sc := &sceneCtx{api: f.srv.URL, db: conn, c: 2, dur: 150 * time.Millisecond, tag: "rftest"}
	r := sceneRefresh(sc)
	f.mu.Lock()
	rc := f.calls["/api/v1/auth/refresh"]
	gc := f.calls["/api/v1/auth/guest"]
	f.mu.Unlock()
	if rc == 0 || gc == 0 || r.Total == 0 || r.ErrRate != 0 {
		t.Fatalf("sceneRefresh 未链式请求: rc=%d gc=%d %+v", rc, gc, r)
	}
	accs := sc.prepareOneShot("r82_si", 2)
	if len(accs) != 2 || accs[0].access == "" || !strings.HasPrefix(accs[0].guestToken, "r82_si_"+sc.tag) {
		t.Fatalf("prepareOneShot 令牌错误: %+v", accs)
	}
}

// TestSceneOneShotHTTPScenarios 真库预置 + 真 HTTP 驱动 signin/taskclaim/redeem/mebattles/settle。
func TestSceneOneShotHTTPScenarios(t *testing.T) {
	dsn, _ := ptDB(t)
	f := startFakeAPI(t)
	sc := sceneTestCtx(t, dsn, f.srv.URL, 2)

	if r := sceneSignin(sc); r.Total == 0 || r.ErrRate != 0 {
		t.Fatalf("sceneSignin 失败: %+v", r)
	}
	if r := sceneTaskclaim(sc); r.Total == 0 || r.ErrRate != 0 {
		t.Fatalf("sceneTaskclaim 失败: %+v", r)
	}
	if r := sceneRedeem(sc); r.Total == 0 || r.ErrRate != 0 {
		t.Fatalf("sceneRedeem 失败: %+v", r)
	}
	if r := sceneMebattles(sc); r.Total == 0 || r.ErrRate != 0 {
		t.Fatalf("sceneMebattles 失败: %+v", r)
	}
	if r := sceneSettle(sc); r.Total == 0 || r.ErrRate != 0 {
		t.Fatalf("sceneSettle 失败: %+v", r)
	}
	f.mu.Lock()
	defer f.mu.Unlock()
	for _, p := range []string{"/api/v1/signin/", "/api/v1/tasks/1/claim", "/api/v1/redeem/", "/api/v1/me/battles", "/api/v1/battle/settle"} {
		if f.calls[p] == 0 {
			t.Errorf("场景未发请求 %s: %v", p, f.calls)
		}
	}
}

// TestBcryptAndDomainReplayHelpers 钉住前置里 bcrypt 与 domain.Replay 的真实返回值。
func TestBcryptAndDomainReplayHelpers(t *testing.T) {
	hash, err := bcrypt.GenerateFromPassword([]byte("R82bench-pass"), 10)
	if err != nil || bcrypt.CompareHashAndPassword(hash, []byte("R82bench-pass")) != nil {
		t.Fatalf("bcrypt 前置失败: %v", err)
	}
	bs := domain.BuildSnapshot{Skills: map[string]domain.BuildSnapshotSkill{"1": {ID: 1, Slot: 0, Level: 1}}, Attacker: &domain.BuildSnapshotAttacker{Attack: 100}, ActiveSlots: 1}
	out := domain.Replay(domain.GenerateLevel(1), bs, "12345", []int{0, 1, -1}, "", domain.EnemiesByID(), domain.SkillsByID(), domain.DefaultScoreRules())
	if out.Err != nil || out.ComputedHash == "" {
		t.Fatalf("真回放哈希失败: %+v", out)
	}
}
