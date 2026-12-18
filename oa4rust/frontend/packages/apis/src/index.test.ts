// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'index.ts'), 'utf8')
const value = 'value /?#'
const encoded = 'value%20%2F%3F%23'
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

function encodePath(prefix: string, ...parameters: string[]): string {
  return prefix + parameters.map((parameter) => encodeURIComponent(parameter)).join('/')
}

describe('API path parameters', () => {
  it('encodes values that could otherwise change route segments', () => {
    expect(encodePath('/route/', value)).toBe(`/route/${encoded}`)
    expect(encodePath('/paging/', value, value)).toBe(`/paging/${encoded}/${encoded}`)
  })

  it('interpolates every affected parameter at its request call site', () => {
    for (const implementation of expectedImplementations) expect(source).toContain(implementation)
  })

  it('does not leave named path parameters in request URL literals', () => {
    expect(source).not.toMatch(/api\.(?:get|post|put|delete)\(['"][^'"]*:[A-Za-z_]/)
  })

  it('uses the backend realtime route without a legacy or double-slash prefix', () => {
    expect(source).toContain("getrealtime: () => api.get('/ws/realtime')")
    expect(source).not.toContain('//ws/realtime')
  })
})
