// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { createRequire } from 'node:module'
import { resolve } from 'node:path'
import { defineConfig, type Plugin } from 'vite'

// @dcloudio/vite-plugin-uni 为 CJS 包（main: dist/index.js），其默认导出是插件工厂函数。
// 直接 `import uni from '…'` 在部分 ESM/CJS interop 下会得到整个 exports 对象（"uni is not a function"），
// 故用 createRequire 显式取 .default，保证跨环境稳定。
const require = createRequire(import.meta.url)
// eslint-disable-next-line @typescript-eslint/no-var-requires
const uni = (
  require('@dcloudio/vite-plugin-uni') as {
    default: (options?: Record<string, unknown>) => Plugin[]
  }
).default

// OA4Rust 移动端（uni-app）构建配置。
// H5 目标经本地 dev server 代理 /oa4rust-api（网关前缀，转发时剥离）、/oa4rust-ws（网关前缀，转发时剥离）与 /ws 到后端（默认 :3000）。
// 原生 App / 小程序目标通过 setApiBase 指向后端绝对地址（见 src/main.ts）。
export default defineConfig({
  // 测试服与其它项目统一挂在 testmall 域名的子路径下（/oa4rust-h5/）。
  // H5 产物内所有静态资源引用自动加此前缀；其它平台目标不受影响。
  base: '/oa4rust-h5/',
  resolve: {
    // pinia 2.3 的 devtools 运行时链（devtools-api→devtools-kit）在 rolldown

    // 严格解析下缺传递依赖；生产 H5 无需 devtools，统一 stub。
    alias: {
      // 与 desktop / mobile vitest 一致：直接解析 workspace 源码，
      // 避免 CI 上未构建 @oa4rust/sdk/dist 时解析失败。
      '@oa4rust/sdk': resolve(import.meta.dirname, '../frontend/packages/sdk/src'),
      '@oa4rust/core': resolve(import.meta.dirname, '../frontend/packages/core/src'),
      // 五端共享 GLASS 公共层（不新增 package.json 依赖与 lockfile 变更）。
      '@shared-pc/theme': resolve(import.meta.dirname, '../../packages/shared-pc-theme'),
      '@vue/devtools-api': new URL('./src/devtools-stub.ts', import.meta.url).pathname,
      '@vue/devtools-kit': new URL('./src/devtools-stub.ts', import.meta.url).pathname,
    },
  },
  plugins: uni(),
  css: {
    // wot-design-uni 的 wd-* 组件使用 SCSS；modern-compiler 避免 sass legacy JS API 弃用告警。
    preprocessorOptions: {
      // quietDeps：只静默 node_modules 依赖（wot-design-uni）的 sass 弃用告警，
      // 本仓库自己的 SCSS 告警仍然可见；避免第三方弃用把 0 告警门禁打红。
      scss: {
        api: 'modern-compiler',
        quietDeps: true,
        silenceDeprecations: ['import', 'global-builtin'],
      },
    },
  },
  server: {
    port: 5174,
    host: true,
    // 允许 Vite dev server 读取仓库根的共享主题包。
    fs: { allow: [resolve(import.meta.dirname, '../../')] },
    proxy: {
      '/oa4rust-api': { target: 'http://localhost:3000', changeOrigin: true, rewrite: (p) => p.replace(/^\/oa4rust-api/, '') },
      // 与 desktop 对齐：生产网关剥离 /oa4rust-ws，dev/e2e 也需要同一前缀代理，
      // 否则 mobile 端接入实时 WebSocket 时握手会落到 Vite 静态服务而失败。
      '/oa4rust-ws': { target: 'ws://localhost:3000', ws: true, rewrite: (p) => p.replace(/^\/oa4rust-ws/, '') },
      '/ws': { target: 'ws://localhost:3000', ws: true },
    },
  },
  build: {
    sourcemap: false,
  },
})
