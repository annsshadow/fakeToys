// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package domain

import (
	"strings"
	"testing"
	"time"
	"unicode/utf8"
)

// TestTelemetryAllowlist 锁定 C13 的 10 事件契约与隐私白名单。
func TestTelemetryAllowlist(t *testing.T) {
	want := []string{
		"app_open", "battle_abandon", "battle_end", "battle_start", "energy_block",
		"error", "page_view", "purchase", "shop_view", "signin",
	}
	got := TelemetryEventNames()
	if len(got) != len(want) {
		t.Fatalf("事件数 %d，期望 %d: %v", len(got), len(want), got)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("事件 %d = %s，期望 %s", i, got[i], want[i])
		}
	}
}

// TestSanitizeTelemetryProps 验证服务端二次裁剪：客户端伪造的凭证键、位置、指纹一律剥掉。
func TestSanitizeTelemetryProps(t *testing.T) {
	in := map[string]string{
		"page": "stage", "guest_token": "secret", "Authorization": "Bearer x",
		"device_fingerprint": "abc", "latitude": "31.2", "nickname": "u",
		"replay_hash": "hash", "unknown": "x",
	}
	got := SanitizeTelemetryProps("page_view", in)
	if len(got) != 1 || got["page"] != "stage" {
		t.Fatalf("裁剪结果应只剩 page=stage，实际 %v", got)
	}
	long := make([]byte, 100)
	for i := range long {
		long[i] = 'a'
	}
	got = SanitizeTelemetryProps("error", map[string]string{"error_code": string(long)})
	if len(got["error_code"]) != 64 {
		t.Fatalf("值应截断到 64，实际 %d", len(got["error_code"]))
	}
}

// TestTelemetryDayIsShanghaiNotProcessTZ 锁定 DAU / 留存 / 漏斗的日界口径：
// 北京时间 00:30 必须算当天，而不是 UTC 的前一天。
func TestTelemetryDayIsShanghaiNotProcessTZ(t *testing.T) {
	ts := time.Date(2026, 12, 14, 0, 30, 0, 0, time.FixedZone("CST", 8*60*60))
	day := TelemetryDay(ts)
	if day.Year() != 2026 || day.Month() != 12 || day.Day() != 14 {
		t.Fatalf("Asia/Shanghai 00:30 应属于 12-14，实际 %v", day)
	}
	if day.Hour() != 0 || day.Minute() != 0 || day.Second() != 0 {
		t.Fatalf("日界应归一到零点，实际 %v", day)
	}
	// UTC 视角下这是 12-13 16:30——若用了 UTC 日界会错一天。
	if ts.UTC().Day() != 13 {
		t.Fatalf("测试前置：UTC 应为 13 日，实际 %v", ts.UTC())
	}
}

// TestSanitizeTelemetryPropsTruncatesOnRuneBoundary 钉住「长度上限不得切断
// UTF-8 码点」。
//
// # 为什么这是缺陷而不是口味
//
// 上限按字节判（64），而截断直接 `v[:64]`：一个中文字 3 字节，21 个字加
// 1 个残字节就是 64，最后一字节落在第 22 个字的**中间**。得到的字符串
// 不是合法 UTF-8：
//
//   - 它随后被 json.Marshal 写进 client_events.props（JSONB）时，
//     encoding/json 会把坏字节换成 U+FFFD —— 客户端发的值与库里存的值
//     悄悄不是同一个；page/level_id 还是 client_events_daily 的**维度键**，
//     两个不同的原值可能塌成同一个坏键；
//   - 任何把它当 text 直接落库的路径（VARCHAR/TEXT 列）会被 PG 以
//     22021 invalid byte sequence 拒绝，整条埋点上报失败。
//
// 判据用 utf8.ValidString 而不是「长度等于 64」：长度对坏串同样成立，
// 那正是旧实现能一直绿着的原因。
func TestSanitizeTelemetryPropsTruncatesOnRuneBoundary(t *testing.T) {
	cases := []struct {
		name string
		v    string
	}{
		{"3字节汉字", strings.Repeat("战", 30)},          // 90 字节，第 64 字节在字中
		{"4字节emoji", "a" + strings.Repeat("🎮", 20)}, // 1+80 字节，64 落在 emoji 中
		{"混合宽度", strings.Repeat("ab战", 30)},         // 2+1+3 交替
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			got := SanitizeTelemetryProps("page_view", map[string]string{"page": c.v})["page"]
			if !utf8.ValidString(got) {
				t.Fatalf("截断后的值不是合法 UTF-8（%d 字节）：%q", len(got), got)
			}
			if len(got) > 64 {
				t.Fatalf("截断后 %d 字节，超过上限 64", len(got))
			}
			if !strings.HasPrefix(c.v, got) {
				t.Fatalf("截断必须是原值的前缀：%q 不是 %q 的前缀", got, c.v)
			}
		})
	}
}

// TestSanitizeTelemetryPropsTokenIDKeptOtherSecretsDropped 钉住 C6：
// 白名单里策展过的 token_id 不该被 "token" 子串规则永远剥掉；凭证类键仍然不得保留。
//
// token_id 是 battle_tokens.id（自增整数），不是 bearer 凭证；而
// TelemetryAllowedProps 明确把它列进 battle_start/end/abandon。旧实现先按白名单
// 放行、再按子串否决，于是白名单里的这一项是死条目。
func TestSanitizeTelemetryPropsTokenIDKeptOtherSecretsDropped(t *testing.T) {
	got := SanitizeTelemetryProps("battle_end", map[string]string{
		"token_id":      "42",
		"access_token":  "a",
		"refresh_token": "r",
		"authorization": "Bearer x",
		"guest_token":   "g",
		"level_id":      "7",
	})
	if got["token_id"] != "42" {
		t.Errorf("token_id 是白名单里的非凭证字段，不应被剥掉：%v", got)
	}
	if got["level_id"] != "7" {
		t.Errorf("普通白名单字段不应受影响：%v", got)
	}
	for _, k := range []string{"access_token", "refresh_token", "authorization", "guest_token"} {
		if _, ok := got[k]; ok {
			t.Errorf("凭证类键 %q 不得保留：%v", k, got)
		}
	}
}
