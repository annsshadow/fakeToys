// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 构建产物体检（A207）：对 dist/ 做一组不变量断言，红了就是构建产物劣化
//
// 用法：`npm run build:check`（先构建再体检）。
// 用户决策（m00833）：取消体积预算，只看运行流畅；体积类上限全部移除，
// 仅记录实测体积；保留代码分割、首屏不加载 echarts、产物引用完整性、
// 无未替换占位符与 antd-icons-vendor 独立 chunk 等结构性不变量。
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import path from 'node:path'

const dist = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'dist')
const assets = path.join(dist, 'assets')

const fail = (msg) => {
  console.error(`[dist-check] ✗ ${msg}`)
  process.exitCode = 1
}
const ok = (msg) => console.log(`[dist-check] ✓ ${msg}`)

const files = readdirSync(assets)
const kb = (name) => statSync(path.join(assets, name)).size / 1024
const byPrefix = (prefix) => files.filter((f) => f.startsWith(prefix))

// 1) 入口壳：入口 js 恰好 1 份（壳里的重逻辑全是懒加载路由）；体积仅记录
const html = readFileSync(path.join(dist, 'index.html'), 'utf8')
const entryJs = files.filter((f) => /^index-.*\.js$/.test(f))
if (entryJs.length !== 1) fail(`入口 js 恰好 1 份，实际 ${entryJs.length}`)
else ok(`入口 js ${entryJs[0]} = ${kb(entryJs[0]).toFixed(1)} kB（仅记录实测，无体积上限）`)

// 2) 路由级代码分割在场：11 个页面各一个独立 chunk（懒加载没被摇掉）
const pages = ['Dashboard', 'DataManagement', 'Augmentation', 'Quality', 'Security', 'Export', 'Analysis', 'Multimodal', 'Versions', 'Settings', 'System']
for (const p of pages) {
  if (!byPrefix(`${p}-`).length) fail(`缺少页面 chunk ${p}-*.js（懒加载被摇掉了？）`)
}
if (process.exitCode) console.log('[dist-check] （上一格已红，本格结果仅供参考）')
else ok(`页面 chunk 齐全：${pages.length} 页`)

// 3) 页面 chunk 体积仅记录实测，不设上限（m00833：取消体积预算，只看运行流畅）
const pageSizes = pages.flatMap((p) => byPrefix(`${p}-`))
ok(`页面 chunk 共 ${pageSizes.length} 份，体积仅记录实测（最大 ${Math.max(0, ...pageSizes.map(kb)).toFixed(1)} kB）`)

// 4) 首屏不加载 echarts：入口壳的 modulepreload 名单里不许出现 echarts
//    （echarts-vendor 只应由 Analysis 路由的动态 import 拉取）
const preloads = [...html.matchAll(/<link rel="modulepreload"[^>]*href="([^"]+)"/g)].map((m) => m[1])
if (preloads.some((p) => p.includes('echarts'))) fail(`首屏 modulepreload 名单含 echarts：${preloads}`)
else ok(`首屏 modulepreload 无 echarts（${preloads.length} 项）`)

// 5) vendor 体积仅记录实测，不设基线（m00833：取消体积预算，只看运行流畅）；
//    但 t894 拆包结构必须保留：icons 必须是独立 chunk，不得撤并回 antd-vendor。
const vendorPrefixes = ['antd-vendor-', 'antd-icons-vendor-', 'echarts-vendor-', 'react-vendor-']
const vendorSizes = vendorPrefixes.flatMap((prefix) => byPrefix(prefix).map((f) => `${f} ${kb(f).toFixed(1)} kB`))
if (!byPrefix('antd-icons-vendor-').length) fail('缺少 antd-icons-vendor-*.js（t894 拆包被撤回？）')
else ok(`大 vendor 体积仅记录实测（${vendorSizes.length} 份）：${vendorSizes.join(', ')}`)

// 6) index.html 引用的资源都真实存在（防「改了构建、忘了同步产物」的半截提交）
for (const ref of [...html.matchAll(/(?:src|href)="(?:\/[^"]*?\/)?(assets\/[^"]+)"/g)].map((m) => m[1])) {
  if (!files.includes(ref.replace('assets/', ''))) fail(`index.html 引用了不存在的产物 ${ref}`)
}
ok('index.html 引用的产物全部在场')

// 7) 产物里不得烘入未替换的 <占位符>（t24：VITE_API_BASE 占位符导致页面 API 失效）
const placeholder = /<[A-Z][A-Z0-9_]{2,}>/
for (const f of [...files, 'index.html']) {
  const target = f === 'index.html' ? path.join(dist, 'index.html') : path.join(assets, f)
  if (placeholder.test(readFileSync(target, 'utf8'))) {
    fail(`产物 ${f} 含未替换的 <占位符>，浏览器 API 基址会解析失败`)
  }
}
ok('产物中无未替换的 <占位符>')

if (process.exitCode) {
  console.error('[dist-check] 体检未通过')
} else {
  console.log('[dist-check] 体检通过')
}
