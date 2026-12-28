// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 进程内缓存的纯逻辑守卫（2026-10-23）。
//
// 这一组**不需要数据库**，所以它是本轮唯一能在无 PG 环境下真正执行的
// 缓存判据 —— 其余（看板命中、榜单命中）都要查库，本机只能 Skip。
//
// 为什么值得单独测：缓存的失效方式全是静默的 ——
//   · TTL 判断写反 → 永远不命中（性能问题，没人报错）
//   · 过期不失效   → 永远命中（运营看到的是启动时的快照）
//   · `ttl<=0` 不短路 → 「关闭缓存」这个开关变成摆设

import (
	"context"
	"errors"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

func TestTTLCacheHitWithinTTL(t *testing.T) {
	var c ttlCache[int]
	now := time.Now()
	if _, ok := c.get(now, time.Second); ok {
		t.Fatal("空缓存不该命中")
	}
	c.put(42, now)
	if v, ok := c.get(now.Add(500*time.Millisecond), time.Second); !ok || v != 42 {
		t.Fatalf("TTL 内应命中 42，实际 v=%d ok=%v", v, ok)
	}
}

func TestTTLCacheExpires(t *testing.T) {
	var c ttlCache[string]
	now := time.Now()
	c.put("x", now)
	// 恰好等于 TTL 也算过期（`>=`）—— 边界取「不命中」是刻意的：
	// 取「命中」会让 TTL 实际变成 TTL+1 个时钟粒度，且难以解释
	if _, ok := c.get(now.Add(time.Second), time.Second); ok {
		t.Fatal("到达 TTL 应视为过期")
	}
}

func TestTTLCacheDisabledWhenTTLIsZeroOrNegative(t *testing.T) {
	for _, ttl := range []time.Duration{0, -time.Second} {
		var c ttlCache[int]
		now := time.Now()
		c.put(7, now)
		if _, ok := c.get(now, ttl); ok {
			t.Fatalf("ttl=%v 应恒不命中（关闭缓存），实际命中", ttl)
		}
	}
}

func TestTTLCacheFlush(t *testing.T) {
	var c ttlCache[int]
	now := time.Now()
	c.put(1, now)
	c.flush()
	if _, ok := c.get(now, time.Minute); ok {
		t.Fatal("flush 后不该命中")
	}
	// flush 后再 put 应恢复正常
	c.put(2, now)
	if v, ok := c.get(now, time.Minute); !ok || v != 2 {
		t.Fatalf("flush 后重新 put 应命中 2，实际 v=%d ok=%v", v, ok)
	}
}

// TestSliceLeaderboard 截断不越界，且 **cap 必须等于 len**。
//
// # 为什么 cap 也要断言
//
// `all[:limit]` 的 cap 仍是底层数组的长度。调用方一旦 `append`，
// 就会写进缓存那份底层数组的第 limit+1 个位置 —— 榜单内容随机变化，
// 且没有任何报错。`ttlcache` 的「调用方必须只读」是口头契约，编译器不检查；
// 三索引切片 `all[:limit:limit]` 把它变成结构约束。
//
// 这条断言的作用就是：谁把三索引改回两索引，这里立刻红。
func TestSliceLeaderboard(t *testing.T) {
	all := make([]LeaderboardEntry, 3, 200) // 模拟缓存那份「cap=200」的切片
	for i := range all {
		all[i].UserID = int64(i + 1)
	}

	got := sliceLeaderboard(all, 2)
	if len(got) != 2 || got[1].UserID != 2 {
		t.Fatalf("limit=2 应取前两条，实际 %+v", got)
	}
	if cap(got) != 2 {
		t.Fatalf("cap 必须被夹到 2（否则 append 会写进缓存底层数组），实际 %d", cap(got))
	}

	// limit 大于长度：原样返回（不 panic、不补零），cap 同样收紧
	all2 := sliceLeaderboard(all, 50)
	if len(all2) != 3 {
		t.Fatalf("limit=50 应返回全部 3 条，实际 %d 条", len(all2))
	}
	if cap(all2) != 3 {
		t.Fatalf("limit 超长时 cap 也必须等于 len，实际 %d", cap(all2))
	}

	// 实证：对返回值 append 不得污染原切片
	_ = append(got, LeaderboardEntry{UserID: 999})
	if all[2].UserID != 3 {
		t.Fatalf("append 污染了底层数组：all[2].UserID=%d", all[2].UserID)
	}
}

// TestTTLCacheConcurrentAccess 并发读写下不 panic、不撕裂。
//
// # 为什么要它
//
// `get` 返回的是切片头（3 个字），`put` 会整体替换 `c.val`。若把 `mu.Lock`
// 删掉或把 `put` 改成「原地改元素」，读方可能拿到撕裂的切片头 ——
// 这类失效**只能靠 `-race` 发现**，而单 goroutine 用例永远触发不了它。
//
// 断言刻意只要求「不 panic + 结构自洽」：并发下读到的值是新是旧都合法，
// 真正的判据是 `go test -race` 不报数据竞争。
func TestTTLCacheConcurrentAccess(t *testing.T) {
	var c ttlCache[[]int]
	var writer, readers sync.WaitGroup
	stop := make(chan struct{})

	writer.Add(1)
	go func() {
		defer writer.Done()
		for i := 0; i < 2000; i++ {
			c.put([]int{i, i + 1, i + 2}, time.Now())
			if i%100 == 0 {
				c.flush()
			}
		}
	}()

	// ⚠️ 写者与读者用**两个** WaitGroup：写者结束时关 stop 让读者退出。
	// 合成一个会死锁（读者等 stop，主协程等 readers）。
	for r := 0; r < 4; r++ {
		readers.Add(1)
		go func() {
			defer readers.Done()
			for {
				select {
				case <-stop:
					return
				default:
				}
				if v, ok := c.get(time.Now(), time.Hour); ok {
					// 长度必须恒为 3：读到撕裂的切片头时这里会崩
					if len(v) != 3 {
						t.Errorf("读到长度 %d 的切片，期望 3", len(v))
						return
					}
				}
			}
		}()
	}

	writer.Wait()
	close(stop)
	readers.Wait()
}

// TestTTLCacheGetOrLoadSingleflight：并发未命中只加载一次（缓存击穿防护）。
//
// # 判据为什么是「loader 调用次数 == 1」
//
// 若把 `getOrLoad` 改回「各自 get / 各自 load / 各自 put」的旧形状，
// TTL 到期那一刻 N 个并发请求会各跑一遍 loader —— 看板是 9 段查询、
// 榜单是 3 次 GROUP BY。这里的 loader 用一个原子计数器点名跑了几遍。
//
// loader 故意阻塞在 release 上：在它放行前，没有任何请求能靠缓存完成，
// 所以「调用次数」与 goroutine 调度时序无关，恒为 1 才是对的值。
func TestTTLCacheGetOrLoadSingleflight(t *testing.T) {
	var c ttlCache[int]
	var loads int32
	release := make(chan struct{})
	load := func(ctx context.Context) (int, error) {
		atomic.AddInt32(&loads, 1)
		<-release // 阻塞，逼所有并发方pile up成等待者
		return 7, nil
	}

	const n = 8
	results := make([]int, n)
	errs := make([]error, n)
	var wg sync.WaitGroup
	for i := 0; i < n; i++ {
		wg.Add(1)
		go func(i int) {
			defer wg.Done()
			results[i], errs[i] = c.getOrLoad(context.Background(), time.Now(), time.Minute, load)
		}(i)
	}
	// 给足时间让所有 goroutine 进入 getOrLoad（loader 阻塞中，它们必然
	// 停在锁段内：要么当上 loader 阻塞在 load()，要么成为等待者阻塞在 <-done）。
	time.Sleep(50 * time.Millisecond)
	close(release)
	wg.Wait()

	if got := atomic.LoadInt32(&loads); got != 1 {
		t.Fatalf("singleflight 失效：loader 被并发调用了 %d 次，期望 1 次", got)
	}
	for i := 0; i < n; i++ {
		if errs[i] != nil || results[i] != 7 {
			t.Fatalf("第 %d 个调用方应拿到 v=7 err=nil，实际 v=%d err=%v", i, results[i], errs[i])
		}
	}
}

// TestTTLCacheGetOrLoadErrorNotCached：失败不缓存，成功才缓存。
//
// 与 AdminDashboard 的「错误不缓存」注释对应：一次失败若被固化进缓存，
// 运营会连续看到同一条报错，而数据库其实已经好了。
func TestTTLCacheGetOrLoadErrorNotCached(t *testing.T) {
	var c ttlCache[int]
	var loads int32
	boom := errors.New("boom")

	if _, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, func(ctx context.Context) (int, error) {
		atomic.AddInt32(&loads, 1)
		return 0, boom
	}); !errors.Is(err, boom) {
		t.Fatalf("应把 loader 的错误原样返回，实际 %v", err)
	}
	// 失败未被缓存：第二次调用重新走 loader 并成功
	v, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, func(ctx context.Context) (int, error) {
		atomic.AddInt32(&loads, 1)
		return 5, nil
	})
	if err != nil || v != 5 {
		t.Fatalf("失败后应重试并成功，实际 v=%d err=%v", v, err)
	}
	if got := atomic.LoadInt32(&loads); got != 2 {
		t.Fatalf("失败不应被缓存：loader 应已被调用 2 次，实际 %d", got)
	}
	// 成功已被缓存：第三次调用命中，不再跑 loader
	v, err = c.getOrLoad(context.Background(), time.Now(), time.Minute, func(ctx context.Context) (int, error) {
		atomic.AddInt32(&loads, 1)
		return 999, nil
	})
	if err != nil || v != 5 {
		t.Fatalf("成功后应命中缓存值 5，实际 v=%d err=%v", v, err)
	}
	if got := atomic.LoadInt32(&loads); got != 2 {
		t.Fatalf("成功应被缓存：loader 调用次数应仍为 2，实际 %d", got)
	}
}

