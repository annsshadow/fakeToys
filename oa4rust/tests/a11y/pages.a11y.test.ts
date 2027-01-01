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
 *
 * t884 扩展：从 2 页扩到 5 个代表页（登录 / 消息中心 / 待办 / 搜索 + 错误态），
 * 覆盖输入框、列表、筛选表单、分页、链接等常见控件族。未纳 AppShell：
 * 它依赖真 SDK 单例 + pinia + 路由守卫，jsdom 挂载要桩一整套环境，脆弱且
 * 与契约测试重复（AppShell.drawerKeyboard.behavior / aiShell.behavior），故不在本门禁范围。
 */
import axe, { type AxeResults, type ImpactValue, type Result } from 'axe-core'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type Component, createApp, defineComponent, h } from 'vue'
import ListLoadError from '../../frontend/apps/desktop/src/views/ListLoadError.vue'
import MessageCenterView from '../../frontend/apps/desktop/src/views/MessageCenterView.vue'
import SearchApp from '../../frontend/apps/desktop/src/views/SearchApp.vue'
import WorkbenchTodo from '../../frontend/apps/desktop/src/views/WorkbenchTodo.vue'
import LoginScreen from '../../frontend/packages/ui/src/components/LoginScreen.vue'
import exemptions from './a11y-exemptions.json'

/**
 * 豁免基线可以为空：空对象表示当前没有已登记的已知违规（新违规仍必须红）。
 * 不允许用 "//" 之类的注释键占位；只把 <page>::<axe rule id> 形状的键当作豁免条目。
 */
const exemptionMap = exemptions as Record<string, string>
const exemptionKeys = Object.keys(exemptionMap).filter((k) => k.includes('::'))

// 页面里用到 useRoute/useRouter + <router-link>；门禁只关心静态可访问性，给最小桩。
vi.mock('vue-router', () => ({
  useRoute: () => ({ params: {}, query: {}, path: '/', name: 'a11y-probe' }),
  useRouter: () => ({ push: () => {}, replace: () => {} }),
  RouterLink: defineComponent({ props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: String(props.to ?? '#') }, slots.default?.()) } }),
}))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-a11y', roles: [] } }, getToken: () => 'a11y-probe' }),
}))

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

/** 所有页面共享的最小挂载环境：vue-query + <router-link> 桩。 */
function baseSetup(app: ReturnType<typeof createApp>): void {
  app.use(VueQueryPlugin, { queryClient: queryClient() })
  app.component('router-link', defineComponent({ props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: String(props.to ?? '#') }, slots.default?.()) } }))
}

const PAGES: PageCase[] = [
  {
    name: 'desktop/LoginScreen',
    component: LoginScreen,
    setup: baseSetup,
  },
  {
    name: 'desktop/MessageCenterView',
    component: MessageCenterView,
    setup: baseSetup,
  },
  {
    name: 'desktop/WorkbenchTodo',
    component: WorkbenchTodo,
    setup: baseSetup,
  },
  {
    name: 'desktop/SearchApp',
    component: SearchApp,
    setup: baseSetup,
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

beforeEach(() => {
  // 页面首屏请求走本地桩，保持离线；只返回空列表，axe 只关心静态 DOM。
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, json: async () => ({ data: { items: [], total: 0 } }) })))
})
afterEach(() => {
  vi.unstubAllGlobals()
})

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
          if (exemptionKeys.includes(key)) {
            seen.add(key)
            console.log(`[exempt] ${line}\n         理由: ${exemptionMap[key]}`)
          } else {
            failures.push(line)
          }
        } else {
          console.log(`[minor] ${line}`)
        }
      }

      const stale = exemptionKeys.filter((k) => k.startsWith(`${page.name}::`) && !seen.has(k))

      expect(
        failures,
        `新出现的 serious/critical a11y 违规（请修，确属已知问题才登记豁免）:\n${failures.join('\n')}`,
      ).toEqual([])
      expect(stale, `a11y-exemptions.json 中的条目已不再出现（腐尸），请删除:\n${stale.join('\n')}`).toEqual([])
    })
  }
})
