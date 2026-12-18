// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"sort"
	"time"
	"unicode/utf8"
)

// BusinessTimeZone 是业务日界的时区名（唯一来源）。
//
// config.BusinessTimeZone 直接引用它，不许再写第二份字面量：
// 签到/任务/商城/看板与埋点的「今天」必须是同一天。
const BusinessTimeZone = "Asia/Shanghai"

// telemetryLocation 是 C13 埋点的业务日界时区。
//
// Asia/Shanghai 自 1991 年起无夏令时，固定偏移与真实规则一致；
// 优先按名字解析（与 config/service 同源），镜像缺 tzdata 时退回固定 +08:00。
// DAU / 留存 / 漏斗一律用它归一。
var telemetryLocation = loadTelemetryLocation()

func loadTelemetryLocation() *time.Location {
	loc, err := time.LoadLocation(BusinessTimeZone)
	if err != nil {
		return time.FixedZone(BusinessTimeZone, 8*60*60)
	}
	return loc
}

// 漏斗口径常量：app_open → page_view(stage) → battle_start(level=1)
// → battle_end(win, level=1) → 次日 app_open。集中定义避免各端各写一份。
const (
	TelemetryFunnelEntryPage  = "stage"
	TelemetryFunnelFirstLevel = "1"
	TelemetryFunnelWinResult  = "win"
)

// TelemetryDetailRetentionDays 是埋点明细 client_events 的保留期（天）。
//
// 它是两个地方的**同一来源**，两边必须一起改：
//   - cmd/prune 的 --client-events-days 下限（保留期不能短于它）；
//   - 接收侧（service.IngestEvents）对「迟到事件」的判定：日汇总的 DAU 去重
//     靠明细里 EXISTS 查同一天的同用户事件，明细被清掉之后再来一条当天的事件
//     就会被当成当天首次出现而重复 +1。事件迟到超过保留期就只落明细、
//     不再动日汇总。
//
// 90 天来自 00032 迁移的表注释（“保留期 90 天”）与运营回溯需求。
const TelemetryDetailRetentionDays = 90

// TelemetryMaxClockAhead 是接收侧容忍的客户端时钟超前量：
// 事件不可能发生在未来，超过这个量一律按服务端当前时间记。
const TelemetryMaxClockAhead = 5 * time.Minute

// TelemetryDay 把时间戳归一到 Asia/Shanghai 业务日零点。
// DAU 的「当日」、留存的「首访日 / D1 / D7 / D30」都基于它，
// 绝不用 time.Local（那会随部署环境的 TZ 漂移）。
func TelemetryDay(ts time.Time) time.Time {
	y, m, d := ts.In(telemetryLocation).Date()
	return time.Date(y, m, d, 0, 0, 0, 0, telemetryLocation)
}

// TelemetryEvents 是 C13 唯一权威事件白名单（客户端与服务端共同口径）。
var TelemetryEvents = map[string]bool{
	"app_open": true, "page_view": true, "battle_start": true,
	"battle_end": true, "battle_abandon": true, "energy_block": true,
	"shop_view": true, "purchase": true, "signin": true, "error": true,
}

// TelemetryAllowedProps 是服务端二次裁剪白名单：即便客户端发来额外键也不信任。
var TelemetryAllowedProps = map[string]map[string]bool{
	"app_open":       {"session_id": true, "config_version": true},
	"page_view":      {"page": true},
	"battle_start":   {"level_id": true, "token_id": true, "seed_prefix": true, "build_hash": true},
	"battle_end":     {"token_id": true, "level_id": true, "result": true, "duration_ms": true, "reactions_used": true},
	"battle_abandon": {"token_id": true, "reason": true},
	"energy_block":   {"level_id": true},
	"shop_view":      {"page": true},
	"purchase":       {"item_id": true, "result": true},
	"signin":         {"day_index": true},
	"error":          {"error_code": true, "path": true, "http_status": true},
}

var telemetryDeniedFragments = []string{
	"token", "authorization", "password", "secret", "device", "fingerprint",
	"imei", "latitude", "longitude", "location", "nickname", "replay_hash",
}

// telemetryDeniedExempt 是「名字含禁用片段、但确定不是凭证」的白名单键。
//
// 目前只有 token_id：它是 battle_tokens.id（自增整数），不是 bearer 凭证，
// 而 TelemetryAllowedProps 明确把它列进 battle_start / battle_end / battle_abandon。
// 禁用片段是子串匹配，"token" 会把这条策展过的白名单项永远剥掉（死条目）。
//
// ⚠️ 只按**精确键**豁免，不做「白名单整体豁免」：后者会让禁用片段表变成死代码
// （非白名单键本来就被白名单丢掉），将来有人把 access_token 加进白名单时，
// 第二道闸就没了。凭证类的键不在这里。
var telemetryDeniedExempt = map[string]bool{"token_id": true}

// telemetryKeyDenied 报告一个键是否被禁用片段否决（精确豁免键除外）。
func telemetryKeyDenied(key string) bool {
	if telemetryDeniedExempt[key] {
		return false
	}
	for _, frag := range telemetryDeniedFragments {
		if containsFold(key, frag) {
			return true
		}
	}
	return false
}

// SanitizeTelemetryProps 按事件白名单裁剪属性：只保留字符串标量、去掉禁用词键、
// 截到 64 **字节**（不切断 UTF-8 码点，见下）。
// 服务端绝不信任客户端的键集合——这是隐私防线的第二道闸。
func SanitizeTelemetryProps(event string, input map[string]string) map[string]string {
	out := make(map[string]string, len(input))
	allowed := TelemetryAllowedProps[event]
	for k, v := range input {
		if !allowed[k] {
			continue
		}
		if telemetryKeyDenied(k) {
			continue
		}
		if len(v) > 64 {
			// 64 是**字节**预算（存储/传输口径），但截断必须落在码点边界上。
			//
			// 直接 `v[:64]` 会把一个多字节字符切成两半：长度为 64 的字符串
			// 从此不再是合法 UTF-8。后果不是「少一个字」而是**值被改写**：
			// json.Marshal 写 client_events.props 时把坏字节换成 U+FFFD，
			// page/level_id 这些维度键还会被聚合进 client_events_daily；
			// 若走 text 列则 PG 直接 22021 拒收整条上报。
			//
			// 回退到最近的码点起点：结果仍是原值的前缀、≤64 字节、合法 UTF-8。
			cut := 64
			for cut > 0 && !utf8.RuneStart(v[cut]) {
				cut--
			}
			v = v[:cut]
		}
		out[k] = v
	}
	return out
}

func containsFold(s, sub string) bool {
	if len(sub) > len(s) {
		return false
	}
	for i := 0; i+len(sub) <= len(s); i++ {
		match := true
		for j := range sub {
			if telemetryLowerByte(s[i+j]) != telemetryLowerByte(sub[j]) {
				match = false
				break
			}
		}
		if match {
			return true
		}
	}
	return false
}

func telemetryLowerByte(b byte) byte {
	if b >= 'A' && b <= 'Z' {
		return b + ('a' - 'A')
	}
	return b
}

// TelemetryEventNames 返回稳定排序的白名单事件名副本（供测试与文档对拍）。
func TelemetryEventNames() []string {
	names := make([]string, 0, len(TelemetryEvents))
	for n := range TelemetryEvents {
		names = append(names, n)
	}
	sort.Strings(names)
	return names
}
