// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t372：结算面板必须能在矮视口里完整看到。
 *
 * t342 真机证据（1264×771，result-happy.json）：结算 sheet 高 856.4 > 视口 771，
 * `.polish-surface` 的 `overflow: hidden` 把它裁掉且不可滚动，顶部「通关」标题 top=-70.4。
 * jsdom 没有布局，所以这里断言「规则本身」：结算 sheet 在**任何**视口（不只在
 * `max-height: 480px` 的紧凑档）都限高、可纵向滚动、且是 border-box（否则 padding
 * 会把高度再撑出视口），同时确保结算动作与数值语义没有被删掉。
 */
import { describe, it, expect } from "vitest"
import { readFileSync } from "node:fs"
import { join } from "node:path"

const battleSrc = readFileSync(join(__dirname, "battle.vue"), "utf-8")
const template = battleSrc.slice(0, battleSrc.indexOf("<script"))
const style = battleSrc.slice(battleSrc.lastIndexOf("<style"))

function cssBlock(src: string, head: string): string {
  const start = src.indexOf(head)
  if (start < 0) return ""
  let depth = 0
  let end = -1
  for (let i = start; i < src.length; i++) {
    if (src[i] === "{") depth++
    else if (src[i] === "}") {
      depth--
      if (depth === 0) {
        end = i
        break
      }
    }
  }
  return end > start ? src.slice(start, end + 1) : ""
}

function ruleOf(block: string, selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
  const m = block.match(new RegExp("(^|\\})\\s*" + escaped + "\\s*\\{([^}]*)\\}", "m"))
  return m ? m[0] : ""
}

// 紧凑档（max-height: 480px）已有全 sheet 可滚动规则；本契约要的是「任意视口」都成立。
const compact = cssBlock(style, "@media (max-height: 480px)")
const regularStyle = compact ? style.replace(compact, "") : style
const settleSheet = ruleOf(regularStyle, ".sheet.polish-surface")

describe("t372 结算面板矮视口不被顶部裁切", () => {
  it("结算 sheet 保留 polish-surface 结构类（t448 契约不回归）", () => {
    expect(template).toContain('class="sheet polish-surface polish-rise"')
  })

  it("非紧凑视口下结算 sheet 也限高、可滚动且为 border-box", () => {
    expect(settleSheet, "缺少 .sheet.polish-surface 规则").not.toBe("")
    expect(settleSheet, "padding 会把高度再撑出视口").toMatch(/box-sizing\s*:\s*border-box/)
    expect(settleSheet).toMatch(/max-height\s*:\s*100%/)
    expect(settleSheet).toMatch(/overflow-y\s*:\s*auto/)
  })

  it("结算 sheet 仍 bottom 锚定（内容超出时滚动从顶部开始，标题可见）", () => {
    const sheet = ruleOf(regularStyle, ".sheet")
    expect(sheet).toMatch(/bottom\s*:\s*0/)
  })

  it("结算动作与数值语义未被删减", () => {
    for (const s of ['class="result-stats"', "查看本局战报", "再来一局", "回放哈希", "返回关卡"]) {
      expect(template, s).toContain(s)
    }
  })
})
