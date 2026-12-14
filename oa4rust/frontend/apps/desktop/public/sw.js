// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 缓存名带构建版本：发版即触发 activate 清理旧版本缓存（见下方 activate），
// 避免 API 响应策略变更/静态产物更新后旧缓存永久滞留。
const CACHE_NAME = 'oa4rust-v2'
// 相对 SW 自身作用域解析（子路径部署 /oa4rust/ 下不能写绝对根路径）。
const ASSETS = ['./', './index.html', './favicon.svg', './manifest.json']

// Install: cache core assets
self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE_NAME).then((cache) => cache.addAll(ASSETS)))
  self.skipWaiting()
})

// Activate: clean old caches
self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))),
  )
  self.clients.claim()
})

// Fetch: 仅带 hash 的静态产物走 network-first + 缓存；认证/API 与入口资源 network-only
self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') return
  const url = new URL(event.request.url)

  // C6：认证 GET / API 请求必须 network-only。缓存键只是 URL、不含身份，
  // 一旦把带 Authorization/Cookie 的响应写入 CacheStorage，A 账号退出后
  // B 账号断网就能读到 A 的数据（隐私串号）。既不写缓存，也不断网回退。
  const isApi = url.pathname.startsWith('/oa4rust/api/')
  const hasAuthHeader = event.request.headers.has('authorization') || event.request.headers.has('cookie')
  if (isApi || hasAuthHeader) return

  // 只有带内容 hash 的静态产物才值得缓存：文件名随内容变，永不陈旧。
  // index.html / manifest.json 等入口资源每次都拿最新，不写运行时缓存、
  // 也不断网回退；它们由上方 ASSETS 预缓存覆盖。
  // Vite 实产物是 dash 分隔的 base64 风格 hash，如 index-DaCQLTBW.js、
  // date-C26amB-N.js（含大写/数字/内部 dash），不是纯 [0-9a-f]——
  // 用 [A-Za-z0-9_-]{8,} 才能保住这唯一的真实离线收益。
  const isHashedAsset = /[.-][A-Za-z0-9_-]{8,}\.(js|css|woff2?|svg|png)$/.test(url.pathname)
  if (!isHashedAsset) return

  event.respondWith(
    fetch(event.request)
      .then((networkResponse) => {
        // Cache successful responses
        const responseClone = networkResponse.clone()
        caches.open(CACHE_NAME).then((cache) => cache.put(event.request, responseClone))
        return networkResponse
      })
      .catch(() => caches.match(event.request)),
  )
})

// Message: handle skip waiting
// 安全审计（2026-10 二轮）：纵深防御——仅接受来自同源（本 SW 注册源）页面的
// 消息，防同域既有 XSS 借 SKIP_WAITING 强制激活 pending SW（版本错位降级面）。
self.addEventListener('message', (event) => {
  if (event.origin !== self.location.origin) return
  if (event.data?.type === 'SKIP_WAITING') self.skipWaiting()
})