// TestTTLCacheGetOrLoadCountsHitsMisses：命中/未命中计数（/metrics 的数据源）。
//
// 缓存命中率是这两个缓存**唯一**的健康信号，且它的失效全是静默的
// （TTL 设太小 → 命中率掉到 0，没有任何报错，只是变慢）。计数器错了，
// /metrics 就会把「缓存没在工作」显示成「命中率良好」—— 比没有指标更坏。
func TestTTLCacheGetOrLoadCountsHitsMisses(t *testing.T) {
	var c ttlCache[int]
	// 第一次：未命中 → 走 loader
	if _, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, func(ctx context.Context) (int, error) { return 1, nil }); err != nil {
		t.Fatalf("加载失败: %v", err)
	}
	if h, m := c.Stats(); h != 0 || m != 1 {
		t.Fatalf("首次后应 hits=0 misses=1，实际 hits=%d misses=%d", h, m)
	}
	// 第二次：命中
	if _, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, func(ctx context.Context) (int, error) { return 2, nil }); err != nil {
		t.Fatalf("加载失败: %v", err)
	}
	if h, m := c.Stats(); h != 1 || m != 1 {
		t.Fatalf("第二次后应 hits=1 misses=1，实际 hits=%d misses=%d", h, m)
	}
}

// TestTTLCacheLoadContextDetachedFromRequest：loader 的 ctx 不随首请求取消。
//
// 单飞之下 loader 由第一个未命中请求触发，但它服务的是**所有等待者**。
// 若 loader 直接用请求 ctx 查库，触发请求断连就会取消加载 —— 等待者一起
// 失败、缓存不落。判据取真实时序：加载**中途**首请求 cancel，loader 的
// ctx 必须仍然存活（加载结束后再检查是不对的 —— getOrLoad 返回时会释放
// 自己的超时句柄，事后检查必然看到 Canceled，那不是缺陷而是资源卫生），
// 且请求 ctx 的 value（请求元数据）保留。
func TestTTLCacheLoadContextDetachedFromRequest(t *testing.T) {
	var c ttlCache[string]
	type reqKey struct{}
	outer, cancel := context.WithCancel(context.WithValue(context.Background(), reqKey{}, "trace-1"))
	defer cancel()

	started := make(chan struct{})
	release := make(chan struct{})
	load := func(ctx context.Context) (string, error) {
		close(started)
		select {
		case <-ctx.Done(): // 旧形状下首请求取消会走到这里
			return "", ctx.Err()
		case <-release:
		}
		v, _ := ctx.Value(reqKey{}).(string)
		return v, nil
	}

	errc := make(chan error, 1)
	valc := make(chan string, 1)
	go func() {
		v, err := c.getOrLoad(outer, time.Now(), time.Minute, load)
		errc <- err
		valc <- v
	}()
	<-started
	cancel()       // 首请求断连
	close(release) // 放行加载

	if err := <-errc; err != nil {
		t.Fatalf("loader 不应因首请求取消而失败: %v", err)
	}
	if v := <-valc; v != "trace-1" {
		t.Fatalf("WithoutCancel 应保留请求 ctx 的 value，实际 %q", v)
	}
	// 缓存落盘：再来一次直接命中
	if v, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, load); err != nil || v != "trace-1" {
		t.Fatalf("加载完成后应命中缓存，实际 v=%q err=%v", v, err)
	}
}

