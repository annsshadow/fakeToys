// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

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

const page = ruleOf(style, ".battle-page")
const stage = ruleOf(style, ".canvas-stage")
const canvas = ruleOf(style, ".battle-canvas")
const overlay = ruleOf(style, ".overlay-top")
const compact = cssBlock(style, "@media (max-height: 480px)")

describe("R31 战斗 HUD 独立信息条：不遮挡真实战场", () => {
  it("模板顺序：HUD 信息条与画布舞台是文档流兄弟，画布位于舞台内", () => {
    const hudAt = template.indexOf('class="overlay-top"')
    const stageAt = template.indexOf('class="canvas-stage"')
    const canvasAt = template.indexOf('id="battle-canvas"')
    expect(hudAt).toBeGreaterThan(-1)
    expect(stageAt).toBeGreaterThan(hudAt)
    expect(canvasAt).toBeGreaterThan(stageAt)
    expect(template.slice(hudAt, stageAt)).not.toContain("<canvas")
  })

  it("battle-page 纵向排布，信息条占据自身高度，canvas-stage 独占剩余空间", () => {
    expect(page).toMatch(/display\s*:\s*flex/)
    expect(page).toMatch(/flex-direction\s*:\s*column/)
    expect(page).toMatch(/overflow\s*:\s*hidden/)
    expect(stage).toMatch(/position\s*:\s*relative/)
    expect(stage).toMatch(/flex\s*:\s*1 1 auto/)
    expect(stage).toMatch(/min-height\s*:\s*0/)
    expect(stage).toMatch(/overflow\s*:\s*hidden/)
    expect(canvas).toMatch(/position\s*:\s*absolute/)
  })

  it("overlay-top 不再绝对定位铺在画布上，而是不透明、限高、可滚动的顶部信息条", () => {
    expect(overlay).toMatch(/position\s*:\s*relative/)
    expect(overlay).toMatch(/flex\s*:\s*0 0 auto/)
    expect(overlay).toMatch(/max-height\s*:\s*min\(36vh,\s*240px\)/)
    expect(overlay).toMatch(/overflow-y\s*:\s*auto/)
    expect(overlay).toMatch(/background\s*:\s*var\(--bg\)/)
    expect(overlay).toMatch(/pointer-events\s*:\s*auto/)
    expect(overlay).not.toMatch(/position\s*:\s*absolute/)
  })

  it("t18：倍速控制行位于信息条最上面并 sticky 顶部常驻，说明栏在其下方", () => {
    const overlayOpen = template.indexOf('class="overlay-top"')
    const controlsAt = template.indexOf('class="hud-row hud-row-controls"')
    const readoutAt = template.indexOf('class="hp-box"')
    const r27AiAt = template.indexOf('class="r27-ai-note"')
    const reactionAt = template.indexOf('class="reaction-feed"')
    const r24At = template.indexOf('class="r24-element-hud"')
    const sigilAt = template.indexOf('class="battle-sigil-rail"')
    expect(controlsAt).toBeGreaterThan(overlayOpen)
    expect(readoutAt).toBeGreaterThan(controlsAt)
    expect(r27AiAt).toBeGreaterThan(controlsAt)
    expect(reactionAt).toBeGreaterThan(controlsAt)
    expect(r24At).toBeGreaterThan(controlsAt)
    expect(sigilAt).toBeGreaterThan(r24At)
    // 倍速档位属于最上面的控制行，而不是被说明栏挤到下方
    expect(template.slice(controlsAt, readoutAt)).toContain('class="speed-row"')

    const stickyControls = ruleOf(style, ".overlay-top > .hud-row-controls")
    expect(stickyControls).toMatch(/position\s*:\s*sticky/)
    expect(stickyControls).toMatch(/top\s*:\s*0/)
    expect(stickyControls).not.toMatch(/bottom\s*:\s*0/)
    // 旧紧凑档的 order 重排会把控制行推到说明栏之后，t18 起不再需要
    expect(style).not.toMatch(/\.overlay-top\s*>\s*\.hud-row:first-child\s*\{\s*order:\s*1;\s*\}/)
    expect(style).not.toMatch(/\.overlay-top\s*>\s*\.hud-row-controls\s*\{\s*order:\s*2;\s*\}/)
  })

  it("画布尺寸跟随舞台实测值，并同步渲染器 viewport（含 ResizeObserver 与卸载清理）", () => {
    expect(battleSrc).toContain("getBoundingClientRect()")
    expect(battleSrc).toContain("const w = Math.min(box.w, 560)")
    expect(battleSrc).toContain("const h = Math.max(120, box.h)")
    expect(battleSrc).toContain("renderer.value?.setViewport(w, h)")
    expect(battleSrc).toContain("new ResizeObserver(onStageResize)")
    expect(battleSrc).toContain("stageResizeObserver?.disconnect()")
    expect(battleSrc).toContain("window.removeEventListener('resize', onStageResize)")
  })
})

