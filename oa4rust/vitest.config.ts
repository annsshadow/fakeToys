// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { resolve } from 'node:path'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [vue()],
  resolve: {
    alias: {
      '@oa4rust/sdk': resolve(__dirname, 'frontend/packages/sdk/src'),
      '@oa4rust/core': resolve(__dirname, 'frontend/packages/core/src'),
      '@oa4rust/ui': resolve(__dirname, 'frontend/packages/ui/src'),
      '@shared-pc/theme': resolve(__dirname, '../packages/shared-pc-theme'),
    },
  },
  test: {
    globals: true,
    environment: 'node',
    // 业务时区固定 UTC+8（与 utils/date.ts 的 businessTodayYMD、views/timerStart.ts 的
    // beijingNow 同口径）：日期展示契约以北京墙钟书写期望值，CI（ubuntu）默认 UTC，
    // 不钉住 TZ 时 formatBusinessDateTime 会按宿主时区偏移（如 12:49 → 04:49）。
    env: { TZ: 'Asia/Shanghai' },
    // 默认 5s 超时在高负载/并行冷启动下会误伤「首测模块重导入」类用例
    // （session / api-with-sdk 单独跑 1.5-2s，全量并行时偶发 >5s 假红）。
    // 放宽到 15s 保留真慢 bug 检测，同时消除负载型 flake。
    testTimeout: 15000,
    hookTimeout: 15000,
    include: ['**/*.test.ts'],
    // t662：包级 dist 里的旧编译测试也会被收集（ENOENT dist/api.ts），排除任意层级的 dist。
    exclude: ['node_modules', '**/dist/**', '**/node_modules/**', 'mobile/**', 'test-results/**'],
    // 持久化 transform 缓存：全量跑「transforming modules 45s · re-done on every run」占墙钟近半；
    // 开启 fsModuleCache 后重跑直接命中 node_modules/.vitest-cache，CI（每 job 冷启动）
    // 与本地反复验证均受益，测试语义不变。
    fsModuleCache: true,
    coverage: {
      provider: 'v8',
      reporter: ['text', 'html', 'json', 'lcov'],
      reportsDirectory: './coverage',
      // Coverage for files that can be tested with Node environment
      include: [
        'frontend/packages/sdk/src/**/*.ts',
        'frontend/packages/core/src/**/*.ts',
        'frontend/packages/apis/src/index.ts',
        'frontend/apps/desktop/src/views/**/*.ts',
        'frontend/apps/desktop/src/contracts/**/*.ts',
        'frontend/apps/desktop/src/utils/**/*.ts',
      ],
      exclude: [
        '**/*.test.ts',
        '**/node_modules/**',
        '**/vite-env.d.ts',
        '**/vite.config.ts',
        '**/unocss.config.ts',
        'frontend/packages/apis/src/export.ts',
        'frontend/packages/apis/src/locales/**',
        'frontend/packages/apis/src/api-coverage-generated.test.ts',
        'frontend/packages/apis/src/api-functional-tests.test.ts',
        // 结构不可测：纯类型声明（interface/type），运行时无语句可执行。
        'frontend/packages/core/src/types.ts',
        // 结构不可测：纯 barrel re-export，逻辑都在被转出的模块里（已各自计入覆盖）。
        'frontend/packages/sdk/src/index.ts',
        'frontend/packages/core/src/index.ts',
      ],
      // Per-file thresholds
      // ── 覆盖率豁免策略（2026-09-18 审计，详见 oa4rust/docs/unit-test-coverage-exemptions.md）：
      //  - 有可执行分支的模块 → 设真实 floor，防止覆盖回退；
      //  - 结构不可测（生成器产物 / uni-app 入口）→ 显式 exclude 并注释理由；
      //  - 剩余未覆盖语句逐文件判定：可测的已补测，不可测的在此声明豁免。
      // 2026-10-28：perFile 收为 false——vitest 里 glob 键**始终**按 per-file 生效，
      // 不受该开关影响；该开关只决定**顶层**数字阈值按全局（false）还是逐文件（true）。
      // 顶层 97/84 是全局棘轮（2026-10-28 实测 statements 97.16 / branches 84.68，
      // 见 docs/plans/2026-10-27-comprehensive-test-coverage.md「oa4rust/frontend 建议 floor」），
      // 余量极薄（0.16/0.68）是有意为之：任何一处覆盖回退都会立刻红。
      perFile: false,
      thresholds: {
        statements: 97,
        branches: 84,
        // 生成的一行 HTTP 包装器（62 个 API 模块）无可测分支：api-coverage-generated.test.ts
        // 已实跑每个方法触发 V8 覆盖，剩余 ~3% 未覆盖行是生成器模板的纯转发行，
        // 属结构不可测——维持 90% floor 即豁免线（低于此说明生成测试集坏了）。
        'frontend/packages/apis/src/index.ts': {
          lines: 90,
          functions: 90,
          branches: 80,
          statements: 90,
        },
        // SDK 模块 2026-09-18 实测 97-100%（app/widget/theme/router 已 100%）；
        // 80% floor 锁住已达成水平，防回退。session.ts 1 行（legacy storage catch）与
        // api.ts 个别超时分支属难触发路径，豁免在 audit 文档记录。
        'frontend/packages/sdk/src/**/*.ts': {
          lines: 80,
          functions: 80,
          branches: 50,
          statements: 80,
        },
        // contracts 三文件（designer/xform/process-definition）纯逻辑分支已补测
        // （designer.test.ts / xform.test.ts / xform.dom.test.ts / process-definition.test.ts）；
        // 70% floor 锁住可执行覆盖，声明/配置层（接口定义）不计入。
        'frontend/apps/desktop/src/contracts/**/*.ts': {
          lines: 70,
          functions: 70,
          branches: 60,
          statements: 70,
        },
        // utils：toast.ts（showToast 管道 + confirmMsg 全路径）与 sandbox.ts 已 90%+；
        // 80% floor 锁住，防回退。
        'frontend/apps/desktop/src/utils/**/*.ts': {
          lines: 80,
          functions: 80,
          branches: 50,
          statements: 80,
        },
        // Views: Vue single-file component logic
        'frontend/apps/desktop/src/views/**/*.ts': {
          lines: 50,
          functions: 50,
          branches: 45,
          statements: 50,
        },
      },
    },
  },
})

/**
 * Coverage strategy notes:
 *
 * 1. UNIT TEST COVERAGE (this config):
 *    - SDK modules: 75-100% (achieved)
 *    - Views: 62-100% (achieved for testable ones)
 *    - API declarations: ~20% (requires browser E2E for full coverage)
 *
 * 2. PLAYWRIGHT E2E COVERAGE (requires live backend):
 *    - 启用 COLLECT_COVERAGE=true
 *    - 当前E2E测试覆盖关键API路径（BBS、IM、工作流）
 *    - 通过 /app/ 路由覆盖大量前端代码
 *
 * 3. To enable Playwright coverage:
 *    COLLECT_COVERAGE=true npx playwright test --project=coverage-chromium
 *    输出到 coverage-e2e/lcov.info
 *
 * 4. RUST COVERAGE:
 *    - Run: cargo tarpaulin --workspace --out Lcov
 *    - Output: coverage-rust/lcov.info
 *    - Merge with JS coverage using lcov
 */