// TestTTLCacheWaiterSurvivesRequesterCancellation：端到端判据 ——
// 首请求在加载中途断连，与加载并发的等待者仍拿到成功结果。
// 模拟 pgx：loader 用传入 ctx「查库」，ctx 取消即失败。
func TestTTLCacheWaiterSurvivesRequesterCancellation(t *testing.T) {
	var c ttlCache[int]
	outer, cancel := context.WithCancel(context.Background())
	defer cancel()
	started := make(chan struct{})
	release := make(chan struct{})
	load := func(ctx context.Context) (int, error) {
		close(started)
		select {
		case <-ctx.Done():
			return 0, ctx.Err()
		case <-release:
			return 7, nil
		}
	}

	errc := make(chan error, 1)
	go func() {
		_, err := c.getOrLoad(outer, time.Now(), time.Minute, load)
		errc <- err
	}()
	<-started
	cancel() // 首请求断连，此刻加载仍在途

	// 等待者带着自己的 context 进来：要么成为等待者，要么（缓存已被
	// 单飞占住）不可能重复加载 —— 无论如何都必须拿到成功结果。
	werrc := make(chan error, 1)
	go func() {
		v, err := c.getOrLoad(context.Background(), time.Now(), time.Minute, load)
		if err == nil && v != 7 {
			err = errors.New("等待者应拿到 7")
		}
		werrc <- err
	}()
	time.Sleep(50 * time.Millisecond) // 与 singleflight 测试同款：给等待者进入 inflight 的时间
	close(release)

	if err := <-errc; err != nil {
		t.Fatalf("loader 不应因首请求取消而失败: %v", err)
	}
	if err := <-werrc; err != nil {
		t.Fatalf("等待者应拿到成功结果: %v", err)
	}
}

