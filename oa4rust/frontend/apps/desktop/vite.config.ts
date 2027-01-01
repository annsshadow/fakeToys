// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { resolve } from 'node:path'
import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

export default defineConfig({
  // 测试服与其它项目统一挂在 testmall 域名的子路径下（/oa4rust/）。
  // 产物内所有静态资源、favicon、manifest 均自动加此前缀。
  base: '/oa4rust/',
  plugins: [vue(), tailwindcss()],
  resolve: {
    alias: {
      // 用 import.meta.dirname 而非 __dirname：Vite 的 configLoader 'native'（未来默认）
      // 不支持 __dirname，构建时会打 "unsupported by configLoader: 'native'" 告警。
      '@oa4rust/sdk': resolve(import.meta.dirname, '../../packages/sdk/src'),
      '@oa4rust/ui': resolve(import.meta.dirname, '../../packages/ui/src'),
      '@oa4rust/locales': resolve(import.meta.dirname, '../../packages/locales/src'),
      // 五端共享 GLASS 公共层（不新增 package.json 依赖与 lockfile 变更）。
      '@shared-pc/theme': resolve(import.meta.dirname, '../../../../packages/shared-pc-theme'),
    },
  },
  server: {
    port: 5173,
    host: true,
    // 允许 Vite dev server 读取仓库根的共享主题包。
    fs: { allow: [resolve(import.meta.dirname, '../../../../')] },
    // Inject Content-Security-Policy-Report-Only header for safe debugging.
    // When ready to enforce, switch to 'Content-Security-Policy' and tighten.
    headers: {
      'Content-Security-Policy-Report-Only': [
        "default-src 'self'",
        "script-src 'self' 'report-sample'",
        "style-src 'self' 'unsafe-inline'",
        "img-src 'self' data: blob:",
        "connect-src 'self' ws://localhost:* wss://* *",
        "font-src 'self'",
        "object-src 'none'",
        "frame-src 'none'",
        "base-uri 'self'",
        "form-action 'self'",
        'report-uri /csp-report',
        'report-to csp-endpoint',
      ].join('; '),
      'Report-To': JSON.stringify({
        group: 'csp-endpoint',
        max_age: 86400,
        endpoints: [{ url: '/csp-report' }],
      }),
    },
    proxy: {
      // 应用在 main.ts 里统一 `api.setBase('/oa4rust-api')`（子路径部署）。
      // 生产由 nginx 把这个前缀去掉再转给后端；dev/e2e 里没有 nginx，
      // 缺这条代理时**所有** API 调用都会 404（登录页显示「请求的资源不存在」）。
      // 后端路由在根路径（如 /authentication/login），所以 rewrite 是**去掉前缀**。
      '/oa4rust-api': {
        target: 'http://localhost:3000',
        changeOrigin: true,
        rewrite: (p) => p.replace(/^\/oa4rust-api/, ''),
      },
      // main.ts 设 `setWebSocketBase('/oa4rust-ws')`，生产 nginx 同样剥离该前缀；
      // dev/e2e 缺这条代理时实时 WebSocket 握手会落到 Vite 静态服务而失败。
      '/oa4rust-ws': {
        target: 'ws://localhost:3000',
        ws: true,
        rewrite: (p) => p.replace(/^\/oa4rust-ws/, ''),
      },
      '/api': { target: 'http://localhost:3000', changeOrigin: true },
      '/ws': { target: 'ws://localhost:3000', ws: true },
      '/openapi': { target: 'http://localhost:3000', changeOrigin: true },
    },
  },
  build: {
    outDir: '../../dist/web',
    emptyOutDir: true,
    sourcemap: false,
    chunkSizeWarningLimit: 1000,
    rollupOptions: {
      output: {
        // 手动分包：按第三方包分组（函数形态；对象形态在当前 rollup 类型下被判为只接受函数）。
        // 分组结果与原对象写法等价。
        manualChunks(id: string) {
          if (!id.includes('/node_modules/')) return undefined
          const groups: Record<string, string[]> = {
            vue: ['vue', 'vue-router', 'pinia'],
            query: ['@tanstack/vue-query'],
            echarts: ['echarts'],
            codemirror: [
              'codemirror',
              '@codemirror/state',
              '@codemirror/view',
              '@codemirror/language',
              '@codemirror/autocomplete',
              '@codemirror/commands',
              '@codemirror/lang-sql',
            ],
          }
          for (const [chunk, pkgs] of Object.entries(groups)) {
            if (pkgs.some((pkg) => id.includes(`/node_modules/${pkg}/`))) return chunk
          }
          return undefined
        },
      },
    },
  },
  optimizeDeps: {
    include: ['vue', 'vue-router', 'pinia', '@tanstack/vue-query'],
  },
})
