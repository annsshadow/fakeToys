// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

import (
	"context"
	"reflect"
	"testing"
)

// #721：预设必须保留技能空槽的真实下标，不能把稀疏配置压缩成连续数组。
func TestT4PresetPreservesSparseSkillSlots(t *testing.T) {
	ts := openScratchService(t)
	ctx := context.Background()
	uid := ts.newUser(t, ctx)
	rows, err := ts.pool.Query(ctx, `SELECT us.skill_id FROM user_skills us JOIN skills s ON s.id = us.skill_id WHERE us.user_id = $1 AND s.kind = 'active' ORDER BY us.skill_id LIMIT 2`, uid)
	if err != nil {
		t.Fatalf("load active skills: %v", err)
	}
	var ids []int
	for rows.Next() {
		var id int
		if err := rows.Scan(&id); err != nil {
			t.Fatalf("scan active skill: %v", err)
		}
		ids = append(ids, id)
	}
	rows.Close()
	if len(ids) != 2 {
		t.Fatalf("新号应至少解锁 2 个主动技能，实际 %v", ids)
	}
	a, b := ids[0], ids[1]

	cases := []struct {
		name         string
		slots        []int
		presetSkills []int // 全空配置无槽位行，预设保存为空数组
	}{
		{name: "稀疏槽位", slots: []int{0, a, 0, b}},
		{name: "仅非零槽", slots: []int{0, 0, 0, b}},
		{name: "连续槽位", slots: []int{a, b, 0, 0}, presetSkills: []int{a, b}}, // 末尾空槽可省略
		{name: "全空配置", slots: []int{0, 0, 0, 0}, presetSkills: []int{}},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			got, err := ts.SaveLoadout(ctx, uid, SaveLoadoutInput{SkillIDs: tc.slots})
			if err != nil {
				t.Fatalf("SaveLoadout: %v", err)
			}
			if !reflect.DeepEqual(got, tc.slots) {
				t.Fatalf("SaveLoadout 回显 %v，期望 %v", got, tc.slots)
			}
			preset, err := ts.SaveCurrentPreset(ctx, uid, tc.name)
			if err != nil {
				t.Fatalf("SaveCurrentPreset: %v", err)
			}
			wantPreset := tc.presetSkills
			if wantPreset == nil {
				wantPreset = tc.slots
			}
			if !reflect.DeepEqual(preset.Slots.Skills, wantPreset) {
				t.Errorf("预设保存 skills=%v，期望 %v", preset.Slots.Skills, wantPreset)
			}
			list, err := ts.ListPresets(ctx, uid)
			if err != nil {
				t.Fatalf("ListPresets: %v", err)
			}
			var found bool
			for _, p := range list {
				if p.ID == preset.ID {
					found = true
					if !reflect.DeepEqual(p.Slots.Skills, wantPreset) {
						t.Errorf("预设列表 skills=%v，期望 %v", p.Slots.Skills, wantPreset)
					}
				}
			}
			if !found {
				t.Fatal("新建预设不在列表中")
			}
			// 保存预设不能改变当前出战构筑。
			current := make([]int, len(tc.slots))
			rows, err := ts.pool.Query(ctx, `SELECT slot, skill_id FROM user_skill_slots WHERE user_id = $1 ORDER BY slot`, uid)
			if err != nil {
				t.Fatalf("query current slots: %v", err)
			}
			for rows.Next() {
				var slot, id int
				if err := rows.Scan(&slot, &id); err != nil {
					t.Fatalf("scan current slot: %v", err)
				}
				current[slot] = id
			}
			rows.Close()
			if !reflect.DeepEqual(current, tc.slots) {
				t.Errorf("保存预设后当前构筑=%v，期望 %v", current, tc.slots)
			}
			// 按客户端真实逻辑把 slots.skills 交回 PUT /me/loadout。
			restored, err := ts.SaveLoadout(ctx, uid, SaveLoadoutInput{SkillIDs: preset.Slots.Skills})
			if err != nil {
				t.Fatalf("重新应用预设: %v", err)
			}
			if !reflect.DeepEqual(restored, wantPreset) {
				t.Errorf("重新应用后 skills=%v，期望 %v", restored, wantPreset)
			}
		})
	}
}
