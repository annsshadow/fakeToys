// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * C12 门禁端到端回归：真的执行门禁本体（子进程），验证样式回退会非零退出。
 * 这是“门禁在 CI 可跑”的行为级证据，而不只是对源码做文本匹配。
 */
import { describe, it, expect } from 'vitest'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { tmpdir } from 'node:os'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const root = join(here, '..', '..')
const common = join(here, 'common.css')

function runGate(env?: NodeJS.ProcessEnv): string {
  return execFileSync('node', ['--experimental-strip-types', join(here, 'a11yGate.ts')], {
    cwd: root,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    env: { ...process.env, ...env },
  })
}

describe('C12 a11y 门禁端到端', () => {
  it('E1: 正常样式下门禁退出 0 并报告 3 个修复场景', () => {
    const out = runGate()
    expect(out).toContain('[a11y-gate] OK')
    expect(out).toContain('3 fixed scenes')
  })

  it('E2: 把主按钮改回旧渐变后门禁失败并退出非零', () => {
    const tmp = mkdtempSync(join(tmpdir(), 'c12-a11y-'))
    try {
      const css = join(tmp, 'common.css')
      writeFileSync(css, readFileSync(common, 'utf8').replace('background: #7a1f00;', 'background: var(--accent-grad);'))
      expect(() => runGate({ C12_E2E_CSS: css })).toThrow()
    } finally {
      rmSync(tmp, { recursive: true, force: true })
    }
  })
})
