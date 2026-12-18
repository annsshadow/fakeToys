// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import "time"

// RetentionCohort 是一个首访日 cohort 的留存摘要。
//
// Users 是该 cohort 的用户数（分母），D1/D7 是首访日后第 1/7 天仍有事件的用户数。
type RetentionCohort struct {
	FirstDay time.Time
	Users    int64
	D1       int64
	D7       int64
}

// RetentionDay 返回首访日 + n 的业务日，以及该 Dn 是否已经可以判定。
//
// 口径：只有 firstDay+n 这一天已经过去（按 Asia/Shanghai 业务日，<= today）
// 才有意义。未来 cohort 的 Dn 不是「0 留存」而是「还没发生」：
// 调用方必须把两者分开（接口里 Ready=false、值回 0），
// 否则新 cohort 会被误读成流失。
func RetentionDay(firstDay time.Time, n int, today time.Time) (time.Time, bool) {
	day := TelemetryDay(firstDay).AddDate(0, 0, n)
	return day, !day.After(TelemetryDay(today))
}
