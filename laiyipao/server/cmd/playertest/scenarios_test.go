// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package main

import (
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

// TestStatsAddAndReport 通过真实 add/report 钉住 SLO 统计口径：
// 2xx 计延迟、非 2xx 计错误且不进百分位，p95 超预算或错误率>0 即 FAIL。
func TestStatsAddAndReport(t *testing.T) {
	st := &stats{status: map[int]int{}}
	for i := 0; i < 9; i++ {
		st.add(200, float64(i+1))
	}
	st.add(500, 999) // 错误样本：不进 lats，但计 total/errs/status

	r := st.report("/signin", 4, 2*time.Second)
	if r.Label != "/signin" || r.C != 4 || r.Total != 10 {
		t.Fatalf("汇总元数据错误: %+v", r)
	}
	if r.QPS != 5 {
		t.Fatalf("QPS 应为 total/elapsed=10/2=5，got %v", r.QPS)
	}
	if r.ErrRate != 10 {
		t.Fatalf("错误率应为 10%%，got %v", r.ErrRate)
	}
	// 9 个有序延迟 1..9；p95 = lats[int(0.95*8)] = lats[7] = 8，p99 同理为 8。
	if r.P50Ms != 5 || r.P95Ms != 8 || r.P99Ms != 8 {
		t.Fatalf("百分位错误: %+v", r)
	}
	if r.BudgetMs != 300 || r.Pass {
		t.Fatalf("/signin 预算 300ms 且有错误，必须 FAIL: %+v", r)
	}

	ok := &stats{status: map[int]int{}}
	ok.add(201, 12)
	ok.add(204, 18)
	r2 := ok.report("/auth/guest", 1, 0)
	if r2.QPS != 0 || r2.ErrRate != 0 || !r2.Pass {
		t.Fatalf("零耗时无错误且 p95=18<=500 应 PASS: %+v", r2)
	}
}

// TestStatsEmptyAndPct 钉住空样本与百分位边界：空样本 pct=0；
// report 对空样本按源码判 PASS（ErrRate=0 且 p95=0<=budget），防假绿的守卫在 buildPlan；
// p<0 钳到首个、p>1 钳到末个（通过 pct 直接调用覆盖 clamp 分支）。
func TestStatsEmptyAndPct(t *testing.T) {
	st := &stats{status: map[int]int{}}
	r := st.report("/redeem", 1, time.Second)
	if r.Total != 0 || r.QPS != 0 || r.ErrRate != 0 || !r.Pass {
		t.Fatalf("空样本 total/qps/err=0；按源码 ErrRate=0 且 p95=0<=300 判 PASS: %+v", r)
	}
	if pct(nil, 0.95) != 0 {
		t.Fatal("空延迟序列 pct 必须为 0")
	}
	lats := []float64{10, 20, 30}
	if pct(lats, -0.1) != 10 || pct(lats, 1.5) != 30 {
		t.Fatalf("pct 边界钳制错误: low=%v high=%v", pct(lats, -0.1), pct(lats, 1.5))
	}
}

// TestSceneCallRequestAndResponse 用真实 httptest.Server 调 sc.call：
// 非 nil body 必须序列化为 JSON 且设 Content-Type；token 必须带 Bearer；
// 响应体必须原样返回（含 >4KB 大 body），耗时必须为正。
func TestSceneCallRequestAndResponse(t *testing.T) {
	var gotMethod, gotPath, gotContentType, gotAuth, gotBody string
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		gotMethod, gotPath = r.Method, r.URL.Path
		gotContentType, gotAuth = r.Header.Get("Content-Type"), r.Header.Get("Authorization")
		raw, _ := io.ReadAll(r.Body)
		gotBody = string(raw)
		if r.URL.Path == "/big" {
			w.Write([]byte(strings.Repeat("x", 5000)))
			return
		}
		w.WriteHeader(http.StatusCreated)
		w.Write([]byte("{\"ok\":true}"))
	}))
	defer srv.Close()

	sc := &sceneCtx{api: srv.URL}
	client := newClient(2)
	tr, ok := client.Transport.(*http.Transport)
	if !ok || tr.MaxIdleConns != 4 || tr.MaxIdleConnsPerHost != 2 || tr.IdleConnTimeout != 30*time.Second || !tr.DisableCompression || client.Timeout != 60*time.Second {
		t.Fatalf("newClient 传输参数不符: %+v", client)
	}
	code, raw, ms := sc.call(client, http.MethodPost, "/submit", "tok123", map[string]any{"name": "r82"})
	if code != 201 || string(raw) != "{\"ok\":true}" || ms <= 0 {
		t.Fatalf("call 结果错误: code=%d raw=%s ms=%v", code, raw, ms)
	}
	if gotMethod != "POST" || gotPath != "/submit" || gotContentType != "application/json" || gotAuth != "Bearer tok123" {
		t.Fatalf("请求头/方法错误: %s %s ct=%s auth=%s", gotMethod, gotPath, gotContentType, gotAuth)
	}
	if !strings.Contains(gotBody, "r82") {
		t.Fatalf("body 未序列化: %s", gotBody)
	}
	code, raw, _ = sc.call(client, http.MethodGet, "/big", "", nil)
	if code != 200 || len(raw) != 5000 {
		t.Fatalf("大响应体被截断: code=%d len=%d", code, len(raw))
	}
	if gotContentType != "" || gotAuth != "" {
		t.Fatalf("nil body/空 token 不应带请求头: ct=%s auth=%s", gotContentType, gotAuth)
	}
}

