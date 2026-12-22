// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

// t405 分享链路真实路由端到端集成测试（生成 → 解析 → 关卡）。
//
// 为什么是端到端：share 的两个 handler 都是「解析请求 → 调 service → 转响应」的
// 薄层。真正会坏的是整条链路 —— 路由没挂、requireUser 漏挂、JSON tag 拼错、
// service.ErrBadInput 没映射成 400、签名密钥没注入却静默回退弱密钥 —— 这些
// 只有真 app + 真库 + 真中间件才抓得住，单测层的 share_test.go 覆盖不到。
//
// 签名密钥：默认 env 为空（fail-loud 设计）。本文件用 newShareE2E 注入一个
// 测试专用密钥；TestE2EShareMissingKeyFailLoud 反向验证缺密钥时确实 500。
//
// 关于「过期码」：t386 设计（docs/work/laiyipao/notes/2026-12-19-012-share-minimal.md
// §3）里分享码只有 BusinessDay 用于「同日同关卡幂等稳定」，**没有 TTL/过期
// 语义**。因此不存在「过期码」这一类别；畸形/篡改/跨密钥码统一 400。
// TestE2EShareOldBusinessDayStillValid 用实证固定「旧业务日合法签名码仍 200」
// 这一口径，避免后人误加 TTL 造成回归。
//
// 需要已 migrate + seed 的 laiyipao 库（TEST_DATABASE_URL / DATABASE_URL），连不上则 Skip。

import (
	"strings"
	"testing"
	"time"

	"github.com/gofiber/fiber/v3"

	"github.com/laiyipao/server/internal/config"
	"github.com/laiyipao/server/internal/domain"
)

// t405ShareKey 是测试专用签名密钥，与任何真实密钥无关（真值不入库）。
const t405ShareKey = "e2e-t405-sign-key-not-a-real-secret"

// newShareE2E 注入测试签名密钥的完整 app。
func newShareE2E(t *testing.T) *e2e {
	t.Helper()
	return newE2EWith(t, func(cfg *config.Config) {
		cfg.ShareSignKey = t405ShareKey
	})
}

// errCode / errMsg 从 httperr 统一错误体 {"error":{"code","message"}} 取字段。
func errCode(body map[string]any) string {
	e, _ := body["error"].(map[string]any)
	c, _ := e["code"].(string)
	return c
}

func errMsg(body map[string]any) string {
	e, _ := body["error"].(map[string]any)
	m, _ := e["message"].(string)
	return m
}

// tamperShareCode 翻转 payload 段首字符（替换为不同的合法 base64url 字符），
// 得到「结构合法但签名不符」的篡改码。
func tamperShareCode(code string) string {
	parts := strings.SplitN(code, ".", 2)
	if len(parts) != 2 || len(parts[0]) == 0 {
		return code + ".x"
	}
	repl := byte('A')
	if parts[0][0] == repl {
		repl = 'B'
	}
	return string(repl) + parts[0][1:] + "." + parts[1]
}

// TestE2EShareChainGenerateResolve 主链路：登录 → 生成分享码 → 解析 → 关卡一致。
func TestE2EShareChainGenerateResolve(t *testing.T) {
	e := newShareE2E(t)
	_, tok := e.newPlayer(t, "sharechain")

	st, card := e.get(t, "/api/v1/share/card/7", tok)
	if st != fiber.StatusOK {
		t.Fatalf("生成分享码 status=%d body=%v", st, card)
	}
	code, _ := card["code"].(string)
	if code == "" || !strings.Contains(code, ".") {
		t.Fatalf("code 形状不对（应为 payload.sig）：%q", code)
	}
	if num(card, "level_id") != 7 {
		t.Fatalf("生成回包 level_id=%v，期望 7", card["level_id"])
	}
	if title, _ := card["title"].(string); title == "" {
		t.Fatalf("生成回包 title 为空：%v", card)
	}
	if cover, _ := card["cover"].(string); cover == "" {
		t.Fatalf("生成回包 cover 为空：%v", card)
	}

	st, resolved := e.post(t, "/api/v1/share/resolve", tok, map[string]any{"code": code})
	if st != fiber.StatusOK {
		t.Fatalf("解析分享码 status=%d body=%v", st, resolved)
	}
	if num(resolved, "level_id") != 7 {
		t.Fatalf("解析 level_id=%v，期望 7", resolved["level_id"])
	}
	if got, _ := resolved["code"].(string); got != code {
		t.Fatalf("解析回包 code=%q，期望回显 %q", got, code)
	}
}

