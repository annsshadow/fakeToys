// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

package main

import (
	"reflect"
	"strings"
	"testing"
	"time"
)

// TestBuildPlanAll 钉住默认展开：场景按固定顺序全部执行，并发/时长原样带入。
func TestBuildPlanAll(t *testing.T) {
	p, err := buildPlan("all", 20, 12*time.Second)
	if err != nil {
		t.Fatalf("all 场景不应报错: %v", err)
	}
	want := []string{"guest", "login", "refresh", "signin", "taskclaim", "redeem", "mebattles", "settle"}
	if !reflect.DeepEqual(p.Scenarios, want) {
		t.Fatalf("all 场景顺序错误: got %v want %v", p.Scenarios, want)
	}
	if p.Conc != 20 || p.Dur != 12*time.Second {
		t.Fatalf("并发/时长未原样带入: got c=%d dur=%v", p.Conc, p.Dur)
	}
}

// TestBuildPlanSingleScenario 钉住单场景白名单：每个已知场景只生成一项。
func TestBuildPlanSingleScenario(t *testing.T) {
	for _, name := range scenarioOrder {
		p, err := buildPlan(name, 5, 3*time.Second)
		if err != nil {
			t.Fatalf("场景 %s 不应报错: %v", name, err)
		}
		if !reflect.DeepEqual(p.Scenarios, []string{name}) {
			t.Fatalf("场景 %s 应只生成 1 项: got %v", name, p.Scenarios)
		}
	}
}

// TestBuildPlanRejectsUnknownScenario 还原真实后果：拼错场景名旧逻辑静默跑 0 场景、
// results 为空、fail=false、进程 exit 0（假绿）。计划生成必须显式拒绝。
func TestBuildPlanRejectsUnknownScenario(t *testing.T) {
	_, err := buildPlan("get", 20, 12*time.Second)
	if err == nil {
		t.Fatal("拼错场景名 get 必须报错，否则静默跑 0 场景仍 PASS（假绿）")
	}
	if !strings.Contains(err.Error(), "get") {
		t.Fatalf("错误信息应含非法场景名，got %q", err.Error())
	}
}

// TestBuildPlanRejectsBadConc 还原真实后果：c<=0 产生 0 样本，pct([],0.95)=0<=budget
// 且 ErrRate=0，report 判 PASS（假绿）。计划生成必须显式拒绝非正并发。
func TestBuildPlanRejectsBadConc(t *testing.T) {
	for _, c := range []int{0, -1, -20} {
		_, err := buildPlan("all", c, 12*time.Second)
		if err == nil {
			t.Fatalf("c=%d 必须报错，否则 0 样本 p95=0<=budget 判 PASS（假绿）", c)
		}
	}
}

// TestBuildPlanRejectsBadDuration 还原真实后果：d<=0 同样产生 0 样本而假绿。
func TestBuildPlanRejectsBadDuration(t *testing.T) {
	for _, d := range []time.Duration{0, -time.Second, -12 * time.Second} {
		_, err := buildPlan("all", 20, d)
		if err == nil {
			t.Fatalf("d=%v 必须报错，否则 0 样本判 PASS（假绿）", d)
		}
	}
}
