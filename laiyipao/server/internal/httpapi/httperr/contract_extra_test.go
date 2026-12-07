// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package httperr_test

import (
	"errors"
	"testing"

	"github.com/laiyipao/server/internal/httpapi/httperr"
)

func TestContractAndErrorContract(t *testing.T) {
	cases := []struct {
		code   string
		status int
		retry  string
	}{
		{httperr.CodeRateLimited, 429, "60"},
		{httperr.CodeInternalError, 500, ""},
		{httperr.CodeServiceUnavailable, 503, "5"},
		{httperr.CodeExportBusy, 503, "3"},
		{httperr.CodeDBUnavailable, 503, "5"},
	}
	for _, tc := range cases {
		st, ra, ok := httperr.Contract(tc.code)
		if !ok || st != tc.status || ra != tc.retry {
			t.Errorf("Contract(%q)=(%d,%q,%v)", tc.code, st, ra, ok)
		}
	}
	if st, _, ok := httperr.Contract("NOT_A_CONTRACT"); ok || st != 0 {
		t.Errorf("非契约码 must not map: %d %v", st, ok)
	}
	cs := httperr.Contracts()
	if len(cs) < len(cases) {
		t.Errorf("Contracts 缺项: %d", len(cs))
	}
	for _, c := range cases {
		if _, ok := cs[c.code]; !ok {
			t.Errorf("Contracts 缺 %s", c.code)
		}
	}
	if _, ok := httperr.NonContractCodes()[httperr.CodeHTTPError]; !ok {
		t.Error("NonContractCodes 应含 CodeHTTPError")
	}
}

func TestErrorEntryAndSetLoggers(t *testing.T) {
	e := httperr.New(422, "BAD_INPUT", "坏输入")
	if e.Error() != "坏输入" {
		t.Fatalf("Error() 格式错误: %q", e.Error())
	}
	var warned, errored int
	httperr.SetLoggers(func(format string, args ...any) { warned++ }, func(format string, args ...any) { errored++ })
	defer httperr.SetLoggers(func(string, ...any) {}, func(string, ...any) {})
	_ = errors.New("x")
	if warned != 0 || errored != 0 {
		t.Errorf("SetLoggers 不应自行触发日志: %d/%d", warned, errored)
	}
}