// TestE2EShareTamperedCode400 篡改码 400 + 错误消息不泄漏密钥/码/内部实现。
func TestE2EShareTamperedCode400(t *testing.T) {
	e := newShareE2E(t)
	_, tok := e.newPlayer(t, "sharetamper")
	st, card := e.get(t, "/api/v1/share/card/7", tok)
	if st != fiber.StatusOK {
		t.Fatalf("前置生成失败 status=%d body=%v", st, card)
	}
	code, _ := card["code"].(string)
	bad := tamperShareCode(code)
	if bad == code {
		t.Fatalf("篡改函数未改变码：%q", code)
	}

	st, body := e.post(t, "/api/v1/share/resolve", tok, map[string]any{"code": bad})
	if st != fiber.StatusBadRequest {
		t.Fatalf("篡改码 status=%d，期望 400；body=%v", st, body)
	}
	if errCode(body) != "bad_input" {
		t.Fatalf("篡改码 error.code=%q，期望 bad_input；body=%v", errCode(body), body)
	}
	msg := errMsg(body)
	for _, leak := range []string{code, t405ShareKey, "HMAC", "hmac", "base64"} {
		if strings.Contains(msg, leak) {
			t.Fatalf("篡改码错误消息泄漏内部信息 %q：%q", leak, msg)
		}
	}
}

// TestE2EShareMalformedCode400 各类畸形码统一 400 bad_input。
func TestE2EShareMalformedCode400(t *testing.T) {
	e := newShareE2E(t)
	_, tok := e.newPlayer(t, "sharemalform")
	for _, bad := range []string{"", "no-dot-here", "a.b.c", ".", "only."} {
		st, body := e.post(t, "/api/v1/share/resolve", tok, map[string]any{"code": bad})
		if st != fiber.StatusBadRequest {
			t.Fatalf("畸形码 %q status=%d，期望 400；body=%v", bad, st, body)
		}
		if errCode(body) != "bad_input" {
			t.Fatalf("畸形码 %q error.code=%q，期望 bad_input；body=%v", bad, errCode(body), body)
		}
	}
}

// TestE2EShareWrongKeyRejected400 跨密钥码被拒：证明 HMAC 校验真实生效。
// 若有人移除 DecodeShareCode 的签名校验，此测试立刻转红（可证伪）。
func TestE2EShareWrongKeyRejected400(t *testing.T) {
	e := newShareE2E(t)
	_, tok := e.newPlayer(t, "sharewrongkey")
	foreign, err := domain.EncodeShareCode("a-completely-different-sign-key", domain.ShareCodePayload{
		LevelID: 7, UserID: 1, BusinessDay: "2026-12-18",
	})
	if err != nil {
		t.Fatalf("构造跨密钥码失败：%v", err)
	}
	st, body := e.post(t, "/api/v1/share/resolve", tok, map[string]any{"code": foreign})
	if st != fiber.StatusBadRequest {
		t.Fatalf("跨密钥码 status=%d，期望 400；body=%v", st, body)
	}
	if errCode(body) != "bad_input" {
		t.Fatalf("跨密钥码 error.code=%q，期望 bad_input；body=%v", errCode(body), body)
	}
}

// TestE2EShareBadLevelID400 非数字/越界关卡 ID 400 bad_input。
func TestE2EShareBadLevelID400(t *testing.T) {
	e := newShareE2E(t)
	_, tok := e.newPlayer(t, "sharebadid")
	for _, id := range []string{"abc", "0", "101", "-1"} {
		st, body := e.get(t, "/api/v1/share/card/"+id, tok)
		if st != fiber.StatusBadRequest {
			t.Fatalf("levelID=%s status=%d，期望 400；body=%v", id, st, body)
		}
		if errCode(body) != "bad_input" {
			t.Fatalf("levelID=%s error.code=%q，期望 bad_input；body=%v", id, errCode(body), body)
		}
	}
}

