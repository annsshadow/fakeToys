// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R113 场均时长单位跨端口径一致契约（test-first RED）
 * 真实 fs.readFileSync 读 battles.vue / admin DashboardView.vue / 行为测试 / tokens.css / SPEC.md。
 * 按 class + computed 名锚点定位，不依赖行号；缺口 it 必须在业务与行为测试未改时真实失败。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const dir = dirname(fileURLToPath(import.meta.url))
const srcRoot = join(dir, '..')
const repoRoot = join(srcRoot, '..', '..', '..')

function read(rel: string): string {
  return readFileSync(join(srcRoot, rel), 'utf8')
}
function readRepo(rel: string): string {
  return readFileSync(join(repoRoot, rel), 'utf8')
}

const battles = read('pages/battles/battles.vue')
const behaviorTest = read('pages/battles/battles_r20_efficiency.test.ts')
const tokens = read('styles/tokens.css')
const admin = readRepo('laiyipao/admin/src/views/DashboardView.vue')
const spec = readRepo('docs/work/laiyipao/plans/2026-11-29-005-round113-avg-duration-unit-spec.md')

// 按唯一 computed 名锚点定位其定义行，不依赖行号
function lineWith(src: string, needle: string): string | null {
  const lines = src.split(/\r?\n/)
  const found = lines.find((l) => l.includes(needle))
  return found ?? null
}

const r20DurationLine = lineWith(battles, 'const r20Duration = computed')
const durationTemplateLine = lineWith(battles, '场均时长 {{ r20Duration }}')
const r20AccuracyLine = lineWith(battles, 'const r20Accuracy = computed')
const r20HeatLine = lineWith(battles, 'const r20Heat = computed')
const r20LeakLine = lineWith(battles, 'const r20Leak = computed')

describe('R113 场均时长单位跨端口径一致契约', () => {
  // ── 缺口：三项必须随实施轮一起改 ──
  it('G1 r20Duration computed 必须先把 avg_duration_ms 除 1000 再 toFixed(1)', () => {
    expect(r20DurationLine).not.toBeNull()
    const l = r20DurationLine!
    expect(l).toContain('avg_duration_ms / 1000')
    expect(l).toContain('.toFixed(1)')
  })
  it('G2 模板场均时长文案单位必须由 ms 改为 s', () => {
    expect(durationTemplateLine).not.toBeNull()
    expect(durationTemplateLine!).toContain('{{ r20Duration }}s')
    expect(durationTemplateLine!).not.toContain('{{ r20Duration }}ms')
  })
  it('G3 行为测试断言必须同步为 61.2s（静态源码检查）', () => {
    expect(behaviorTest).toContain('场均时长 61.2s')
    expect(behaviorTest).not.toContain('场均时长 61234.5ms')
  })

  // ── 不变量：修复不得破坏其余口径 ──
  it('I1 其余三数值 computed 的 toFixed(1) 精度不动', () => {
    for (const l of [r20AccuracyLine, r20HeatLine, r20LeakLine]) {
      expect(l).not.toBeNull()
      expect(l!).toContain('.toFixed(1)')
      expect(l!).not.toContain('/ 1000')
    }
  })
  it('I2 G132 本地命中率整数卡不动', () => {
    expect(battles).toContain('G132 命中率效率卡')
    expect(battles).toContain('Math.round(hits / shots * 100)')
  })
  it('I3 AI 诊断文案不动', () => {
    expect(battles).toContain('近 30 天命中率 $')
    expect(battles).toContain('辅助诊断非权威结算依据，权威请看 replay_hash')
  })
  it('I4 admin 口径 61.2s 参照不动', () => {
    expect(admin).toContain('effNum(efficiency.avg_duration_ms / 1000) }}s')
  })
  it('I5 令牌三锚点不动且业务零 --r113-', () => {
    expect(tokens).toContain('--lyp-token-version: lyp-tokens-v1')
    expect(tokens).toContain('--lyp-r3-version: lyp-tokens-v3-r3')
    expect(tokens).toContain('--lyp-r6-version: lyp-tokens-r6')
    expect(battles).not.toContain('--r113-')
  })
  it('I6 规范已锁定唯一修复目标与诚实边界', () => {
    expect(spec).toContain('avg_duration_ms / 1000')
    expect(spec).toContain('61.2s')
    expect(spec).toContain('行为测试由实施轮改')
  })
})
