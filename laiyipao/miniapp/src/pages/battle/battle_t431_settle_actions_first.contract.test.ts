// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t431：结算主动作必须首屏可达，且 HUD 限高必须含 padding。
 *
 * t429 真浏览器证据（HEAD cdfad37c4）：
 *   ① 768×1024 结算后 7 个动作按钮全部落在首屏外（sheet scrollHeight 1894 > 1023），
 *      1264×771 与 390×844 也各有 2 个动作要滚动才看得到。动作组排在
 *      「AI · 养成前后」长文之后，正文越长动作越深。
 *   ② `.overlay-top` 声明 `max-height: min(36vh, 240px)`，但默认 content-box：
 *      padding 不计入，768×1024 实测外框 269.7px > 240。
 *
 * jsdom 没有布局，所以这里锁**规则**：
 *   - 主动作（再来一局/返回关卡）放在 `.sheet-actions-sticky` 里，且该规则
 *     `position: sticky; bottom: 0`（同 `.overlay-top > .hud-row-controls` 既有做法）；
 *   - 两个动作各只出现一次（sticky 是移动，不是复制）；
 *   - 长文（r10-growth）排在「查看本局战报」之后；
 *   - `.overlay-top` 限高必须是 border-box。
 * 真实的首屏可见性/外框高度在浏览器探针里验证（768×1024）。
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

/** 从 `from` 处的 <view 开标签起，按 <view>/</view> 配对取回整块模板。 */
function viewBlock(src: string, from: number): string {
  let depth = 0
  let i = from
  while (i < src.length) {
    const nextOpen = src.indexOf("<view", i)
    const nextClose = src.indexOf("</view>", i)
    if (nextClose < 0) return src.slice(from)
    if (nextOpen >= 0 && nextOpen < nextClose) {
      depth++
      i = nextOpen + 5
    } else {
      depth--
      i = nextClose + 7
      if (depth === 0) return src.slice(from, i)
    }
  }
  return src.slice(from)
}

const compact = cssBlock(style, "@media (max-height: 480px)")
const regularStyle = compact ? style.replace(compact, "") : style

function countOf(hay: string, needle: string): number {
  return hay.split(needle).length - 1
}

describe("t431 结算主动作首屏可达 + HUD 限高含 padding", () => {
  it("主动作（再来一局/返回关卡）在 sticky 底栏里，且各只出现一次", () => {
    const at = template.indexOf('class="sheet-actions-sticky"')
    expect(at, "应有 .sheet-actions-sticky 底栏").toBeGreaterThan(-1)
    const bar = viewBlock(template, template.lastIndexOf("<view", at))
    expect(bar).toContain("再来一局")
    expect(bar).toContain("返回关卡")
    // 以 @click 处理器计数：sticky 是「移动」而不是「复制」一份动作。
    expect(countOf(template, '@click="retryLevel"')).toBe(1)
    // 返回关卡另有一个「返回」入口在开局失败面板里，这里只锁 sticky 栏内一份。
    expect(countOf(bar, '@click="backToStage"')).toBe(1)
  })

  it(".sheet-actions-sticky 必须 sticky 在底部", () => {
    const rule = ruleOf(regularStyle, ".sheet-actions-sticky")
    expect(rule, "应存在 .sheet-actions-sticky 规则").not.toBe("")
    expect(rule).toMatch(/position\s*:\s*sticky/)
    expect(rule).toMatch(/bottom\s*:\s*0/)
  })

  it("AI 养成区长文排在「查看本局战报」之后", () => {
    const growth = template.indexOf('class="r10-growth')
    expect(growth, "应保留 AI 养成区（r10-growth）").toBeGreaterThan(-1)
    const report = template.indexOf("查看本局战报")
    expect(report, "应保留动作「查看本局战报」").toBeGreaterThan(-1)
    expect(report).toBeLessThan(growth)
  })

  it(".overlay-top 限高必须是 border-box（padding 计入 240px）", () => {
    const hud = ruleOf(regularStyle, ".overlay-top")
    expect(hud, "应存在 .overlay-top 规则").not.toBe("")
    expect(hud).toMatch(/box-sizing\s*:\s*border-box/)
  })
})