// TestTTLCacheGetOrLoadPanicDoesNotWedge：loader panic 之后缓存必须仍然可用。
//
// 缺陷：getOrLoad 在锁外跑 loader，inflight 的清理与 done 的关闭都在 loader
// 正常返回之后。loader panic 时这两步都不会执行：inflight 永远非 nil，
// 之后每个 getOrLoad 都卡在 `<-call.done` 上。HTTP 层会 recover 这次请求，
// 所以进程不死、日志里有一次 panic，但这个缓存键已被永久钉死到重启。
func TestTTLCacheGetOrLoadPanicDoesNotWedge(t *testing.T) {
	var c ttlCache[int]
	now := time.Now()
	func() {
		defer func() {
			if recover() == nil {
				t.Fatal("loader panic 必须继续向上传播")
			}
		}()
		_, _ = c.getOrLoad(context.Background(), now, time.Minute,
			func(context.Context) (int, error) { panic("boom") })
	}()

	type result struct {
		v   int
		err error
	}
	done := make(chan result, 1)
	go func() {
		v, err := c.getOrLoad(context.Background(), now, time.Minute,
			func(context.Context) (int, error) { return 42, nil })
		done <- result{v, err}
	}()
	select {
	case r := <-done:
		if r.err != nil || r.v != 42 {
			t.Fatalf("panic 之后应能重新加载 42，实际 v=%d err=%v", r.v, r.err)
		}
	case <-time.After(2 * time.Second):
		t.Fatal("loader panic 之后 getOrLoad 被永久卡死（inflight 未清理、done 未关闭）")
	}
}

