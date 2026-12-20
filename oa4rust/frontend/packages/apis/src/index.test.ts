// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'index.ts'), 'utf8')
const expectedImplementations = [
  `api.post(\`/query/service/neural/generate/\${encodeURIComponent(model_flag)}\`, body)`,
  `api.get(\`/person/empower/\${encodeURIComponent(id)}\`)`,
  `api.get(\`/person/empower/\${encodeURIComponent(id)}/enable\`)`,
  `api.get(\`/person/empower/\${encodeURIComponent(id)}/disable\`)`,
  `api.post(\`/person/empower/\${encodeURIComponent(id)}/enable\`, body)`,
  `api.post(\`/person/empower/\${encodeURIComponent(id)}/disable\`, body)`,
  `\`/person/empower/manager/list/paging/\${encodeURIComponent(page)}/size/\${encodeURIComponent(size)}\``,
  `api.get(\`/ws/realtime/room/\${encodeURIComponent(room_id)}\`)`,
  `api.get(\`/ws/realtime/room/\${encodeURIComponent(room_id)}/stats\`)`,
  `api.get(\`/base/sysresource/filePath/\${encodeURIComponent(filePath)}\`)`,
  `api.get(\`/base/fireschedule/classname/\${encodeURIComponent(className)}\`)`,
]


describe('API path parameters', () => {
  // t831：① 已删 —— 它只测本文件自己定义的 encodePath helper，不涉产品代码（fixture 自证）。
  // ② 保留：11 个端点里目前只有 getid/postenable/getrealtime 被行为用例覆盖，其余待补。
  it('interpolates every affected parameter at its request call site', () => {
    for (const implementation of expectedImplementations) expect(source).toContain(implementation)
  })

  // ③ 保留：全仓源码负向扫描，行为侧只覆盖已调用的端点。
  it('does not leave named path parameters in request URL literals', () => {
    expect(source).not.toMatch(/api\.(?:get|post|put|delete)\(['"][^'"]*:[A-Za-z_]/)
  })

  // t831：④ 已删，覆盖者 = index.behavior.test.ts 的 getrealtime 真调用断言。
})
