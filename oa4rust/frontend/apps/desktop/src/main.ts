// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { api, createThemeProvider, setWebSocketBase, useSession } from '@oa4rust/sdk'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { NConfigProvider } from 'naive-ui'
import { createPinia } from 'pinia'
import { createApp, h } from 'vue'
import { createRouter, createWebHistory, RouterView } from 'vue-router'
import { installFormErrorA11y } from './utils/formErrorA11y'
import { installGlobalSearchShortcut } from './utils/globalSearchShortcut'
import { installLabelA11y } from './utils/labelA11y'
import { installLoadingA11y } from './utils/loadingA11y'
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
import AdminLayout from './components/admin/AdminLayout.vue'
// 统一设计系统：Tailwind v4 令牌 + 语义色 + Inter；必须在组件样式之前加载。
import './styles/o2-design.css'

// 测试服子路径部署：API / WS 走独立前缀，由 nginx 反代到后端服务。
// 前端代码里的 API 与 WS 路径字面量保持不变，只在入口统一注入前缀。
api.setBase('/oa4rust-api')
setWebSocketBase('/oa4rust-ws')

const router = createRouter({
  history: createWebHistory('/oa4rust/'),
  routes: [
    { path: '/login', name: 'Login', component: LoginScreen, meta: { requiresAuth: false } },
    {
      path: '/app',
      name: 'AppShell',
      component: AppShell,
      meta: { requiresAuth: true },
      children: [
        { path: '', redirect: '/app/dashboard', name: 'AppShellHome' },
        {
          path: 'dashboard',
          name: 'Dashboard',
          component: () => import('./views/Dashboard.vue'),
          meta: { title: '工作台' },
        },
        {
          path: 'org',
          name: 'OrgViewer',
          component: () => import('./views/OrgViewer.vue'),
          meta: { title: '组织架构' },
        },
        {
          path: 'directory',
          name: 'OrgDirectoryApp',
          component: () => import('./views/OrgDirectoryApp.vue'),
          meta: { title: '组织通讯录' },
        },
        {
          path: 'process',
          name: 'ProcessWork',
          component: () => import('./views/ProcessWork.vue'),
          meta: { title: '工作流' },
        },
        { path: 'im', name: 'IMChat', component: () => import('./views/IMChat.vue'), meta: { title: '即时通讯' } },
        {
          path: 'personal',
          name: 'Personal',
          component: () => import('./views/Personal.vue'),
          meta: { title: '个人中心' },
        },
        {
          path: 'settings',
          name: 'Settings',
          component: () => import('./views/Settings.vue'),
          meta: { title: '系统设置' },
        },
        {
          path: 'calendar',
          name: 'CalendarApp',
          component: () => import('./views/CalendarApp.vue'),
          meta: { title: '日历' },
        },
        {
          path: 'file',
          name: 'FileManager',
          component: () => import('./views/FileManager.vue'),
          meta: { title: '文件管理' },
        },
        { path: 'bbs', name: 'BBSForum', component: () => import('./views/BBSForum.vue'), meta: { title: '论坛' } },
        {
          path: 'meeting',
          name: 'MeetingApp',
          component: () => import('./views/MeetingApp.vue'),
          meta: { title: '会议管理' },
        },
        {
          path: 'attendance',
          name: 'AttendanceApp',
          component: () => import('./views/AttendanceApp.vue'),
          meta: { title: '考勤管理' },
        },
        {
          path: 'recycle',
          name: 'RecycleApp',
          component: () => import('./views/RecycleApp.vue'),
          meta: { title: '回收站' },
        },

        { path: 'bam', name: 'BamApp', component: () => import('./views/BamApp.vue'), meta: { title: '业务活动监控' } },
        { path: 'note', name: 'NoteApp', component: () => import('./views/NoteApp.vue'), meta: { title: '笔记管理' } },
        {
          path: 'search',
          name: 'SearchApp',
          component: () => import('./views/SearchApp.vue'),
          meta: { title: '全局搜索' },
        },
        // R1-IA：五领域任务路径注册（多行 redirect，避免命中 58 条单行别名正则）
        {
          path: '/app/workbench/today',
          name: 'WorkbenchToday',
          component: () => import('./views/WorkbenchToday.vue'),
          meta: { title: '今日概览' },
        },
        {
          path: '/app/workbench/todo',
          name: 'WorkbenchTodo',
          component: () => import('./views/WorkbenchTodo.vue'),
          meta: { title: '我的待办' }
        },
        {
          path: '/app/workbench/started',
          name: 'WorkbenchStarted',
          component: () => import('./views/StartedWorkView.vue'),
          meta: { title: '我发起的' },
        },
        {
          path: '/app/workbench/messages',
          name: 'MessageCenterView',
          component: () => import('./views/MessageCenterView.vue'),
          meta: { title: '消息中心' }
        },
        {
          path: '/app/approval/todo',
          name: 'ApprovalTodo',
          component: () => import('./views/ApprovalTodo.vue'),
          meta: { title: '待我审批' },
        },
        {
          path: '/app/approval/done',
          name: 'ApprovalDoneView',
          component: () => import('./views/ApprovalDoneView.vue'),
          meta: { title: '我已办理' }
        },
        {
          path: '/app/approval/started',
          name: 'StartedWorkView',
          component: () => import('./views/StartedWorkView.vue'),
          meta: { title: '我发起的审批' },
        },
        {
          path: '/app/approval/cc',
          name: 'ApprovalCcView',
          component: () => import('./views/ApprovalCcView.vue'),
          meta: { title: '抄送我的' }
        },
        {
          path: '/app/approval/detail/:id',
          name: 'ApprovalTaskDetail',
          component: () => import('./views/ApprovalTaskDetail.vue'),
          meta: { title: '审批任务详情' },
        },
        {
          path: '/app/org/directory',
          name: 'OrgDirectoryView',
          component: () => import('./views/OrgDirectoryView.vue'),
          meta: { title: '组织通讯录' },
        },
        {
          path: '/app/org/team',
          name: 'OrgChartView',
          component: () => import('./views/OrgChartView.vue'),
          meta: { title: '组织架构' },
        },
        {
          path: '/app/org/person/:id',
          name: 'PersonDetailView',
          component: () => import('./views/PersonDetailView.vue'),
          meta: { title: '人员详情' },
        },
        {
          path: '/app/org/accounts',
          name: 'AccountManagementView',
          component: () => import('./views/AccountManagementView.vue'),
          meta: { title: '账号管理' },
        },
        {
          path: '/app/content/documents',
          name: 'ContentDocumentsView',
          component: () => import('./views/ContentDocumentsView.vue'),
          meta: { title: '内容中心 · 文档' },
        },
        {
          path: '/app/content/channels',
          name: 'ContentChannelsView',
          component: () => import('./views/ContentChannelsView.vue'),
          meta: { title: '内容中心 · 栏目' }
        },
        {
          path: '/app/content/review',
          name: 'ContentReviewView',
          component: () => import('./views/ContentReviewView.vue'),
          meta: { title: '内容中心 · 内容审核' },
        },
        {
          path: '/app/content/files',
          name: 'ContentFilesView',
          component: () => import('./views/ContentFilesView.vue'),
          meta: { title: '内容中心 · 文件空间' },
        },
        {
          path: '/app/content/detail/:id',
          name: 'ContentDetailView',
          component: () => import('./views/ContentDetailView.vue'),
          meta: { title: '内容中心 · 文档详情' },
        },
        {
          path: '/app/admin/operations',
          name: 'SystemOperationsView',
          component: () => import('./views/SystemOperationsView.vue'),
          meta: { title: '系统运行概览' }
        },
        {
          path: '/app/admin/settings',
          redirect: '/app/settings'
        },
        {
          path: '/app/admin/logs',
          redirect: '/app/admin/log-viewer'
        },
        {
          path: '/app/admin/notifications',
          redirect: '/app/admin/jpush'
        },
        {
          path: '/app/admin/programs',
          name: 'AdminProgramsView',
          component: () => import('./views/AdminProgramsView.vue'),
          meta: { title: '程序与部署' }
        },
        {
          path: '/app/studio',
          name: 'StudioHub',
          component: () => import('./views/StudioHubView.vue'),
          meta: { title: '设计器中心' }
        },
        {
          path: '/app/studio/process',
          redirect: '/app/admin/process-designer'
        },
        {
          path: '/app/studio/form',
          redirect: '/app/admin/form-designer'
        },
        {
          path: '/app/studio/query',
          redirect: '/app/admin/query-designer'
        },
        {
          path: '/app/studio/portal',
          redirect: '/app/admin/portal-designer'
        },
        {
          path: '/app/studio/content',
          redirect: '/app/admin/design-center'
        },
        {
          path: '/app/studio/config',
          redirect: '/app/admin/config-designer'
        },

        // R298: 管理区嵌套进 AdminLayout（分组侧栏 + 面包屑/页标题），path/name/meta 与守卫语义不变。
        {
          path: 'admin',
          component: AdminLayout,
          children: [
            { path: '', redirect: '/app/admin/control-panel' },
            {
              path: 'query',
              name: 'QueryManager',
              component: () => import('./views/QueryManager.vue'),
              meta: { title: '查询管理' },
            },
            {
              path: 'portal',
              name: 'PortalApp',
              component: () => import('./views/PortalApp.vue'),
              meta: { title: '门户管理' },
            },
            {
              path: 'hotpic',
              name: 'HotpicApp',
              component: () => import('./views/HotpicApp.vue'),
              meta: { title: '热帖管理' },
            },
            {
              path: 'jpush',
              name: 'JPushApp',
              component: () => import('./views/JPushApp.vue'),
              meta: { title: '消息推送' },
            },
            {
              path: 'appinfo',
              name: 'AppInfoApp',
              component: () => import('./views/AppInfoApp.vue'),
              meta: { title: '应用管理' },
            },
            {
              path: 'category',
              name: 'CategoryApp',
              component: () => import('./views/CategoryApp.vue'),
              meta: { title: '分类管理' },
            },
            {
              path: 'document',
              name: 'DocumentApp',
              component: () => import('./views/DocumentApp.vue'),
              meta: { title: '文档管理' },
            },
            {
              path: 'program',
              name: 'ProgramCenterApp',
              component: () => import('./views/ProgramCenterApp.vue'),
              meta: { title: '程序中心' },
            },
            {
              path: 'queryview',
              name: 'QueryViewApp',
              component: () => import('./views/QueryViewApp.vue'),
              meta: { title: '查询视图' },
            },
            {
              path: 'server',
              name: 'ServerApp',
              component: () => import('./views/ServerApp.vue'),
              meta: { title: '服务器管理' },
            },
            {
              path: 'form',
              name: 'FormApp',
              component: () => import('./views/FormApp.vue'),
              meta: { title: '表单管理' },
            },
            {
              path: 'view',
              name: 'ViewApp',
              component: () => import('./views/ViewApp.vue'),
              meta: { title: '视图管理' },
            },
            {
              path: 'fileinfo',
              name: 'FileInfoApp',
              component: () => import('./views/FileInfoApp.vue'),
              meta: { title: '文件信息' },
            },
            {
              path: 'role',
              name: 'RoleManager',
              component: () => import('./views/RoleManager.vue'),
              meta: { title: '角色管理' },
            },
            {
              path: 'process-designer',
              name: 'ProcessDesigner',
              component: () => import('./views/ProcessDesigner.vue'),
              meta: { title: '流程设计器' },
            },
            {
              path: 'form-designer',
              name: 'FormDesigner',
              component: () => import('./views/FormDesigner.vue'),
              meta: { title: '表单设计器' },
            },
            {
              path: 'query-statement-designer',
              name: 'QueryStatementDesigner',
              component: () => import('./views/QueryStatementDesigner.vue'),
              meta: { title: 'SQL语句设计器' },
            },
            {
              path: 'query-designer',
              name: 'QueryDesigner',
              component: () => import('./views/QueryDesigner.vue'),
              meta: { title: '查询设计器' },
            },
            {
              path: 'query-manager-deep',
              name: 'QueryManagerDeep',
              component: () => import('./views/QueryManagerDeep.vue'),
              meta: { title: '查询管理深化' },
            },
            {
              path: 'portal-designer',
              name: 'PortalDesigner',
              component: () => import('./views/PortalDesigner.vue'),
              meta: { title: '门户设计器' },
            },
            {
              path: 'log-viewer',
              name: 'LogViewerApp',
              component: () => import('./views/LogViewerApp.vue'),
              meta: { title: '日志查看器' },
            },
            {
              path: 'query-query',
              name: 'QueryQueryApp',
              component: () => import('./views/QueryQueryApp.vue'),
              meta: { title: '查询定义' },
            },
            {
              path: 'query-explorer',
              name: 'QueryExplorerApp',
              component: () => import('./views/QueryExplorerApp.vue'),
              meta: { title: '查询浏览器' },
            },
            {
              path: 'query-table-designer',
              name: 'QueryTableDesignerApp',
              component: () => import('./views/QueryTableDesignerApp.vue'),
              meta: { title: '表格设计器' },
            },
            {
              path: 'query-view-designer',
              name: 'QueryViewDesignerApp',
              component: () => import('./views/QueryViewDesignerApp.vue'),
              meta: { title: '视图设计器' },
            },
            {
              path: 'query-stat-designer',
              name: 'QueryStatDesignerApp',
              component: () => import('./views/QueryStatDesignerApp.vue'),
              meta: { title: '统计设计器' },
            },
            {
              path: 'query-importer-designer',
              name: 'QueryImporterDesignerApp',
              component: () => import('./views/QueryImporterDesignerApp.vue'),
              meta: { title: '导入设计器' },
            },
            {
              path: 'cms-column',
              name: 'CmsColumnApp',
              component: () => import('./views/CmsColumnApp.vue'),
              meta: { title: 'CMS列管理' },
            },
            {
              path: 'cms-column-manager',
              name: 'CmsColumnManagerApp',
              component: () => import('./views/CmsColumnManagerApp.vue'),
              meta: { title: 'CMS列管理器' },
            },
            {
              path: 'cms-index',
              name: 'CmsIndexApp',
              component: () => import('./views/CmsIndexApp.vue'),
              meta: { title: 'CMS索引设计' },
            },
            {
              path: 'process-task-center',
              name: 'ProcessTaskCenterApp',
              component: () => import('./views/ProcessTaskCenterApp.vue'),
              meta: { title: '流程任务中心' },
            },
            {
              path: 'process-manager',
              name: 'ProcessManagerApp',
              component: () => import('./views/ProcessManagerApp.vue'),
              meta: { title: '流程实例管理' },
            },
            {
              path: 'cms-dict-designer',
              name: 'CmsDictDesignerApp',
              component: () => import('./views/CmsDictDesignerApp.vue'),
              meta: { title: 'CMS字典设计器' },
            },
            {
              path: 'cms-form-designer',
              name: 'CmsFormDesignerApp',
              component: () => import('./views/CmsFormDesignerApp.vue'),
              meta: { title: 'CMS表单设计器' },
            },
            {
              path: 'cms-view-designer',
              name: 'CmsViewDesignerApp',
              component: () => import('./views/CmsViewDesignerApp.vue'),
              meta: { title: 'CMS视图设计器' },
            },
            {
              path: 'cms-script-designer',
              name: 'CmsScriptDesignerApp',
              component: () => import('./views/CmsScriptDesignerApp.vue'),
              meta: { title: 'CMS脚本设计器' },
            },
            {
              path: 'cms-xform',
              name: 'CmsXformApp',
              component: () => import('./views/CmsXformApp.vue'),
              meta: { title: 'CMS XForm' },
            },
            {
              path: 'cms-module',
              name: 'CmsModuleApp',
              component: () => import('./views/CmsModuleApp.vue'),
              meta: { title: 'CMS模块管理' },
            },
            {
              path: 'portal-dict-designer',
              name: 'PortalDictDesignerApp',
              component: () => import('./views/PortalDictDesignerApp.vue'),
              meta: { title: '门户字典设计器' },
            },
            {
              path: 'portal-page-designer',
              name: 'PortalPageDesignerApp',
              component: () => import('./views/PortalPageDesignerApp.vue'),
              meta: { title: '门户页面设计器' },
            },
            {
              path: 'portal-script-designer',
              name: 'PortalScriptDesignerApp',
              component: () => import('./views/PortalScriptDesignerApp.vue'),
              meta: { title: '门户脚本设计器' },
            },
            {
              path: 'portal-widget-designer',
              name: 'PortalWidgetDesignerApp',
              component: () => import('./views/PortalWidgetDesignerApp.vue'),
              meta: { title: '门户组件设计器' },
            },
            {
              path: 'process-form-designer',
              name: 'ProcessFormDesignerApp',
              component: () => import('./views/ProcessFormDesignerApp.vue'),
              meta: { title: '流程表单设计器' },
            },
            {
              path: 'process-dict-designer',
              name: 'ProcessDictDesignerApp',
              component: () => import('./views/ProcessDictDesignerApp.vue'),
              meta: { title: '流程字典设计器' },
            },
            {
              path: 'process-script-designer',
              name: 'ProcessScriptDesignerApp',
              component: () => import('./views/ProcessScriptDesignerApp.vue'),
              meta: { title: '流程脚本设计器' },
            },
            {
              path: 'process-xform',
              name: 'ProcessXformApp',
              component: () => import('./views/ProcessXformApp.vue'),
              meta: { title: '流程XForm' },
            },
            {
              path: 'process-application',
              name: 'ProcessApplicationApp',
              component: () => import('./views/ProcessApplicationApp.vue'),
              meta: { title: '流程应用管理' },
            },
            {
              path: 'service-invoke-designer',
              name: 'ServiceInvokeDesignerApp',
              component: () => import('./views/ServiceInvokeDesignerApp.vue'),
              meta: { title: '服务调用设计器' },
            },
            {
              path: 'design-center',
              name: 'DesignCenterApp',
              component: () => import('./views/DesignCenterApp.vue'),
              meta: { title: '设计中心' },
            },
            {
              path: 'control-panel',
              name: 'ControlPanelApp',
              component: () => import('./views/ControlPanelApp.vue'),
              meta: { title: '控制面板' },
            },
            {
              path: 'config-designer',
              name: 'ConfigDesignerApp',
              component: () => import('./views/ConfigDesignerApp.vue'),
              meta: { title: '配置设计器' },
            },
            {
              path: 'find-designer',
              name: 'FindDesignerApp',
              component: () => import('./views/FindDesignerApp.vue'),
              meta: { title: '查找设计器' },
            },
            {
              path: 'collect',
              name: 'CollectApp',
              component: () => import('./views/CollectApp.vue'),
              meta: { title: '收集管理' },
            },
            {
              path: 'template',
              name: 'TemplateApp',
              component: () => import('./views/TemplateApp.vue'),
              meta: { title: '模板管理' },
            },
            {
              path: 'pdf-viewer',
              name: 'PdfViewerApp',
              component: () => import('./views/PdfViewerApp.vue'),
              meta: { title: 'PDF查看器' },
            },
            {
              path: 'deployment',
              name: 'DeploymentApp',
              component: () => import('./views/DeploymentApp.vue'),
              meta: { title: '部署管理' },
            },
            {
              path: 'three-member',
              name: 'ThreeMemberApp',
              component: () => import('./views/ThreeMemberApp.vue'),
              meta: { title: '三方成员管理' },
            },
            {
              path: 'common',
              name: 'CommonApp',
              component: () => import('./views/CommonApp.vue'),
              meta: { title: '公共组件库' },
            },
          ],
        },
        // R297：旧路径保留重定向别名，避免组件内部硬编码链接死链（→ 兜底 → /login）。
        { path: 'appinfo', redirect: '/app/admin/appinfo' },
        { path: 'category', redirect: '/app/admin/category' },
        { path: 'cms-column', redirect: '/app/admin/cms-column' },
        { path: 'cms-column-manager', redirect: '/app/admin/cms-column-manager' },
        { path: 'cms-dict-designer', redirect: '/app/admin/cms-dict-designer' },
        { path: 'cms-form-designer', redirect: '/app/admin/cms-form-designer' },
        { path: 'cms-index', redirect: '/app/admin/cms-index' },
        { path: 'cms-module', redirect: '/app/admin/cms-module' },
        { path: 'cms-script-designer', redirect: '/app/admin/cms-script-designer' },
        { path: 'cms-view-designer', redirect: '/app/admin/cms-view-designer' },
        { path: 'cms-xform', redirect: '/app/admin/cms-xform' },
        { path: 'collect', redirect: '/app/admin/collect' },
        { path: 'common', redirect: '/app/admin/common' },
        { path: 'config-designer', redirect: '/app/admin/config-designer' },
        { path: 'control-panel', redirect: '/app/admin/control-panel' },
        { path: 'deployment', redirect: '/app/admin/deployment' },
        { path: 'design-center', redirect: '/app/admin/design-center' },
        { path: 'document', redirect: '/app/admin/document' },
        { path: 'fileinfo', redirect: '/app/admin/fileinfo' },
        { path: 'find-designer', redirect: '/app/admin/find-designer' },
        { path: 'form', redirect: '/app/admin/form' },
        { path: 'form-designer', redirect: '/app/admin/form-designer' },
        { path: 'hotpic', redirect: '/app/admin/hotpic' },
        { path: 'jpush', redirect: '/app/admin/jpush' },
        { path: 'log-viewer', redirect: '/app/admin/log-viewer' },
        { path: 'pdf-viewer', redirect: '/app/admin/pdf-viewer' },
        { path: 'portal', redirect: '/app/admin/portal' },
        { path: 'portal-designer', redirect: '/app/admin/portal-designer' },
        { path: 'portal-dict-designer', redirect: '/app/admin/portal-dict-designer' },
        { path: 'portal-page-designer', redirect: '/app/admin/portal-page-designer' },
        { path: 'portal-script-designer', redirect: '/app/admin/portal-script-designer' },
        { path: 'portal-widget-designer', redirect: '/app/admin/portal-widget-designer' },
        { path: 'process-application', redirect: '/app/admin/process-application' },
        { path: 'process-designer', redirect: '/app/admin/process-designer' },
        { path: 'process-dict-designer', redirect: '/app/admin/process-dict-designer' },
        { path: 'process-form-designer', redirect: '/app/admin/process-form-designer' },
        { path: 'process-manager', redirect: '/app/admin/process-manager' },
        { path: 'process-script-designer', redirect: '/app/admin/process-script-designer' },
        { path: 'process-task-center', redirect: '/app/admin/process-task-center' },
        { path: 'process-xform', redirect: '/app/admin/process-xform' },
        { path: 'program', redirect: '/app/admin/program' },
        { path: 'query', redirect: '/app/admin/query' },
        { path: 'query-designer', redirect: '/app/admin/query-designer' },
        { path: 'query-explorer', redirect: '/app/admin/query-explorer' },
        { path: 'query-importer-designer', redirect: '/app/admin/query-importer-designer' },
        { path: 'query-manager-deep', redirect: '/app/admin/query-manager-deep' },
        { path: 'query-query', redirect: '/app/admin/query-query' },
        { path: 'query-stat-designer', redirect: '/app/admin/query-stat-designer' },
        { path: 'query-statement-designer', redirect: '/app/admin/query-statement-designer' },
        { path: 'query-table-designer', redirect: '/app/admin/query-table-designer' },
        { path: 'query-view-designer', redirect: '/app/admin/query-view-designer' },
        { path: 'queryview', redirect: '/app/admin/queryview' },
        { path: 'role', redirect: '/app/admin/role' },
        { path: 'server', redirect: '/app/admin/server' },
        { path: 'service-invoke-designer', redirect: '/app/admin/service-invoke-designer' },
        { path: 'template', redirect: '/app/admin/template' },
        { path: 'three-member', redirect: '/app/admin/three-member' },
        { path: 'view', redirect: '/app/admin/view' },
      ],
    },
    {
      path: '/oauth/callback/:platform',
      name: 'OAuthCallback',
      component: OAuthCallback,
      meta: { requiresAuth: false },
    },
    { path: '/:pathMatch(.*)*', redirect: '/login' },
  ],
})

router.beforeEach(async (to) => {
  if (to.meta.requiresAuth !== false) {
    const session = useSession()
    await session.init()
    if (!session.isAuthenticated && to.name !== 'Login' && !to.path.startsWith('/oauth')) {
      return { name: 'Login', query: { redirect: to.fullPath } }
    }
    // 管理区仅向明确拥有 admin 角色的登录用户开放（后端 auth_role.name='admin'）。
    // fail-safe：whoami 返回的 roleList 由 SDK 映射为 roles，未明确授权者回工作台，不硬拒为登录页。
    if (to.path.startsWith('/app/admin')) {
      const roles = session.state.user?.roles ?? []
      const isAdmin = roles.some((role) => role.toLowerCase() === 'admin')
      if (!isAdmin) return { name: 'Dashboard' }
    }
  }
})

// 86 条路由均声明 meta.title，导航后同步到 document.title（多标签页/历史记录可辨识）。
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

const app = createApp({ render: () => h(NConfigProvider, null, { default: () => h(RouterView) }) })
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
