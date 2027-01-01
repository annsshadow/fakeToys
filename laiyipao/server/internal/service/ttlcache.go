// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"errors"
	"sync"
	"sync/atomic"
	"time"
)

// cacheLoadTimeout 是缓存 loader 的独立加载超时。它与任何请求无关：
// loader 由首个未命中请求触发，但服务的是所有等待者，所以超时也不跟
// 任何一个请求走。所有被缓存的都是少量行（≤ 榜单 200 行 / 看板 9 段），
// 30s 是给极端库抖动留的余量而不是正常路径的预算。
const cacheLoadTimeout = 30 * time.Second

// errCacheLoadPanicked 交给等待者：loader panic 时不能让它们拿到
// 「零值 + nil error」这种假成功。
var errCacheLoadPanicked = errors.New("cache loader panicked")

// ttlCache 是「单值 + 有效期」的进程内缓存。
//
// # 为什么手写而不是引一个库
//
// 需要的语义只有三条：TTL 内命中、过期不命中、可手动失效。
// 引一个缓存库会顺带引入容量淘汰 / 单飞 / 指标，而本仓库目前
// 只缓存两个**全量快照**（看板、榜单），没有容量问题 ——
// 加了淘汰策略反而要在文档里解释「为什么永远淘汰不到」。
//
// # 为什么零值是「未命中」
//
// 结构体零值即可用（不需要构造），于是 `Service` 里的字段不用初始化，
// 也就不存在「忘了初始化 → 每次都不命中」这种静默失效。
//
// # 并发
//
// `sync.Mutex` 而不是 RWMutex：临界区只有一次字段拷贝，
// 读写锁的额外复杂度换不来什么。
//
// # 缓存击穿（singleflight）
//
// TTL 到期的那一刻，若有 N 个请求同时打到未命中，它们会**各自**
// 跑一遍加载函数 —— 看板是 9 段查询、榜单是 3 次 GROUP BY + 200 行，
// 这就是缓存击穿（惊群）。`getOrLoad` 用单飞把它压成一次：
// 第一个请求当 loader，其余阻塞等它的结果，而不是各打一次库。
// 手写而不引 `x/sync/singleflight`：那样会把「单值缓存」和
// 「多键单飞组」两种语义揉在一起，而这里每个 `ttlCache` 只有一个键。
//
// # 缓存值是可共享的（R66 审计口径）
//
// `get` 返回的是**同一个值**（切片/结构体按值拷贝，但切片底层数组、
// map 引用都共享）。调用方必须只读。
//
// 出参分三类：
//   - **不可变**：`int64`（adminUsersCountCache）、`[]byte` 只读片段 —
//     无共享写风险；
//   - **返回处深拷贝**：含 map 的出参（`shopCache` / `tasksCache` /
//     `signInCalendarCache`）在 loader 之外先 clone，见 normalize.go 的
//     `clone*` 系列；`economyCache` 由 handler 的 `NormalizeNilSlices`
//     深拷贝（R64）；
//   - **共享只读**：纯值类型切片（`leaderboardCache` / `dashboardCache`）
//     只做 JSON 编码，不复制 —— 见对应返回点注释与成本测算。
type ttlCache[T any] struct {
	mu  sync.Mutex
	at  time.Time
	val T
	ok  bool
	// inflight 非 nil 表示已有一个 goroutine 正在加载。后到的goroutine
	// 不复算，转而等这份结果。零值 nil = 无在途加载，结构体零值仍可用。
	inflight *loadCall[T]
	// gen 在 flush 时递增：加载是在锁外跑的，若期间被失效，加载结果
	// 不得写回（否则 flush 最多变成「再等一个 TTL」）。零值即可用。
	gen uint64
	// hits/misses 是缓存命中/未命中计数（getOrLoad 口径），供 /metrics 观测。
	// 原子计数而非在 mu 下：读侧（/metrics）不应与写路径抢同一把锁。
	hits   atomic.Int64
	misses atomic.Int64
}

