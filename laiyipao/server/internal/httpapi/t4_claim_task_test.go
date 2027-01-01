// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package httpapi

import (
	"testing"

	"github.com/gofiber/fiber/v3"
)

// #482：claimTask 的 task id 必须是正整数且不超 int4 上界。
func TestT4ClaimTaskRejectsNonPositiveID(t *testing.T) {
	e := newE2E(t)
	_, tok := e.loginGuest(t, "claimtask_nonpositive", "任务下界")
	for _, id := range []string{"0", "-1", "-2147483648"} {
		st, body := e.post(t, "/api/v1/tasks/"+id+"/claim", tok, nil)
		if st != fiber.StatusBadRequest {
			t.Errorf("claimTask id=%s 应 400 bad_input，实际 %d %v", id, st, body)
		}
	}
}