// TestTTLCacheFlushDetachesInflight：flush 必须摘掉在途的旧加载。
//
// 场景：运营改完数据调用 flush，此时一轮加载（旧值，比如 1）仍在途。
// flush 之后到来的玩家请求绝不能加入那一轮 —— 否则写后失效形同虚设，
// 它在失效之后仍读到写前旧值，而且旧加载因代次不符不会写回缓存，
// 下一个请求又得重新加载一次。
//
// 同时守住旧加载的收尾：它完成时既不得把旧值写回缓存，也不得清空
// flush 之后新加载的 inflight（否则后到的请求会以为没有人在加载）。
func TestTTLCacheFlushDetachesInflight(t *testing.T) {
	var c ttlCache[int]
	oldStarted := make(chan struct{})
	releaseOld := make(chan struct{})
	oldDone := make(chan int, 1)
	go func() {
		v, _ := c.getOrLoad(context.Background(), time.Now(), time.Minute,
			func(context.Context) (int, error) {
				close(oldStarted)
				<-releaseOld
				return 1, nil
			})
		oldDone <- v
	}()
	<-oldStarted // 旧加载（写前快照）确实在途

	c.flush() // 写成功后失效

	newStarted := make(chan struct{})
	releaseNew := make(chan struct{})
	fresh := make(chan int, 1)
	go func() {
		v, _ := c.getOrLoad(context.Background(), time.Now(), time.Minute,
			func(context.Context) (int, error) {
				close(newStarted)
				<-releaseNew
				return 2, nil
			})
		fresh <- v
	}()
	select {
	case <-newStarted:
	case <-time.After(time.Second):
		close(releaseOld)
		close(releaseNew)
		t.Fatal("flush 之后的新调用方仍挂在失效前的在途加载上，没有重新加载，会读到写前旧值")
	}

	// 旧加载后完成：不能写回缓存，也不能误清新加载的 inflight。
	close(releaseOld)
	if v := <-oldDone; v != 1 {
		close(releaseNew)
		t.Fatalf("flush 之前已进入的调用方应拿到它那一轮的结果 1，实际 %d", v)
	}
	if v, ok := c.get(time.Now(), time.Minute); ok {
		close(releaseNew)
		t.Fatalf("flush 之前的在途加载把旧值 %d 写回了缓存", v)
	}
	c.mu.Lock()
	inflight := c.inflight
	c.mu.Unlock()
	if inflight == nil {
		close(releaseNew)
		t.Fatal("旧加载收尾时清空了 flush 之后新加载的 inflight")
	}

	close(releaseNew)
	if v := <-fresh; v != 2 {
		t.Fatalf("flush 之后的新调用方应读到新值 2，实际 %d", v)
	}
	// 新加载已写回：后续调用直接命中新值，不再进 loader。
	if v, err := c.getOrLoad(context.Background(), time.Now(), time.Minute,
		func(context.Context) (int, error) {
			t.Error("新值已缓存，不应再次调用 loader")
			return 0, nil
		}); err != nil || v != 2 {
		t.Fatalf("收尾后应命中缓存的新值 2，实际 v=%d err=%v", v, err)
	}
}