// loadCall 表示一次正在进行的加载。等待者阻塞在 done 上，
// 加载完成后（无论成败）读 val / err。
type loadCall[T any] struct {
	done chan struct{}
	val  T
	err  error
}

// get 在 TTL 内返回值。
//
// `ttl <= 0` 恒不命中 —— 这是「关闭缓存」的表达方式，也是测试与
// 排障时的开关（把环境变量设成 0 即回到「每次查库」）。
//
// 过期判断走 cacheEntryExpired：时钟回拨（now 早于 at）一律视为过期，
// 避免回拨窗口内「负数 < ttl」被误判成命中而吐出旧值。
func (c *ttlCache[T]) get(now time.Time, ttl time.Duration) (T, bool) {
	var zero T
	if ttl <= 0 {
		return zero, false
	}
	c.mu.Lock()
	defer c.mu.Unlock()
	if !c.ok || cacheEntryExpired(now, c.at, ttl) {
		return zero, false
	}
	return c.val, true
}

func (c *ttlCache[T]) put(v T, now time.Time) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.val = v
	c.at = now
	c.ok = true
}

// snapshotGen 返回当前失效代际。用于事务内「未命中后回填」路径：
// 若加载期间发生了 flush（gen 变化），回填必须放弃，否则会把已失效的旧值写回。
func (c *ttlCache[T]) snapshotGen() uint64 {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.gen
}

// putIfGen 仅在 gen 未变时写入缓存；gen 变化说明期间发生过 flush，写入会复活旧值。
func (c *ttlCache[T]) putIfGen(v T, now time.Time, gen uint64) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.gen != gen {
		return
	}
	c.val = v
	c.at = now
	c.ok = true
}

// cacheEntryExpired 判断条目是否过期。
//
// 时钟回拨时 now 早于 at：`now.Sub(at)` 是很大的负数，若直接拿它和 ttl
// 比较，「now - at >= ttl」永远为假 —— 旧值会被误判成命中。因此把
// `now.Before(at)`（严格早于）一律视为过期，宁可重新加载一次；
// 同刻（now == at）仍按未过期处理，保证 put 后立即 get 命中。
func cacheEntryExpired(now, at time.Time, ttl time.Duration) bool {
	return now.Before(at) || now.Sub(at) >= ttl
}

