// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(__dirname, 'BamApp.vue'), 'utf8')

describe('BAM summary query contract', () => {
  it('queryFn returns normalized summary data instead of undefined', () => {
    const marker = 'return { stats: nextStats, events: [] }'
    expect(src).toContain(marker)
    const nextStatsMatch = src.match(/const nextStats = \{([\s\S]*?)\n\s*\}/)
    expect(nextStatsMatch, 'nextStats 未包含真实统计快照').not.toBeNull()
    const body = (nextStatsMatch?.[1] ?? '').replace(/\s+/g, ' ').trim()
    expect(body).toBe(
      'total: totalWork + totalTask, active: pendingTask + processingTask, completed: completedWork, failed: expiredTask,',
    )
  })
})
