// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
package service

// 体力节奏（EnergyCost × 回复速率）对照表与边界守卫。
//
// 背景：docs/projects/laiyipao/05-已知限制.md 明说「各关 EnergyCost 与回复速率的关系
// 需要一张数值对照表，而那张表不在仓库里」。这里把表落成文档，并用本用例守住
// 「表与生成器/数据库一致、表里无缺行、数值在边界内」。
//
// 数据源（三处，权威层次要分清）：
//   - 生成器：internal/domain/levelgen.go 的 GenerateLevel（EnergyCost = 5 + 章节号）；
//   - 落库：internal/seeder/seed.go 的 seedLevels（INSERT ... ON CONFLICT DO UPDATE）；
//   - 运行期权威：internal/service/level_authority.go 从 levels 表读。
//
// 所以「表里的数」必须同时对得上生成器与 levels 表。

import (
	"context"
	"flag"
	"fmt"
	"os"
	"strings"
	"testing"
	"time"

	"github.com/laiyipao/server/internal/domain"
)

// energyPacingDoc 是对照表文档（相对本包目录）。
const energyPacingDoc = "../../../../docs/work/laiyipao/notes/2026-12-19-005-energy-pacing-table.md"

// minDailyGrossPlays 是节奏下限：最贵的关用毛消耗（不算胜利返还）一天也至少能打这么多局。
//
// 20 是**提案阈值**而不是既有产品值：240 点/天 ÷ 12 = 20。它把「一关要攒多久才打得动」
// 压在一个可讨论的数上；改它要同时改文档与这里，属于产品决定。
const minDailyGrossPlays = 20

// pacingRow 是对照表的一行（全整数，便于逐格对账）。
type pacingRow struct {
	Chapter, StartLevel, EndLevel int
	EnergyCost, MinutesPerPlay    int
	PlaysFromFull, PlaysPerDay    int
	NetCostOnWin, NetPlaysPerDay  int
}

// energyPerDay 是一天自然恢复的体力（由回复间隔推导，不另写常数）。
func energyPerDay() int { return int((24 * time.Hour) / walletEnergyPerInterval) }

// generatedLevels 取生成器的全部关卡，并先验规模。
func generatedLevels(t *testing.T) []domain.GeneratedLevel {
	t.Helper()
	levels := domain.GenerateAllLevels()
	if len(levels) != domain.TotalLevels {
		t.Fatalf("生成器给出 %d 关，期望 %d", len(levels), domain.TotalLevels)
	}
	return levels
}

// expectedRows 从生成器算出应有的对照表（文档里的表就是它的渲染）。
func expectedRows(t *testing.T) []pacingRow {
	t.Helper()
	levels := generatedLevels(t)
	byID := map[int]domain.GeneratedLevel{}
	for _, gl := range levels {
		byID[gl.ID] = gl
	}
	drop := domain.DefaultDropRates()
	perDay := energyPerDay()
	var rows []pacingRow
	for _, ch := range domain.AllChapters() {
		first, ok := byID[ch.StartLevel]
		if !ok {
			t.Fatalf("生成器缺章节 %d 的首关 %d", ch.ID, ch.StartLevel)
		}
		cost := first.EnergyCost
		net := cost - int(drop.EnergyOnWin)
		rows = append(rows, pacingRow{
			Chapter:        ch.ID,
			StartLevel:     ch.StartLevel,
			EndLevel:       ch.EndLevel,
			EnergyCost:     cost,
			MinutesPerPlay: cost * int(walletEnergyPerInterval/time.Minute),
			PlaysFromFull:  walletEnergyMax / cost,
			PlaysPerDay:    perDay / cost,
			NetCostOnWin:   net,
			NetPlaysPerDay: perDay / net,
		})
	}
	return rows
}

