// @vitest-environment jsdom
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
/**
 * 前端可访问性门禁（P1-4 最小可跑轨）。
 *
 * 为什么是 jsdom + axe-core 而不是 Playwright：仓里 e2e 轨需要真后端 + 种子数据
 * （oa4rust-web.yml 的 e2e-live 只在 dispatch 跑），做「本地可跑、秒级反馈」的
 * a11y 门禁用不上浏览器。这里用已装的 vitest + jsdom 挂载真实页面组件，
 * 交给 axe-core 扫描。
 *
 * 判据：只对 serious / critical 违规报红；minor / moderate 只打印。
 * 基线：已知违规必须登记在 a11y-exemptions.json 并写理由；新违规一律红；
 * 登记了但已不再出现的条目也红（腐尸检查）。
 */
import axe, { type AxeResults, type ImpactValue, type Result } from 'axe-core'
import { describe, expect, it } from 'vitest'
import { type Component, createApp, defineComponent, h } from 'vue'
import ListLoadError from '../../frontend/apps/desktop/src/views/ListLoadError.vue'
import MessageCenterView from '../../frontend/apps/desktop/src/views/MessageCenterView.vue'
import exemptions from './a11y-exemptions.json'

interface PageCase {
  /** 稳定标识：exemptions 的键前缀，改名等于清理基线。 */
  name: string
  component: Component
  /** 挂载前需要的全局插件 / 注入。 */
  setup?: (app: ReturnType<typeof createApp>) => void
}

const queryClient = (): QueryClient =>
  new QueryClient({
    defaultOptions: { queries: { retry: false } },
  })

const PAGES: PageCase[] = [
  {
    name: 'desktop/MessageCenterView',
    component: MessageCenterView,
    setup: (app) => {
      app.use(VueQueryPlugin, { queryClient: queryClient() })
    },
  },
  {
    // 纯展示的页面级错误态：props 固定成首屏失败态。
    name: 'desktop/ListLoadError(empty)',
    component: defineComponent({
      render: () => h(ListLoadError, { message: '列表加载失败', mode: 'empty' }),
    }),
  },
]

const IMPACTS_TO_FAIL: ImpactValue[] = ['serious', 'critical']

function render(component: Component, setup?: (app: ReturnType<typeof createApp>) => void): HTMLElement {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(component)
  setup?.(app)
  app.mount(host)
  return host
}

function describeViolation(page: string, v: Result): string {
  const targets = v.nodes.flatMap((n) => n.target).join(', ')
  return `${page}::${v.id} [${v.impact}] ${v.help} → ${targets}`
}

/** 让挂载期间产生的异步查询（失败的也会进 error 态）稳定下来。 */
async function settle(): Promise<void> {
  await new Promise((r) => setTimeout(r, 100))
}

describe('a11y: 真实页面组件（jsdom + axe-core）', () => {
  for (const page of PAGES) {
    it(page.name, async () => {
      const host = render(page.component, page.setup)
      await settle()
      const results: AxeResults = await axe.run(host, {
        runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa'] },
      })
      document.body.removeChild(host)

      const seen = new Set<string>()
      const failures: string[] = []
      for (const v of results.violations) {
        const key = `${page.name}::${v.id}`
        const line = describeViolation(page.name, v)
        if (IMPACTS_TO_FAIL.includes(v.impact ?? 'minor')) {
          if (key in exemptions) {
            seen.add(key)
            console.log(`[exempt] ${line}\n         理由: ${(exemptions as Record<string, string>)[key]}`)
          } else {
            failures.push(line)
          }
        } else {
          console.log(`[minor] ${line}`)
        }
      }

      const stale = Object.keys(exemptions).filter((k) => k.startsWith(`${page.name}::`) && !seen.has(k))

      expect(
        failures,
        `新出现的 serious/critical a11y 违规（请修，确属已知问题才登记豁免）:\n${failures.join('\n')}`,
      ).toEqual([])
      expect(stale, `a11y-exemptions.json 中的条目已不再出现（腐尸），请删除:\n${stale.join('\n')}`).toEqual([])
    })
  }
})