// getOrLoad 命中即返回；未命中则加载，且**并发未命中只加载一次**（singleflight）。
//
// 这是 `get` + `load` + `put` 的合并版，用来替换调用方手写的
// 「先 get、miss 再算、算完 put」—— 那种写法在 TTL 边界会把同一份
// 昂贵计算并发跑 N 遍（缓存击穿）。收敛到这里后，惊群被压成一次。
//
// 语义与分别调用 `get`/`put` 完全一致：
//   - `ttl <= 0` 每次都加载（关闭缓存的表达方式不变）；
//   - 加载**失败不缓存**：等待者拿到同一个 error，下一个请求会重试，
//     不会把一次失败固化成 15~30 秒的假数据。
//
// `load` 在锁外执行，绝不会持锁跑查询。
//
// ⚠️ **禁止在事务作用域内调用**（DB.Tx 闭包及其下游函数）。
//
// 未命中时 loader 会从连接池**再取一条**连接执行查询；而事务调用方
// 手里已经占着一条。并发 ≥ 池上限且缓存冷时：N 个事务占满池互等
// loader、loader 等池连接 —— PG 侧完全不可见，表现为 503 刷屏
// 30~60s（R82 的 tasksCache 死锁，pool_deadlock_r82_test 守）。
// 事务内需要缓存数据时，用「命中走内存、未命中用事务自己的连接加载」
// 的形状（见 taskConfigsForTx），或把 getOrLoad 挪到事务开始之前。
// 静态守卫：tx_pool_guard_test.go（事务作用域内出现本调用即红）。
//
// # 加载上下文与首个请求解耦（第 3 轮）
//
// `load` 收到的 ctx 不是请求的 ctx：它是 `WithoutCancel(请求ctx)` 加一份
// **独立超时**。原因：单飞之下 loader 是"第一个未命中请求"，若直接用它的
// 请求 ctx 查库，这个客户端断连/超时就会取消加载 —— 所有等待者一起失败、
// 缓存也不落，一次抖动把整段 TTL 的价值清零。加载是给**所有等待者**服务的，
// 生命周期不该绑在触发它的那一个请求上。
//
// 独立超时（cacheLoadTimeout）保证断连后的加载不会无限期占用 inflight；
// 请求 ctx 的 value（如追踪元数据）经 WithoutCancel 保留。
func (c *ttlCache[T]) getOrLoad(ctx context.Context, now time.Time, ttl time.Duration, load func(ctx context.Context) (T, error)) (T, error) {
	// 快路径：TTL 内命中，不碰 inflight。
	if v, ok := c.get(now, ttl); ok {
		c.hits.Add(1)
		return v, nil
	}
	// 未命中即计入 misses（只计一次）：无论是自己加载还是等别人的结果，
	// 都代表「这次请求没能直接从热缓存拿到」。
	c.misses.Add(1)
	c.mu.Lock()
	// 双检：等锁期间可能刚有别的goroutine加载完并 put。
	if c.ok && !cacheEntryExpired(now, c.at, ttl) {
		v := c.val
		c.mu.Unlock()
		return v, nil
	}
	if c.inflight != nil {
		// 已有人在加载：等它的结果，不重复打库。
		call := c.inflight
		c.mu.Unlock()
		select {
		case <-call.done:
			return call.val, call.err
		case <-ctx.Done():
			var zero T
			return zero, ctx.Err()
		}
	}
	// 我来当这次加载的 loader。
	call := &loadCall[T]{done: make(chan struct{})}
	c.inflight = call
	gen := c.gen
	c.mu.Unlock()

	// loader 的 ctx 与首请求解耦：取消不传播，仅保留 value 与独立超时。
	loadCtx, cancel := context.WithTimeout(context.WithoutCancel(ctx), cacheLoadTimeout)
	defer cancel()
	// 收尾必须走 defer：loader panic 时若跳过清理，inflight 会永远非 nil，
	// 这个缓存键之后每次调用都卡在 <-call.done 上（HTTP 层 recover 之后
	// 进程还活着，但该键已死到重启）。
	completed := false
	defer func() {
		c.mu.Lock()
		if !completed {
			call.err = errCacheLoadPanicked
		}
		// 加载期间可能被 flush：代次变了就不写回，避免把旧值重新钉进缓存。
		if completed && call.err == nil && c.gen == gen {
			c.val, c.at, c.ok = call.val, time.Now(), true
		}
		// 只清理自己那一轮：flush 会把 inflight 摘掉，之后新到的调用方
		// 可能已经挂起了一轮新的加载；旧加载收尾时不能把它误清空。
		if c.inflight == call {
			c.inflight = nil
		}
		c.mu.Unlock()
		// close 之前的写（val/err/inflight=nil）对 <-done 之后可见，
		// 这是等待者能安全读 call.val/err 的 happens-before 保证。
		close(call.done)
	}()
	call.val, call.err = load(loadCtx)
	completed = true
	return call.val, call.err
}

// flush 立刻失效。
//
// 用途：测试里「改完数据要读到新值」，以及将来运营点「刷新」。
//
// 除了清值与递增代次，还要摘掉 inflight：否则 flush 之后、旧加载完成之前
// 到来的调用方会加入那一轮加载，拿到写前旧值（且因代次已变不会被缓存，
// 下一个调用方又重新加载一次）。已经等在旧加载上的调用方仍拿旧结果，
// 那是它们发起时合法的快照；flush 之后新到的调用方必须重新加载。
func (c *ttlCache[T]) flush() {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.ok = false
	c.gen++
	c.inflight = nil
	var zero T
	c.val = zero
}

// Stats 返回命中/未命中计数（getOrLoad 口径）。
func (c *ttlCache[T]) Stats() (hits, misses int64) {
	return c.hits.Load(), c.misses.Load()
}
