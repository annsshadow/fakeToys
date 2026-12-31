// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { type APIRequestContext, type APIResponse, expect, type Page, type Response } from '@playwright/test'

export type ResponseAudit = {
  failures: string[]
  waitForWrite: (predicate: (response: Response) => boolean) => Promise<Response>
}

export async function login(page: Page): Promise<void> {
  const username = process.env.E2E_USERNAME
  const password = process.env.E2E_PASSWORD
  if (!username || !password) throw new Error('E2E_USERNAME and E2E_PASSWORD are required')

  await page.goto('login')
  await page.getByPlaceholder('请输入用户名').fill(username)
  await page.getByPlaceholder('请输入密码').fill(password)
  await page.getByRole('button', { name: '登 录' }).click()
  await expect(page).toHaveURL(/\/workbench\//)
  await expect(page.getByRole('heading', { name: 'OA4RUST' })).toHaveCount(0)
}

export function auditApiResponses(page: Page): ResponseAudit {
  const failures: string[] = []
  page.on('response', (response) => {
    const url = new URL(response.url())
    // 子路径部署：api.setBase('/oa4rust-api') + 业务路径（如 /task/{id}/complete），
    // pathname=/oa4rust-api/... 不含 '/api/' 段；只按 includes('/api/') 过滤会让审计空转。
    if (!url.pathname.startsWith('/oa4rust-api/') && !url.pathname.includes('/api/')) return
    if (response.status() === 404 || response.status() >= 500) failures.push(`${response.status()} ${url.pathname}`)
  })

  return {
    failures,
    waitForWrite: (predicate) =>
      page.waitForResponse(
        (response) => ['POST', 'PUT', 'PATCH'].includes(response.request().method()) && predicate(response),
      ),
  }
}

export async function expectSuccessfulWrite(response: Response): Promise<unknown> {
  expect(response.status(), `${response.request().method()} ${response.url()}`).toBeGreaterThanOrEqual(200)
  expect(response.status(), `${response.request().method()} ${response.url()}`).toBeLessThan(300)
  const body = await response.json()
  expect(body?.type ?? 'success', JSON.stringify(body)).not.toBe('error')
  return body
}

export async function assertNo404OrServerErrors(audit: ResponseAudit): Promise<void> {
  expect(audit.failures, 'Every exercised /api route must exist and avoid server errors').toEqual([])
}

export function uniqueFlag(prefix: string): string {
  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`
}

/**
 * 带 CSRF Origin 头的 API 写请求（会话 Cookie 认证）。
 * 后端 csrf_middleware：Cookie 认证的写请求必须携带与 APP_PUBLIC_ORIGIN 一致的
 * Origin 头，而 page.request（APIRequestContext）不是真实浏览器 fetch、不会自动
 * 附带 Origin → 403 forbidden。这里按当前 BASE_URL 手动补 Origin。
 */
export function resolveOrigin(baseUrl: string = process.env.BASE_URL ?? 'http://127.0.0.1:5173'): string {
  let parsed: URL
  try {
    parsed = new URL(baseUrl)
  } catch {
    throw new Error('BASE_URL 不是合法的绝对 URL，无法解析 apiPost 所需的 Origin：' + baseUrl)
  }
  // CSRF Origin 只取 scheme://host[:port]，BASE_URL 带子路径（如 /oa4rust/ 或 /api）时不能原样写入。
  return parsed.origin
}

export function apiPost(request: APIRequestContext, path: string, data: unknown): Promise<APIResponse> {
  return request.post(path, { data, headers: { origin: resolveOrigin() } })
}