// TestSceneCallFailures 钉住 sc.call 的错误路径：传输失败（连接拒绝）返回 (0,nil,0)；
// URL 构造失败返回 (0,nil,0)；非 2xx 响应体原样返回。
func TestSceneCallFailures(t *testing.T) {
	sc := &sceneCtx{api: "http://127.0.0.1:1"}
	client := newClient(1)
	code, raw, ms := sc.call(client, http.MethodGet, "/unreachable", "", nil)
	if code != 0 || raw != nil || ms != 0 {
		t.Fatalf("连接失败应返回 (0,nil,0): %d %s %v", code, raw, ms)
	}
	sc.api = "://bad-url" // http.NewRequest 必错
	code, raw, ms = sc.call(client, http.MethodGet, "/bad", "", nil)
	if code != 0 || raw != nil || ms != 0 {
		t.Fatalf("URL 构造失败应返回 (0,nil,0): %d %s %v", code, raw, ms)
	}

	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusConflict)
		w.Write([]byte("conflict"))
	}))
	defer srv.Close()
	sc.api = srv.URL
	code, raw, _ = sc.call(client, http.MethodPost, "/conflict", "", map[string]any{"a": 1})
	if code != 409 || string(raw) != "conflict" {
		t.Fatalf("非 2xx 应原样返回: code=%d raw=%s", code, raw)
	}
}

// TestSceneBench 用真实并发 worker + httptest 钉住 bench 闭环：
// 一次性 work 返回 false 时每 worker 恰好执行一次；2xx 延迟进入统计；
// 非 2xx 计错误导致 FAIL。
func TestSceneBench(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/bad" {
			w.WriteHeader(http.StatusInternalServerError)
			return
		}
		w.WriteHeader(http.StatusOK)
	}))
	defer srv.Close()
	sc := &sceneCtx{api: srv.URL, c: 3, dur: 2 * time.Second}

	var calls atomic.Int32
	r := sc.bench("/auth/guest", func(w int) (int, float64, bool) {
		calls.Add(1)
		code, _, ms := sc.call(newClient(1), http.MethodGet, "/ok", "", nil)
		return code, ms, false // 一次性：每 worker 执行一次即停
	})
	if calls.Load() != 3 || r.Total != 3 || r.ErrRate != 0 || !r.Pass {
		t.Fatalf("一次性 bench 统计错误: calls=%d %+v", calls.Load(), r)
	}

	r2 := sc.bench("/signin", func(w int) (int, float64, bool) {
		code, _, ms := sc.call(newClient(1), http.MethodGet, "/bad", "", nil)
		return code, ms, false
	})
	if r2.Total != 3 || r2.ErrRate != 100 || r2.Pass {
		t.Fatalf("全 500 应 err_rate=100 且 FAIL: %+v", r2)
	}
}

// TestGuestToken 用真实 httptest 钉住 guestToken 的三条分支：
// 200+合法 JSON 返回 access/refresh；非 200 返回空；坏 JSON 返回空。
func TestGuestToken(t *testing.T) {
	client := newClient(1)
	var mode atomic.Int32 // 0=合法令牌对, 1=拒绝, 2=坏 JSON
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch mode.Load() {
		case 0:
			w.Write([]byte("{\"access_token\":\"a1\",\"refresh_token\":\"r1\"}"))
		case 2:
			w.Write([]byte("not-json"))
		default:
			w.WriteHeader(http.StatusUnauthorized)
		}
	}))
	defer srv.Close()
	sc := &sceneCtx{api: srv.URL}

	a, rf := sc.guestToken(client, "gt-1")
	if a != "a1" || rf != "r1" {
		t.Fatalf("合法响应解析错误: access=%q refresh=%q", a, rf)
	}
	mode.Store(1)
	a, rf = sc.guestToken(client, "gt-2")
	if a != "" || rf != "" {
		t.Fatalf("非 200 应返回空: %q %q", a, rf)
	}
	mode.Store(2)
	a, rf = sc.guestToken(client, "gt-3")
	if a != "" || rf != "" {
		t.Fatalf("坏 JSON 应返回空: %q %q", a, rf)
	}
}

// TestSceneHTTPScenarios 用 httptest 假 API（仅隔离外部 HTTP，不 mock 被测函数）
// 驱动真实 sceneGuest 的 bench 路径，断言统计结果与发出的请求。
func TestSceneHTTPScenarios(t *testing.T) {
	var mu sync.Mutex
	paths := map[string]int{}
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		paths[r.URL.Path]++
		mu.Unlock()
		w.WriteHeader(http.StatusOK)
		w.Write([]byte("{}"))
	}))
	defer srv.Close()
	sc := &sceneCtx{api: srv.URL, c: 1, dur: 50 * time.Millisecond, tag: "test"}

	r := sceneGuest(sc)
	if r.Total == 0 || r.ErrRate != 0 || !r.Pass || r.Label != "/auth/guest" {
		t.Fatalf("sceneGuest 结果错误: %+v", r)
	}
	mu.Lock()
	guestN := paths["/api/v1/auth/guest"]
	mu.Unlock()
	if guestN == 0 {
		t.Fatal("sceneGuest 未发出真实 HTTP 请求")
	}
}