// checkPacingRows 是判据本体：返回问题清单，空即通过。
//
// 分成纯函数是为了能注入错误行做反证（见 TestEnergyPacingCheckerCatchesInjection）。
func checkPacingRows(levels []domain.GeneratedLevel, rows []pacingRow) []string {
	var problems []string
	byID := map[int]domain.GeneratedLevel{}
	for _, gl := range levels {
		byID[gl.ID] = gl
	}
	rowByChapter := map[int]pacingRow{}
	for _, row := range rows {
		if _, dup := rowByChapter[row.Chapter]; dup {
			problems = append(problems, fmt.Sprintf("章节 %d 在表里出现多次", row.Chapter))
		}
		rowByChapter[row.Chapter] = row
	}
	drop := domain.DefaultDropRates()
	perDay := energyPerDay()
	for _, ch := range domain.AllChapters() {
		row, ok := rowByChapter[ch.ID]
		if !ok {
			problems = append(problems, fmt.Sprintf("表里缺章节 %d（%s）", ch.ID, ch.Name))
			continue
		}
		if row.StartLevel != ch.StartLevel || row.EndLevel != ch.EndLevel {
			problems = append(problems, fmt.Sprintf(
				"章节 %d 的关卡范围是 %d-%d，表里写 %d-%d",
				ch.ID, ch.StartLevel, ch.EndLevel, row.StartLevel, row.EndLevel))
		}
		for id := ch.StartLevel; id <= ch.EndLevel; id++ {
			gl, ok := byID[id]
			if !ok {
				problems = append(problems, fmt.Sprintf("生成器缺关卡 %d（章节 %d）", id, ch.ID))
				continue
			}
			if gl.Chapter != ch.ID {
				problems = append(problems, fmt.Sprintf("关卡 %d 的章节是 %d，应为 %d", id, gl.Chapter, ch.ID))
			}
			if gl.EnergyCost != row.EnergyCost {
				problems = append(problems, fmt.Sprintf(
					"关卡 %d 的 EnergyCost=%d，表里章节行写 %d", id, gl.EnergyCost, row.EnergyCost))
			}
		}
		cost := byID[ch.StartLevel].EnergyCost
		if cost <= 0 {
			problems = append(problems, fmt.Sprintf("章节 %d 的 EnergyCost=%d 不是正数", ch.ID, cost))
			continue
		}
		net := cost - int(drop.EnergyOnWin)
		want := pacingRow{
			Chapter: ch.ID, StartLevel: ch.StartLevel, EndLevel: ch.EndLevel,
			EnergyCost:     cost,
			MinutesPerPlay: cost * int(walletEnergyPerInterval/time.Minute),
			PlaysFromFull:  walletEnergyMax / cost,
			PlaysPerDay:    perDay / cost,
			NetCostOnWin:   net,
			NetPlaysPerDay: perDay / net,
		}
		if row != want {
			problems = append(problems, fmt.Sprintf("章节 %d 行与生成器算出的不一致：表 %+v，应 %+v", ch.ID, row, want))
		}
		// 边界：胜利返还不能把一局变成免费（否则可无限打）；满体力至少打得动一局；
		// 最贵的一关也要守住每日可打局数下限。
		if cost <= int(drop.EnergyOnWin) {
			problems = append(problems, fmt.Sprintf(
				"章节 %d 的 EnergyCost=%d 不大于胜利返还 %d ⇒ 通关零净耗，可无限打",
				ch.ID, cost, drop.EnergyOnWin))
		}
		if cost > walletEnergyMax {
			problems = append(problems, fmt.Sprintf(
				"章节 %d 的 EnergyCost=%d 超过体力上限 %d ⇒ 满体力也开不了局",
				ch.ID, cost, walletEnergyMax))
		}
		if perDay/cost < minDailyGrossPlays {
			problems = append(problems, fmt.Sprintf(
				"章节 %d 毛消耗每日只能打 %d 局，低于下限 %d",
				ch.ID, perDay/cost, minDailyGrossPlays))
		}
	}
	return problems
}

// parsePacingTable 从 Markdown 里取对照表行：首格是章节号、共九格整数。
func parsePacingTable(text string) []pacingRow {
	var rows []pacingRow
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSpace(line)
		if !strings.HasPrefix(line, "|") {
			continue
		}
		cells := strings.Split(strings.Trim(line, "|"), "|")
		if len(cells) != 9 {
			continue
		}
		var nums [9]int
		ok := true
		for i, cell := range cells {
			if _, err := fmt.Sscanf(strings.TrimSpace(cell), "%d", &nums[i]); err != nil {
				ok = false
				break
			}
		}
		if !ok {
			continue
		}
		rows = append(rows, pacingRow{
			Chapter: nums[0], StartLevel: nums[1], EndLevel: nums[2],
			EnergyCost: nums[3], MinutesPerPlay: nums[4],
			PlaysFromFull: nums[5], PlaysPerDay: nums[6],
			NetCostOnWin: nums[7], NetPlaysPerDay: nums[8],
		})
	}
	return rows
}

// markdownPacingTable 渲染文档里的那张表（生成命令见 TestEnergyPacingTableDoc 的 flag）。
func markdownPacingTable(rows []pacingRow) string {
	var b strings.Builder
	b.WriteString("| 章节 | 起始关 | 结束关 | EnergyCost | 单局回复(分钟) | 满体力可打 | 毛打/天 | 胜利净耗 | 胜利净打/天 |\n")
	b.WriteString("|---|---|---|---|---|---|---|---|---|\n")
	for _, row := range rows {
		fmt.Fprintf(&b, "| %d | %d | %d | %d | %d | %d | %d | %d | %d |\n",
			row.Chapter, row.StartLevel, row.EndLevel, row.EnergyCost,
			row.MinutesPerPlay, row.PlaysFromFull, row.PlaysPerDay,
			row.NetCostOnWin, row.NetPlaysPerDay)
	}
	return b.String()
}

