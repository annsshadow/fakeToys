// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import { fileURLToPath, URL } from 'node:url'

// 构建时门禁：任何未替换的 <占位符> 都不许进入产物。
// t24 事故：VITE_API_BASE 被写成含 <YOUR_TEST_DOMAIN> 的绝对 URL 并烘进 api chunk，
// 浏览器 fetch 直接报 "Failed to parse URL"，页面所有接口全挂。
for (const key of ['VITE_BASE', 'VITE_API_BASE'] as const) {
  const value = process.env[key]
  if (value && /[<>"'\s]/.test(value)) {
    throw new Error(`${key} 含未替换的占位符或非法字符，请使用同源相对路径（如 /augmentor-api/api）`)
  }
}

export default defineConfig({
  // 测试服子路径部署：默认 '/' 保持根路径行为不变；
  // 仅当显式注入 VITE_BASE 时才切到 /augmentor/ 等子路径。
  base: process.env.VITE_BASE || '/',
  plugins: [react()],
  server: {
    port: 3000,
    // 允许加载同级共享主题包的按需 FX chunk（loader.js 用 import.meta.url 生成 /@fs URL）
    fs: { allow: [fileURLToPath(new URL('../..', import.meta.url))] },
    proxy: {
      '/api': {
        target: 'http://localhost:8000',
        changeOrigin: true
      }
    }
  },
  build: {
    outDir: 'dist',
    // 1200 kB 而非默认 500 kB：本项目的大 chunk 是**第三方库本体**，应用自身
    // 代码最大 chunk 只有 ≈46 kB。阈值是"vendor 体积的硬上限"，不是无脑放大：
    // 任何单个 vendor 超过 1200 kB 构建仍告警（check-warnings.mjs 会据此判红）。
    // t894：antd 6.7.4 把 @ant-design/icons 一并塞进 antd-vendor 后达到 1214 kB
    // 越线；已把 icons 拆成独立 chunk 让两个包都回落到阈值内，见下方 manualChunks。
    chunkSizeWarningLimit: 1200,
    rollupOptions: {
      output: {
        // ⚠️ Vite 8（Rolldown 构建）只接受函数形式的 manualChunks，
        // Rollup 的对象映射 { 'x-vendor': [...] } 会抛 "manualChunks is not a function"。
        // 语义：icons / antd / echarts / react 各自成 vendor chunk。
        // t894：@ant-design/icons 源码 ≈3 MB，此前被 @ant-design/ 通配吞进
        // antd-vendor 使其达 1214 kB 越线；单独拆出后 antd 与 icons 各自回落阈值内。
        // 注意顺序：icons 判断必须在 @ant-design/ 通配之前。
        manualChunks: (id: string) => {
          if (id.includes('/node_modules/@ant-design/icons/')) {
            return 'antd-icons-vendor'
          }
          if (id.includes('/node_modules/antd/') || id.includes('/node_modules/@ant-design/')) {
            return 'antd-vendor'
          }
          if (id.includes('/node_modules/echarts')) return 'echarts-vendor'
          if (
            id.includes('/node_modules/react/') ||
            id.includes('/node_modules/react-dom/') ||
            id.includes('/node_modules/react-router-dom/')
          ) {
            return 'react-vendor'
          }
          return null
        }
      }
    }
  }
})
