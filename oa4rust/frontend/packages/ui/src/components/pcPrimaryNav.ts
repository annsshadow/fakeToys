// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R3 PC 六域任务导航模型（f3/f5 单一数据源）。
 * 仅描述「该场景该看什么」：一级六域 + 二级任务页；设计器收进受控 /studio。
 * 日志与审计从「系统管理」提升为独立一级域，仍经 /admin/logs 一层 redirect 指向权威 /admin/log-viewer。
 * 旧 adminNavGroups（六组 58 项）与旧 URL 重定向保持兼容，不在此模型内展开。
 */

export type PcNavItem = { path: string; label: string; icon: string }
export type PcNavGroup = { label: string; icon: string; items: PcNavItem[] }

export const PC_DOMAINS = [
  '我的工作台',
  '审批与任务',
  '组织与人员',
  '内容中心',
  '系统管理',
  '日志与审计',
] as const

export const STUDIO_SUBPAGES = [
  'process',
  'form',
  'query',
  'portal',
  'content',
  'config',
] as const

/** 目标 IA 路由全集：六域任务页 + 受控设计器六子页。 */
export const TARGET_IA_ROUTES = [
  '/workbench/today',
  '/workbench/todo',
  '/workbench/started',
  '/workbench/messages',
  '/approval/todo',
  '/approval/done',
  '/approval/started',
  '/approval/cc',
  '/approval/detail/:id',
  '/org/directory',
  '/org/team',
  '/org/person/:id',
  '/org/accounts',
  '/content/documents',
  '/content/channels',
  '/content/review',
  '/content/files',
  '/content/detail/:id',
  '/admin/operations',
  '/admin/settings',
  '/admin/logs',
  '/admin/notifications',
  '/admin/programs',
  '/studio/process',
  '/studio/form',
  '/studio/query',
  '/studio/portal',
  '/studio/content',
  '/studio/config',
] as const

/** 一级六域；每项只列该领域的任务页，详情 drill-down 不进菜单。 */
export const pcPrimaryNavGroups: PcNavGroup[] = [
  {
    label: '我的工作台',
    icon: 'grid',
    items: [
      { path: '/workbench/today', label: '今日', icon: 'grid' },
      { path: '/workbench/todo', label: '我的待办', icon: 'check-square' },
      { path: '/workbench/started', label: '我发起的', icon: 'briefcase' },
      { path: '/workbench/messages', label: '消息与通知', icon: 'messages' },
    ],
  },
  {
    label: '审批与任务',
    icon: 'check-square',
    items: [
      { path: '/approval/todo', label: '待我审批', icon: 'check-square' },
      { path: '/approval/done', label: '我已办理', icon: 'chart' },
      { path: '/approval/started', label: '我发起的', icon: 'briefcase' },
      { path: '/approval/cc', label: '抄送我的', icon: 'messages' },
    ],
  },
  {
    label: '组织与人员',
    icon: 'users',
    items: [
      { path: '/org/directory', label: '通讯录', icon: 'users' },
      { path: '/org/team', label: '我的团队', icon: 'organization' },
      { path: '/org/accounts', label: '账号管理', icon: 'settings' },
    ],
  },
  {
    label: '内容中心',
    icon: 'folder',
    items: [
      { path: '/content/documents', label: '我的文档', icon: 'note' },
      { path: '/content/channels', label: '栏目', icon: 'forum' },
      { path: '/content/review', label: '内容审核', icon: 'check-square' },
      { path: '/content/files', label: '文件', icon: 'folder' },
    ],
  },
  {
    label: '系统管理',
    icon: 'settings',
    items: [
      { path: '/admin/operations', label: '运行概览', icon: 'chart' },
      { path: '/admin/settings', label: '系统设置', icon: 'settings' },
      { path: '/admin/notifications', label: '通知与推送', icon: 'bell' },
      { path: '/admin/programs', label: '程序与部署', icon: 'briefcase' },
    ],
  },
  {
    label: '日志与审计',
    icon: 'note',
    items: [
      { path: '/admin/logs', label: '日志与审计', icon: 'note' },
    ],
  },
]

/** 受控设计器中心：独立于一级六域，仅授权用户可见。 */
export const studioNav = {
  label: '设计器中心',
  path: '/studio',
  controlled: true,
  children: STUDIO_SUBPAGES.map((key) => ({
    key,
    path: `/studio/${key}`,
    label: {
      process: '流程设计',
      form: '表单设计',
      query: '查询设计',
      portal: '门户设计',
      content: '内容设计',
      config: '配置设计',
    }[key],
  })),
}
