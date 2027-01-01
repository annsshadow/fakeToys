// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 登录 API 同源起点契约（用户反馈 m01876 / 测试服 404 根因）。
 *
 * 根因回顾：admin 产物曾把 API_BASE 烘成默认 `/api/v1`，而测试服 nginx
 * 只反代 `/laiyipao-api/` 到后端，于是登录 POST 落到静态站点的 404 HTML，
 * 被前端当作 bad_json 呈现。正确修法是部署构建时通过 VITE_API_BASE 注入
 * 同源反代前缀（如 `/laiyipao-api/api/v1`），源码与构建脚本**绝不**硬编码
 * 真实域名或写死另一条 API 路径。
 *
 * 保护：①API_BASE 取值唯一起点是 VITE_API_BASE，默认同源相对路径；
 * ②vite.config.ts 仅用环境变量配置开发代理（默认回环），不烘真域名；
 * ③登录表单经 adminLogin → api.post('/admin/login') 走同一 API_BASE；
 * ④顶栏 API 标签对非回环地址脱敏，截图/DOM 不泄漏真地址。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { isLoopbackApiBase, maskApiBase } from '../src/utils/apiLabel'

const adminRoot = join(dirname(fileURLToPath(import.meta.url)), '..')
const read = (p: string) => readFileSync(join(adminRoot, p), 'utf8')

/** 去掉块注释与整行 // 注释，避免注释里的说明文字被当成代码字面量。 */
function codeOnly(source: string): string {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split('\n')
    .filter((line) => !/^\s*\/\//.test(line))
    .join('\n')
}

describe('laiyipao/admin 登录 API 同源起点', () => {
  it('API_BASE 唯一来源是 VITE_API_BASE，默认同源相对路径', () => {
    const client = read('src/api/client.ts')
    expect(client).toMatch(/export const API_BASE = import\.meta\.env\.VITE_API_BASE \|\| '\/api\/v1'/)
    expect(client).toMatch(/fetch\(`\$\{API_BASE\}\$\{path\}`/)
    // 代码里不许出现任何非回环的绝对 URL（真域名/测试域名都不得硬编码）
    expect(codeOnly(client)).not.toMatch(/https?:\/\/(?!127\.0\.0\.1|localhost|\[::1\])/i)
  })

  it('vite.config.ts 仅以环境变量配置开发代理，默认回环，注释指明构建期 VITE_API_BASE', () => {
    const config = read('vite.config.ts')
    expect(config).toMatch(/const API_TARGET = process\.env\.VITE_API_TARGET \|\| 'http:\/\/127\.0\.0\.1:8080'/)
    expect(config).toMatch(/VITE_API_BASE/)
    expect(config).toMatch(/proxy:\s*\{\s*'\/api':\s*\{\s*target:\s*API_TARGET/)
    expect(codeOnly(config)).not.toMatch(/https?:\/\/(?!127\.0\.0\.1|localhost|\[::1\])/i)
  })

  it('登录表单经 adminLogin 走同一 API_BASE，不另起硬编码请求', () => {
    const loginView = read('src/views/LoginView.vue')
    const apiIndex = read('src/api/index.ts')
    expect(loginView).toMatch(/import \{ adminLogin \} from '@\/api'/)
    expect(loginView).toMatch(/await adminLogin\(/)
    expect(loginView).not.toMatch(/fetch\(/)
    expect(apiIndex).toMatch(/export function adminLogin\(username: string, password: string\)/)
    expect(apiIndex).toMatch(/api\.post<AdminLoginResp>\('\/admin\/login', \{ username, password \}, \{ auth: false \}\)/)
    expect(codeOnly(loginView)).not.toMatch(/https?:\/\/(?!127\.0\.0\.1|localhost|\[::1\])/i)
  })

  it('CSP connect-src 包含 self，同源反代前缀无需额外放开源', () => {
    const html = read('index.html')
    const csp = html.match(/content="([^"]*connect-src[^"]*)"/)?.[1] ?? ''
    expect(csp).toMatch(/connect-src 'self'/)
  })

  it('顶栏 .api-tag 对相对反代前缀与非回环真地址一律脱敏', () => {
    expect(isLoopbackApiBase('/laiyipao-api/api/v1')).toBe(false)
    expect(maskApiBase('/laiyipao-api/api/v1')).toBe('API')
    expect(maskApiBase('https://ops.example.com/api/v1')).toBe('API')
    expect(maskApiBase('/laiyipao-api/api/v1', true)).toBe('API /laiyipao-api/api/v1')
    const shell = read('src/layouts/AdminLayout.vue')
    expect(shell).toMatch(/maskApiBase\(import\.meta\.env\.VITE_API_BASE, import\.meta\.env\.VITE_SHOW_API_HOST === '1'\)/)
    expect(shell).toMatch(/class="api-tag"/)
  })
})
