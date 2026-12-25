// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, it, expect } from "vitest"
import { readFileSync } from "node:fs"
import { join } from "node:path"

const battleSrc = readFileSync(join(__dirname, "battle.vue"), "utf-8")
const style = battleSrc.slice(battleSrc.lastIndexOf("<style"))

describe("战斗画布尺寸回退与原生兼容契约", () => {
  it("舞台量不到时用 overlay 高度/窗口高度兜底，画布仍留出战场高度", () => {
    expect(battleSrc).toContain("function fallbackStageBox(info: any, hudHeight?: number | null): StageBox")
    expect(battleSrc).toContain("if (!box && !pageUnloaded)")
    expect(battleSrc).toContain("const hudHeight = await measureOverlayHeight()")
    expect(battleSrc).toContain("box = fallbackStageBox(uni.getSystemInfoSync(), hudHeight)")
    expect(battleSrc).toContain("const compact = windowH <= 480")
    expect(battleSrc).toContain("const ratio = compact ? 0.44 : 0.36")
    expect(battleSrc).toContain("const cap = compact ? 200 : 240")
    expect(battleSrc).toContain("Math.max(120, Math.round(windowH - reserved - 8))")
  })

  it("selectorQuery scope 与 ResizeObserver 构造失败都有兜底，且补 onResize 尺寸回调", () => {
    expect(battleSrc).toContain("function scopedSelectorQuery(): any")
    expect(battleSrc).toContain("$scope ?? (inst as any)?.proxy")
    expect(battleSrc).toContain("const q: any = scopedSelectorQuery()")
    expect(battleSrc).toContain(".select('#battle-canvas')")
    // 回归守卫：真实 uni-h5 的 SelectorQuery 只有 select()，fields()/boundingClientRect() 在 NodesRef 上。
    // 在 query 上校验 fields/boundingClientRect 会让 H5 永远退回「无渲染模式」（战场全黑）。
    expect(battleSrc).not.toMatch(/q\??\.fields/)
    expect(battleSrc).not.toMatch(/q\??\.boundingClientRect/)
    expect(battleSrc.match(/typeof q\.select !== 'function'/g)?.length).toBe(4)
    expect(battleSrc).toContain("onResize(onStageResize)")
    expect(battleSrc).toContain("window.addEventListener('resize', onStageResize)")
    expect(battleSrc).toContain("stageResizeObserver = new ResizeObserver(onStageResize)")
    expect(battleSrc).toContain("stageResizeObserver?.disconnect()")
  })

  it("min() 前有固定像素回退，保留原 min() 增强与 iOS 惯性滚动", () => {
    expect(style).toMatch(/\.overlay-top\s*\{[^}]*max-height\s*:\s*240px;[^}]*max-height\s*:\s*min\(36vh,\s*240px\)/)
    expect(style).toMatch(/\.overlay-top\s*\{[^}]*-webkit-overflow-scrolling\s*:\s*touch/)
    expect(style).toMatch(/\.overlay-top\s*\{[^}]*max-height\s*:\s*200px;[^}]*max-height\s*:\s*min\(44vh,\s*200px\)/)
    expect(style).toMatch(/\.r27-ai-body[^}]*max-height\s*:\s*200px;[^}]*max-height\s*:\s*40vh/)
    expect(style).toMatch(/\.r29-timeline-box[^}]*max-height\s*:\s*420px;[^}]*max-height\s*:\s*84vh/)
    expect(style).toMatch(/\.r29-timeline-scroll[^}]*max-height\s*:\s*350px;[^}]*max-height\s*:\s*70vh/)
  })
})
