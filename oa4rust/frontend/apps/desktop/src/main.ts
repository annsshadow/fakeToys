// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { api, setWebSocketBase } from '@oa4rust/sdk'
import { createThemeProvider, useSession } from '@oa4rust/sdk/vue'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { createPinia } from 'pinia'
import { createApp, h } from 'vue'
import { createRouter, createWebHistory, RouterView } from 'vue-router'
import { installFormErrorA11y } from './utils/formErrorA11y'
import { installDesktopPctShell } from './adapters/pctShell'
import { installDesktopPctFx } from './adapters/pctFx'
import { installGlobalSearchShortcut } from './utils/globalSearchShortcut'
import { installLabelA11y } from './utils/labelA11y'
import { installLoadingA11y } from './utils/loadingA11y'
import { registerSW } from './registerSW'
import { installViewModalManager } from './utils/modalFocus'
import { installProgressA11y } from './utils/progressA11y'
import { createRouteAnnouncer } from './utils/routeAnnouncer'
import { installSearchFieldA11y } from './utils/searchFieldA11y'
import { watchSessionCacheReset } from './utils/sessionCache'
import { installSkipLink } from './utils/skipLink'
import { installTableA11y } from './utils/tableA11y'
import { shouldRetryQuery } from './views/listQuery'
import '@oa4rust/ui'
import AppShell from '@oa4rust/ui/components/AppShell.vue'
import LoginScreen from '@oa4rust/ui/components/LoginScreen.vue'
import OAuthCallback from '@oa4rust/ui/views/OAuthCallback.vue'
import NotFoundView from './views/NotFoundView.vue'
// 统一设计系统：Tailwind v4 令牌 + 语义色 + Inter；必须在组件样式之前加载。
import './styles/o2-design.css'
// 统一 GLASS 公共层：反向别名读取 o2 既有令牌，必须位于 o2-design.css 之后。
import './styles/pct-bridge.css'

// 测试服子路径部署：API / WS 走独立前缀，由 nginx 反代到后端服务。
// 前端代码里的 API 与 WS 路径字面量保持不变，只在入口统一注入前缀。
api.setBase('/oa4rust-api')
setWebSocketBase('/oa4rust-ws')