describe("R31 紧凑视口与可访问性契约", () => {
  it("矮视口媒体查询存在，控制行已在 DOM 置顶、无需 order 重排", () => {
    expect(compact).not.toBe("")
    expect(compact).toMatch(/\.overlay-top\s*\{[^}]*max-height\s*:\s*min\(44vh,\s*200px\)/)
    expect(compact).not.toMatch(/order\s*:/)
    expect(compact).toMatch(/\.r27-wave-progress\s*\{[^}]*height:\s*24px/)
    expect(compact).toMatch(/\.r27-progress-text\s*\{[^}]*font-size:\s*11px/)
    expect(compact).toMatch(/\.pause-btn\s*\{[^}]*width:\s*26px;\s*height:\s*26px/)
    // 矮视口选牌/结算抽屉必须留在视口内可滚动，否则顶部手卡被裁出屏幕不可点
    expect(compact).toMatch(/\.sheet\s*\{[^}]*z-index:\s*5;[^}]*box-sizing:\s*border-box;\s*max-height:\s*100%;\s*overflow-y:\s*auto/)
  })

  it("矮视口不隐藏波次进度、控制行或暂停按钮", () => {
    expect(compact).not.toMatch(/\.r27-wave-progress[^}]*display\s*:\s*none/)
    expect(compact).not.toMatch(/\.hud-row-controls[^}]*display\s*:\s*none/)
    expect(compact).not.toMatch(/\.pause-btn[^}]*display\s*:\s*none/)
    expect(compact).not.toContain("display: none")
  })

  it("控制行带 hud-row-controls 类且保留既有按钮绑定", () => {
    expect(template).toContain('class="hud-row hud-row-controls"')
    expect(template).toContain('@click="toggleMute"')
    expect(template).toContain('@click="setSpeed(s)"')
    expect(template).toContain('@click="doPause()"')
    expect(template).toContain('@click="abandon"')
  })

  it("战况详情折叠开关可点击、可聚焦，并支持 Enter 与 Space 键", () => {
    const at = template.indexOf('class="r24-detail-toggle"')
    expect(at).toBeGreaterThan(-1)
    const snippet = template.slice(at, template.indexOf(">", template.indexOf('@keydown.space.prevent="toggleHudDetails"', at)) + 1)
    expect(snippet).toContain('role="button"')
    expect(snippet).toContain('tabindex="0"')
    expect(snippet).toContain(":aria-label=\"hudDetailsOpen ? '收起战况解读' : '展开战况解读'\"")
    expect(snippet).toContain(':aria-expanded="String(hudDetailsOpen)"')
    expect(snippet).toContain('@click.stop="toggleHudDetails"')
    expect(snippet).toContain('@keydown.enter="toggleHudDetails"')
    expect(snippet).toContain('@keydown.space.prevent="toggleHudDetails"')
  })

  it("R27 波次进度与 R24 摘要默认折叠逻辑保留，不丢既有读数", () => {
    expect(template).toContain('class="r27-wave-progress"')
    expect(template).toContain("本波 {{ r27Progress.resolved }}/{{ r27Progress.waveTotal }} · {{ r27Progress.clearedPct.toFixed(1) }}%")
    expect(battleSrc).toContain("const hudDetailsOpen = ref(false)")
    expect(style).toMatch(/\.overlay-top:not\(\.hud-details-open\)\s+\.r24-ai-note\s*\{\s*display:\s*none;\s*\}/)
    expect(style).not.toMatch(/\.overlay-top\.hud-details-open\s+\.r24-detail-toggle\s*\{\s*display:\s*none;\s*\}/)
    expect(style).toMatch(/\.overlay-top\.hud-details-open\s+\.r24-detail-title,\s*\.overlay-top\.hud-details-open\s+\.r24-detail-conclusion\s*\{\s*display:\s*none;\s*\}/)
    expect(battleSrc).toMatch(/function toggleHudDetails[\s\S]{0,420}overlay\.scrollTop\s*=\s*0/)
  })

  it("R24 折叠态保留首行并明示省略敌人数，不再用 max-height 静默裁掉第二行", () => {
    expect(template).toContain('v-for="(row, index) in r24ElementRows"')
    expect(template).toContain('v-show="hudDetailsOpen || index === 0"')
    expect(template).toContain("另有 {{ r24ElementRows.length - 1 }} 只敌人 · 展开看全部元素层")
    expect(style).not.toMatch(/\.overlay-top:not\(\.hud-details-open\)\s+\.r24-hud-rows\s*\{\s*max-height:/)
  })

  it("reducedMotion 下不新增过渡/动画依赖", () => {
    expect(style).toMatch(/@media \(prefers-reduced-motion: reduce\)[\s\S]*?\.hp-fill\s*\{\s*transition:\s*none;\s*\}/)
    expect(style).toMatch(/@media \(prefers-reduced-motion: reduce\)[\s\S]*?\.help-chip\.help-first\s*\{\s*animation:\s*none;\s*\}/)
  })
})