// TestTTLCacheClockRollbackTreatedAsExpired：时钟回拨后条目必须视为过期。
//
// 缺陷：`now.Sub(at) >= ttl` 在时钟回拨（now 早于 at）时是「很大的负数 >= ttl」，
// 恒为假 —— 旧值会被误判成命中。回拨期间玩家看到的将是不复存在的旧数据。
func TestTTLCacheClockRollbackTreatedAsExpired(t *testing.T) {
	var c ttlCache[int]
	now := time.Now()
	c.put(1, now)

	// 回拨 10 分钟：条目明明刚 put 的，却已「比当前时间还新」。
	rolledBack := now.Add(-10 * time.Minute)
	if _, ok := c.get(rolledBack, time.Minute); ok {
		t.Fatal("时钟回拨后旧条目仍被判命中，应视为过期")
	}

	// 双检路径同理：loader 在途时回拨进来的请求不得复用旧值。
	started := make(chan struct{})
	v, err := c.getOrLoad(context.Background(), rolledBack, time.Minute,
		func(context.Context) (int, error) {
			close(started)
			return 42, nil
		})
	if err != nil || v != 42 {
		t.Fatalf("回拨后应重新加载，实际 v=%d err=%v", v, err)
	}
	_ = started

	// 回到正常时钟：新 put 的值可以命中（同刻不算过期）。
	after := now.Add(10 * time.Minute)
	c.put(7, after)
	if v, ok := c.get(after, time.Minute); !ok || v != 7 {
		t.Fatalf("正常时钟下刚 put 的条目应命中，实际 ok=%v v=%d", ok, v)
	}
}

// TestTTLCacheWaiterCancelledContextReturnsImmediately：
// 等待者自己的 ctx 被取消时，必须拿到 ctx.Err() 而不是无限等 `<-call.done`。
//
// 缺陷：旧实现直接 `<-call.done` —— 加载者卡住（慢查询、池耗尽）时，
// 一个已经断连的请求会白白占着 goroutine 等到加载完成。
func TestTTLCacheWaiterCancelledContextReturnsImmediately(t *testing.T) {
	var c ttlCache[int]
	block := make(chan struct{})

	// 触发第一轮加载，锁住 inflight；加载卡在 block 上。
	go c.getOrLoad(context.Background(), time.Now(), time.Minute,
		func(context.Context) (int, error) {
			<-block
			return 1, nil
		})
	time.Sleep(50 * time.Millisecond) // 给 loader 进入 inflight 的时间

	// 等待者带着**已取消**的 ctx 进来：应当立刻拿到 context.Canceled，
	// 而不是挂在 <-call.done 上等那个卡住的加载。
	waitCtx, cancel := context.WithCancel(context.Background())
	cancel()
	done := make(chan error, 1)
	go func() {
		_, werr := c.getOrLoad(waitCtx, time.Now(), time.Minute,
			func(context.Context) (int, error) {
				// 这里不会执行：等待路径在 inflight 非 nil 时不会走 loader
				t.Error("等待者 ctx 已取消，不应再执行 loader")
				return 0, nil
			})
		done <- werr
	}()
	select {
	case err := <-done:
		// 等待者 ctx 已取消：必须立刻返回（context.Canceled），不能卡死。
		if !errors.Is(err, context.Canceled) {
			t.Fatalf("等待者 ctx 取消后应返回 context.Canceled，实际 %v", err)
		}
	case <-time.After(2 * time.Second):
		t.Fatal("等待者的 ctx 已取消，getOrLoad 仍未返回（仍阻塞在 <-call.done）")
	}
	close(block)
}
