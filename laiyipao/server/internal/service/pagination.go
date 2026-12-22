// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// clampLimit 统一分页条数语义：非正数 → 缺省值；超过上限 → **夹到上限**。
//
// 不要写回 `if limit <= 0 || limit > maxLimit { limit = defLimit }`：
// 那样 `?limit=9999` 与 `?limit=0` 得到同一个结果，客户端「要更多」
// 反而拿到**比上限更少**的行，且不报错。公告列表早已按夹取口径实现
// （announcement.go 的 switch），这里把其余列表端点收口到同一语义。
func clampLimit(limit, defLimit, maxLimit int) int {
	switch {
	case limit <= 0:
		return defLimit
	case limit > maxLimit:
		return maxLimit
	default:
		return limit
	}
}

// AdminKeysetLimit 是带 next_cursor 的后台列表（/admin/users、/admin/battles）
// 的分页条数口径：缺省 50、上限 200。
//
// 导出是因为 HTTP 层判定「还有没有下一页」时必须用**生效后**的值：
// 服务层会把 limit 夹到 [1,200]，用原始请求值比较（`len(items) == limit`）
// 时 limit=0/-1/201/500 永远不相等 → next_cursor 恒空 → 尾部数据翻不到。
// 这正是 R131 G1 在 /admin/users 上修过的坑，/admin/battles 当时漏改。
func AdminKeysetLimit(limit int) int {
	return clampLimit(limit, 50, 200)
}