var printPacingTable = flag.Bool("print-energy-pacing", false,
	"打印体力节奏对照表的 Markdown（配合 -run TestEnergyPacingTableDoc -args 使用）")

// TestEnergyPacingTableDoc：文档里的表必须与生成器逐格一致，且无缺行。
func TestEnergyPacingTableDoc(t *testing.T) {
	if *printPacingTable {
		fmt.Print(markdownPacingTable(expectedRows(t)))
		return
	}
	raw, err := os.ReadFile(energyPacingDoc)
	if err != nil {
		t.Fatalf("对照表文档不存在或读不了：%v", err)
	}
	rows := parsePacingTable(string(raw))
	if len(rows) != len(domain.AllChapters()) {
		t.Fatalf("表应有 %d 行（每章一行），实得 %d", len(domain.AllChapters()), len(rows))
	}
	problems := checkPacingRows(generatedLevels(t), rows)
	if len(problems) > 0 {
		t.Fatalf("对照表与生成器不一致：\n%s", strings.Join(problems, "\n"))
	}
	perDay := energyPerDay()
	for _, row := range rows {
		t.Logf("ch%d 关卡 %d-%d：EnergyCost=%d，单局回复 %d 分钟，满体力 %d 局，毛 %d 局/天，胜利净耗 %d，净 %d 局/天（日恢复 %d 点）",
			row.Chapter, row.StartLevel, row.EndLevel, row.EnergyCost,
			row.MinutesPerPlay, row.PlaysFromFull, row.PlaysPerDay,
			row.NetCostOnWin, row.NetPlaysPerDay, perDay)
	}
}

// TestEnergyPacingTableMatchesDatabase：运行期权威是 levels 表，表里的 EnergyCost 必须与生成器一致。
// 无测试库时 Skip（与其它带库用例同口径）。
func TestEnergyPacingTableMatchesDatabase(t *testing.T) {
	ts := openTestService(t)
	ctx := context.Background()
	rows, err := ts.pool.Query(ctx, `SELECT id, energy_cost FROM levels ORDER BY id`)
	if err != nil {
		t.Fatalf("读 levels 表失败：%v", err)
	}
	defer rows.Close()
	db := map[int]int{}
	for rows.Next() {
		var id, cost int
		if err := rows.Scan(&id, &cost); err != nil {
			t.Fatalf("scan levels：%v", err)
		}
		db[id] = cost
	}
	if err := rows.Err(); err != nil {
		t.Fatalf("levels 行错误：%v", err)
	}
	if len(db) != domain.TotalLevels {
		t.Fatalf("levels 表有 %d 行，期望 %d（表里缺行或多行）", len(db), domain.TotalLevels)
	}
	for _, gl := range generatedLevels(t) {
		if got, ok := db[gl.ID]; !ok || got != gl.EnergyCost {
			t.Fatalf("关卡 %d：levels 表 EnergyCost=%d（存在=%v），生成器 %d",
				gl.ID, got, ok, gl.EnergyCost)
		}
	}
}

// TestEnergyPacingCheckerCatchesInjection：反证判据有牙。
func TestEnergyPacingCheckerCatchesInjection(t *testing.T) {
	levels := generatedLevels(t)
	good := expectedRows(t)
	if problems := checkPacingRows(levels, good); len(problems) != 0 {
		t.Fatalf("正确表被判红：%v", problems)
	}

	// ① 改一格 EnergyCost
	badCost := append([]pacingRow{}, good...)
	badCost[0].EnergyCost = 999
	problems := checkPacingRows(levels, badCost)
	if len(problems) == 0 {
		t.Fatal("注入 EnergyCost=999 后判据仍绿")
	}
	t.Logf("注入 EnergyCost=999 后原文：%s", problems[0])

	// ② 删一行（缺行）
	missing := append([]pacingRow{}, good[1:]...)
	problems = checkPacingRows(levels, missing)
	if len(problems) == 0 {
		t.Fatal("删掉一行后判据仍绿")
	}
	t.Logf("删掉一行后原文：%s", problems[0])

	// ③ 把胜利净耗改成 0（胜利零净耗 = 可无限打，边界必须拦）
	free := append([]pacingRow{}, good...)
	free[0].NetCostOnWin = 0
	problems = checkPacingRows(levels, free)
	if len(problems) == 0 {
		t.Fatal("胜利净耗改成 0 后判据仍绿")
	}
	t.Logf("胜利净耗改成 0 后原文：%s", problems[0])
}
