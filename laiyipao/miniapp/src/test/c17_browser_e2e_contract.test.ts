// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), '../..')

describe('C17 浏览器级 E2E 脚本契约', () => {
  it('Playwright 配置与 spec 文件齐备并覆盖关键路径', () => {
    const config = readFileSync(resolve(projectRoot, 'playwright.config.ts'), 'utf8')
    const spec = readFileSync(resolve(projectRoot, 'e2e/critical-flow.spec.ts'), 'utf8')

    expect(config).toContain("testDir: './e2e'")
    expect(config).toContain("testMatch: '**/*.spec.ts'")
    expect(config).toContain('BASE_URL')
    expect(spec).toContain("test('登录 → 关卡 → 战斗 → 结算 → 终局 → 邮件领取'")
    expect(spec).toContain('/pages\\/mail\\/mail')
    expect(spec).toContain('/subPackages/extra/pages/endgame/endgame')
    expect(spec).toContain("input[placeholder='用户名']")
    expect(spec).toContain("getByText('登录', { exact: true })")
    expect(spec).toContain("getByText('打开邮件', { exact: true })")
    expect(spec).toContain("getByRole('button', { name: '领取' })")
  })

  it('Go fuzz 只设最小 seed，不引入大体积固定向量', () => {
    const fuzz = readFileSync(resolve(projectRoot, '../server/internal/domain/replay_hash_fuzz_test.go'), 'utf8')
    const lines = fuzz.split('\n')
    const fAdd = lines.filter((line) => line.includes('f.Add('))
    expect(lines.some((line) => line.startsWith('func FuzzHashReplayEventsParity('))).toBe(true)
    expect(fAdd.length).toBeGreaterThan(0)
    expect(fAdd.length).toBeLessThanOrEqual(5)
    expect(fuzz).toContain('hashReplayEvents(prefix, events)')
    expect(fuzz).toContain('replayHashOld(prefix, events)')
  })

  it('真机基线脚本只交付可复现步骤且明确本机未跑', () => {
    const doc = readFileSync(resolve(projectRoot, '../docs/device-baseline.md'), 'utf8')
    expect(doc).toContain('本机未跑真机')
    expect(doc).toContain('HBuilderX')
    expect(doc).toContain('真机')
    expect(doc).toContain('登录 → 关卡 → 战斗 → 结算 → 终局 → 邮件领取')
  })
})