// 核心 OA 唯一权威路由表：一功能=唯一 canonical 路径 + 唯一页面组件。
// 非 OA 功能（论坛/IM/会议/设计器/部署运维/PDF/三方成员等）及旧 URL 别名已彻底裁撤。
const router = createRouter({
  history: createWebHistory('/oa4rust/'),
  routes: [
    { path: '/login', name: 'Login', component: LoginScreen, meta: { requiresAuth: false } },
    {
      path: '/',
      name: 'AppShell',
      component: AppShell,
      meta: { requiresAuth: true },
      children: [
        { path: '', redirect: '/workbench/today', name: 'AppShellHome' },

        // 我的工作台
        {
          path: '/workbench/today',
          name: 'WorkbenchToday',
          component: () => import('./views/WorkbenchToday.vue'),
          meta: { title: '今日概览' },
        },
        {
          path: '/workbench/todo',
          name: 'WorkbenchTodo',
          component: () => import('./views/WorkbenchTodo.vue'),
          meta: { title: '我的待办' },
        },
        {
          path: '/workbench/messages',
          name: 'MessageCenterView',
          component: () => import('./views/MessageCenterView.vue'),
          meta: { title: '消息与通知' },
        },

        // 审批与任务
        {
          path: '/approval/todo',
          name: 'ApprovalTodo',
          component: () => import('./views/ApprovalTodo.vue'),
          meta: { title: '待我审批' },
        },
        {
          path: '/approval/done',
          name: 'ApprovalDoneView',
          component: () => import('./views/ApprovalDoneView.vue'),
          meta: { title: '我已办理' },
        },
        {
          path: '/approval/started',
          name: 'StartedWorkView',
          component: () => import('./views/StartedWorkView.vue'),
          meta: { title: '我发起的审批' },
        },
        {
          path: '/approval/start',
          name: 'StartProcessView',
          component: () => import('./views/StartProcessView.vue'),
          meta: { title: '发起流程' },
        },
        {
          path: '/approval/draft',
          name: 'DraftBoxView',
          component: () => import('./views/DraftBoxView.vue'),
          meta: { title: '草稿箱' },
        },
        {
          path: '/approval/cc',
          name: 'ApprovalCcView',
          component: () => import('./views/ApprovalCcView.vue'),
          meta: { title: '抄送我的' },
        },
        {
          path: '/approval/detail/:id',
          name: 'ApprovalTaskDetail',
          component: () => import('./views/ApprovalTaskDetail.vue'),
          meta: { title: '审批任务详情' },
        },

        // 组织与人员
        {
          path: '/org/directory',
          name: 'OrgDirectoryView',
          component: () => import('./views/OrgDirectoryView.vue'),
          meta: { title: '通讯录' },
        },
        {
          path: '/org/team',
          name: 'MyTeamView',
          component: () => import('./views/MyTeamView.vue'),
          meta: { title: '我的团队' },
        },
        {
          path: '/org/person/:id',
          name: 'PersonDetailView',
          component: () => import('./views/PersonDetailView.vue'),
          meta: { title: '人员详情' },
        },
        {
          path: '/org/accounts',
          name: 'AccountManagementView',
          component: () => import('./views/AccountManagementView.vue'),
          meta: { title: '账号管理' },
        },

        // 内容中心
        {
          path: '/content/documents',
          name: 'ContentDocumentsView',
          component: () => import('./views/ContentDocumentsView.vue'),
          meta: { title: '内容中心 · 文档' },
        },
        {
          path: '/content/channels',
          name: 'ContentChannelsView',
          component: () => import('./views/ContentChannelsView.vue'),
          meta: { title: '内容中心 · 栏目' },
        },
        {
          path: '/content/review',
          name: 'ContentReviewView',
          component: () => import('./views/ContentReviewView.vue'),
          meta: { title: '内容中心 · 内容审核' },
        },
        {
          path: '/content/files',
          name: 'ContentFilesView',
          component: () => import('./views/ContentFilesView.vue'),
          meta: { title: '内容中心 · 文件空间' },
        },
        {
          path: '/content/search',
          name: 'ContentSearch',
          component: () => import('./views/SearchApp.vue'),
          meta: { title: '内容中心 · 搜索' },
        },
        {
          path: '/content/collect',
          name: 'CollectView',
          component: () => import('./views/CollectView.vue'),
          meta: { title: '内容中心 · 我的收藏' },
        },
        {
          path: '/content/recycle',
          name: 'ContentRecycle',
          component: () => import('./views/RecycleApp.vue'),
          meta: { title: '内容中心 · 回收站' },
        },
        {
          path: '/content/detail/:id',
          name: 'ContentDetailView',
          component: () => import('./views/ContentDetailView.vue'),
          meta: { title: '内容中心 · 文档详情' },
        },

        // 个人与出勤（核心 OA 支撑页）
        {
          path: '/personal',
          name: 'Personal',
          component: () => import('./views/Personal.vue'),
          meta: { title: '个人中心' },
        },
        {
          path: '/calendar',
          name: 'CalendarApp',
          component: () => import('./views/CalendarApp.vue'),
          meta: { title: '日历' },
        },
        {
          path: '/attendance',
          name: 'AttendanceApp',
          component: () => import('./views/AttendanceApp.vue'),
          meta: { title: '考勤管理' },
        },

        // 系统管理（权威路径，admin 前缀受角色守卫保护）
        {
          path: '/admin/settings',
          name: 'AdminSettings',
          component: () => import('./views/Settings.vue'),
          meta: { title: '系统设置' },
        },
        {
          path: '/admin/notifications',
          name: 'AdminNotifications',
          component: () => import('./views/JPushApp.vue'),
          meta: { title: '推送运维' },
        },
        {
          path: '/admin/announcements',
          name: 'AdminAnnouncements',
          component: () => import('./views/AnnouncementAdmin.vue'),
          meta: { title: '公告管理' },
        },
        {
          path: '/admin/automation-rules',
          name: 'AdminAutomationRules',
          component: () => import('./views/AutomationRulesView.vue'),
          meta: { title: '自动化规则' },
        },
        {
          path: '/admin/process-bpmn',
          name: 'AdminProcessBpmn',
          component: () => import('./views/ProcessBpmnView.vue'),
          meta: { title: '流程 BPMN 导入导出' },
        },

        // 日志与审计：独立一级域，唯一权威路径，不再内嵌系统管理或保留 /admin/logs 别名。
        {
          path: '/admin/log-viewer',
          name: 'LogViewerApp',
          component: () => import('./views/LogViewerApp.vue'),
          meta: { title: '日志与审计' },
        },
      ],
    },
    {
      path: '/oauth/callback/:platform',
      name: 'OAuthCallback',
      component: OAuthCallback,
      meta: { requiresAuth: false },
    },
    {
      path: '/404',
      name: 'NotFound',
      component: NotFoundView,
      meta: { requiresAuth: false, title: '页面未找到' },
    },
    { path: '/:pathMatch(.*)*', redirect: '/login' },
  ],
})

