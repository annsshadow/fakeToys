// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 请求组装（C10 U8）：查询参数写入 URL，以及把 method + 选项组装成 fetch 的 init。
 *
 * 从 request.ts 拆出：两段都是纯函数（只依赖入参，不读运行时状态）。
 * `credentials` 由宿主显式传入（ApiClient 声明 cookie-only），本模块不 import 任何运行时。
 *
 * 行为与拆分前逐条相同：
 * - 头以 `Content-Type: application/json` 打底，再用调用方的头覆盖（同键后者为准）；
 * - `body` 为 `null` / `undefined` 时不写；
 * - `GET` 不带 body（即使调用方传了）；
 * - 其余 method 的 body 一律 `JSON.stringify`。
 *
 * 注意：upload / uploadWithProgress / stream 各自组装 init，不走这里。
 */

/** 把查询参数写进 URL（URL 由调用方解析好）。同键多次调用以后者为准，与 URLSearchParams.set 一致。 */
export function applyQueryParams(url: URL, params?: Record<string, string>): void {
  if (!params) return
  for (const [k, v] of Object.entries(params)) {
    url.searchParams.set(k, v)
  }
}

/** 组装普通请求的 fetch init（头、凭据、JSON body）。 */
export function buildRequestInit(
  method: string,
  options: { headers?: Record<string, string>; body?: unknown } | undefined,
  credentials: RequestCredentials,
): RequestInit {
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...options?.headers,
  }

  const init: RequestInit = {
    method,
    headers,
    credentials,
  }

  if (options?.body !== null && options?.body !== undefined && method !== 'GET') {
    init.body = JSON.stringify(options.body)
  }
  return init
}