// TestE2EShareRequiresUser401 两条分享路由都必须 requireUser（无令牌 401）。
func TestE2EShareRequiresUser401(t *testing.T) {
	e := newShareE2E(t)
	st, body := e.get(t, "/api/v1/share/card/7", "")
	if st != fiber.StatusUnauthorized {
		t.Fatalf("生成无令牌 status=%d，期望 401；body=%v", st, body)
	}
	st, body = e.post(t, "/api/v1/share/resolve", "", map[string]any{"code": "a.b"})
	if st != fiber.StatusUnauthorized {
		t.Fatalf("解析无令牌 status=%d，期望 401；body=%v", st, body)
	}
}

// TestE2EShareMissingKeyFailLoud 密钥缺失时生成与解析都 500 internal_error，
// 绝不静默回退到弱默认密钥（t386 的 fail-loud 承诺）。
func TestE2EShareMissingKeyFailLoud(t *testing.T) {
	e := newE2EWith(t, func(cfg *config.Config) {
		cfg.ShareSignKey = ""
	})
	_, tok := e.newPlayer(t, "sharenomkey")
	st, body := e.get(t, "/api/v1/share/card/7", tok)
	// t411：缺签名密钥是**部署配置缺失**，不是代码坏了 → 503 service_unavailable
	// （httperr.classify 对 domain.ErrShareSignKeyMissing 的分支），不再落 500。
	if st != fiber.StatusServiceUnavailable {
		t.Fatalf("缺密钥生成 status=%d，期望 503；body=%v", st, body)
	}
	if errCode(body) != "service_unavailable" {
		t.Fatalf("缺密钥生成 error.code=%q，期望 service_unavailable；body=%v", errCode(body), body)
	}
	st, body = e.post(t, "/api/v1/share/resolve", tok, map[string]any{"code": "a.b"})
	if st != fiber.StatusServiceUnavailable {
		t.Fatalf("缺密钥解析 status=%d，期望 503；body=%v", st, body)
	}
}

// TestE2EShareOldBusinessDayStillValid 固定「分享码无 TTL」口径：
// 很久以前的业务日签发的合法签名码仍应解析成功。
// TestE2EShareTTLPolicy 钉住 t517 的过期口径：
//   - 旧业务日（远超 TTL）的合法签名码 → 410 share_expired（不再是 200）；
//   - 今天的业务日 → 仍在 TTL 内，200 且解析出 level_id。
func TestE2EShareTTLPolicy(t *testing.T) {
	e := newShareE2E(t)
	_, tok := e.newPlayer(t, "sharettl")

	old, err := domain.EncodeShareCode(t405ShareKey, domain.ShareCodePayload{
		LevelID: 9, UserID: 42, BusinessDay: "2020-01-01",
	})
	if err != nil {
		t.Fatalf("构造旧业务日码失败：%v", err)
	}
	st, body := e.post(t, "/api/v1/share/resolve", tok, map[string]any{"code": old})
	if st != fiber.StatusGone {
		t.Fatalf("过期分享码 status=%d body=%v，期望 410", st, body)
	}
	if errCode(body) != "share_expired" {
		t.Fatalf("过期分享码 code=%q，期望 share_expired", errCode(body))
	}

	fresh, err := domain.EncodeShareCode(t405ShareKey, domain.ShareCodePayload{
		LevelID: 9, UserID: 42, BusinessDay: domain.ShareBusinessDay(time.Now()),
	})
	if err != nil {
		t.Fatalf("构造当天码失败：%v", err)
	}
	st, resolved := e.post(t, "/api/v1/share/resolve", tok, map[string]any{"code": fresh})
	if st != fiber.StatusOK {
		t.Fatalf("TTL 内分享码 status=%d body=%v，期望 200", st, resolved)
	}
	if num(resolved, "level_id") != 9 {
		t.Fatalf("解析 level_id=%v，期望 9", resolved["level_id"])
	}
}