router.beforeEach(async (to) => {
  // 未知路径由 catch-all 兜到 /login 时重定向到真实 404 页，而非静默跳登录；
  // 保留 catch-all 字面量以兼容既有路由表契约与登录守卫。
  const fromCatchAll = to.redirectedFrom?.matched?.some((record) => record.path === '/:pathMatch(.*)*')
  if (to.name === 'Login' && fromCatchAll) {
    return { name: 'NotFound', query: { from: to.redirectedFrom?.fullPath ?? to.fullPath } }
  }
  if (to.meta.requiresAuth !== false) {
    const session = useSession()
    await session.init()
    if (!session.isAuthenticated && to.name !== 'Login' && !to.path.startsWith('/oauth')) {
      return { name: 'Login', query: { redirect: to.fullPath } }
    }
    // 管理区仅向明确拥有 admin 角色的登录用户开放（后端 auth_role.name='admin'）。
    // fail-safe：whoami 返回的 roleList 由 SDK 映射为 roles，未明确授权者回工作台，不硬拒为登录页。
    if (to.path.startsWith('/admin')) {
      const roles = session.state.user?.roles ?? []
      const isAdmin = roles.some((role) => role.toLowerCase() === 'admin')
      if (!isAdmin) return { name: 'WorkbenchToday' }
    }
  }
  // 未知路径由 catch-all 兜到登录页；已登录用户不应停留登录页，回默认落地页。
  // 仅在确实由其它路径重定向而来时触发，直接访问 /login（切换账号）不拦。
  if (to.name === 'Login' && to.redirectedFrom) {
    const session = useSession()
    await session.init()
    if (session.isAuthenticated) return { name: 'WorkbenchToday' }
  }
})

// 路由均声明 meta.title，导航后同步到 document.title（多标签页/历史记录可辨识）。
// R231：导航后同时播报新页面标题并把键盘焦点移到主内容（WCAG 2.4.3 / 4.1.3）。
const routeAnnouncer = createRouteAnnouncer()
router.afterEach((to) => {
  const title = to.meta.title as string | undefined
  document.title = title ? `${title} · OA4Rust` : 'OA4Rust'
  routeAnnouncer.announce(to)
})

const queryClient = new QueryClient({
  defaultOptions: {
    queries: { staleTime: 5 * 60 * 1000, retry: shouldRetryQuery, refetchOnWindowFocus: false },
    // R133：写请求不自动重试。网络中断时「请求已到服务端但响应没回来」再重发一次，
    // 对非幂等的创建/审批就是重复提交；宁可让用户手动重试。
    mutations: { retry: 0 },
  },
})

const themeProvider = createThemeProvider()
themeProvider.init()
installDesktopPctShell(themeProvider, router)
installDesktopPctFx()

const app = createApp({ render: () => h(RouterView) })
// 全局兜底：未捕获渲染/Promise 错误进 console 与用户可见 toast，不静默吞。
// 3s 节流防连环错误触发 toast 风暴。
let lastUnhandledToast = 0
function reportUnhandled(err: unknown, source: string): void {
  console.error('[unhandled]', source, err)
  const now = Date.now()
  if (now - lastUnhandledToast < 3000) return
  lastUnhandledToast = now
  import('./utils/toast').then(({ toast }) => toast.error('页面发生意外错误，请重试'))
}
app.config.errorHandler = (err, _instance, info) => reportUnhandled(err, info)
window.addEventListener('unhandledrejection', (e) => {
  // Vue 内部的 Promise 错误已由 errorHandler 上报，这里只兜 Vue 之外的
  if (e.reason instanceof Error && e.reason.stack?.includes('vue')) return
  reportUnhandled(e.reason, 'unhandledrejection')
})
app.use(createPinia())
app.use(router)
app.use(VueQueryPlugin, { queryClient })
// 登录人变化（登出/切换/换账号重登）即清查询缓存——视图 queryKey 不含登录人，
// 保留缓存会把上一账号 staleTime 内的数据渲染给当前账号（跨账号数据泄漏）。
watchSessionCacheReset(queryClient, () => useSession().state.user?.unique ?? null)
// R162：视图层手写模态统一支持 Escape 关闭、Tab 焦点陷阱与关闭后焦点归还。
installViewModalManager()
// R187：全局跳转到主要内容链接（WCAG 2.4.1），卸载时无需清理（应用生命周期内常驻）。
installSkipLink()
// R188：全局表单错误无障碍关联（WCAG 3.3.1 / 4.1.2），观察 v-if 异步插入的错误文本。
installFormErrorA11y()
// R202：全局表格表头作用域增强（WCAG 1.3.1），观察 v-if 异步插入的数据表格。
installTableA11y()
// R213：全局孤儿表单标签关联（WCAG 1.3.1 / 4.1.2），观察 v-if 异步插入的表单。
installLabelA11y()
// R215：加载指示器补 role=status 与读屏可见文案（WCAG 4.1.3），观察 v-if 异步插入。
installLoadingA11y()
installProgressA11y()
// R217：placeholder-only 搜索框补读屏可访问名称（WCAG 4.1.2 / 3.3.2）。
installSearchFieldA11y()
// R207：顶栏搜索框宣称的 ⌘K/Ctrl+K 须在应用任意位置可用。
installGlobalSearchShortcut()
app.mount('#o2-app-root')
// #530：生产环境注册 PWA Service Worker（registerSW 内部按 PROD 与浏览器能力守卫）。
void registerSW()
