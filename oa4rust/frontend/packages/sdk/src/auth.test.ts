// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const sourceRoot = resolve(import.meta.dirname)

function readSource(relativePath: string): string {
  return readFileSync(resolve(sourceRoot, relativePath), 'utf8')
}

describe('browser authentication regressions', () => {
  it('keeps browser sessions cookie-only', () => {
    // C10 批次1（t381）：api.ts 已迁到 @oa4rust/core（sdk/src → ../../core/src）；
    // 断言内容不变。
    const apiSource = readSource('../../core/src/api.ts')
    const sessionSource = readSource('session.ts')

    expect(apiSource).toContain("credentials: 'include'")
    expect(apiSource).not.toMatch(/Authorization|Bearer|\.getItem\(|\.setItem\(/)
    expect(sessionSource).not.toMatch(/\.getItem\(|\.setItem\(|Authorization|Bearer/)
    expect(sessionSource).toContain('{ credential, password, captchaId, captchaAnswer }')
  })

  it('does not consume tokens from OAuth URLs or response JSON', () => {
    const oauthSource = readSource('../../ui/src/views/OAuthCallback.vue')

    expect(oauthSource).not.toMatch(/query\.token|hash|resp\.data|response\.json|setSession/)
    expect(oauthSource).toContain('await session.init(true)')
  })
})
