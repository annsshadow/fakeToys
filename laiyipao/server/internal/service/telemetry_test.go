// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package service

import (
	"context"
	"errors"
	"testing"
)

// TestIngestEventsRejectsOversizedBatch 校验服务端容量上限（无 DB，本地可跑）。
func TestIngestEventsRejectsOversizedBatch(t *testing.T) {
	s := &Service{}
	in := make([]IncomingTelemetryEvent, TelemetryBatchMaxEvents+1)
	_, err := s.IngestEvents(context.Background(), 1, in)
	if !errors.Is(err, ErrBadInput) {
		t.Fatalf("超批应返回 ErrBadInput，实际 %v", err)
	}
}

// TestIngestEventsEmptyBatch 空批直接成功，不碰 DB。
func TestIngestEventsEmptyBatch(t *testing.T) {
	s := &Service{}
	n, err := s.IngestEvents(context.Background(), 1, nil)
	if err != nil || n != 0 {
		t.Fatalf("空批应 (0,nil)，实际 (%d,%v)", n, err)
	}
}
