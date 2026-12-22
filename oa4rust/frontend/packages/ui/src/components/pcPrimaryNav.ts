// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * PC 六域任务导航模型（唯一数据源）。
 * 一功能 = 唯一 canonical 路径 + 唯一页面组件 + 唯一菜单项 + 唯一导航数据源。
 * 日志与审计为独立一级域，唯一权威路径 /admin/log-viewer。
 * 设计器中心、论坛、IM、会议、各类设计器与部署运维已按核心 OA 定位彻底裁撤：
 * 不保留新旧两套导航模型；裁撤功能的旧 URL 直接作废，不做兼容别名。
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

/** 目标 IA 路由全集：六域任务页 + 详情 drill-down，全部为唯一权威路径。 */
export const TARGET_IA_ROUTES = [
  '/workbench/today',
  '/workbench/todo',
  '/workbench/messages',
  '/approval/todo',
  '/approval/done',
  '/approval/started',
  '/approval/start',
  '/approval/draft',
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
  '/content/search',
  '/content/collect',
  '/content/recycle',
  '/content/detail/:id',
  '/admin/settings',
  '/admin/notifications',
  '/admin/announcements',
  '/admin/process-bpmn',
  '/admin/automation-rules',
  '/admin/log-viewer',
] as const

/** 一级六域；每项只列该领域的任务页，详情 drill-down 不进菜单。 */
export const pcPrimaryNavGroups: PcNavGroup[] = [
  {
    label: '我的工作台',
    icon: 'grid',
    items: [
      { path: '/workbench/today', label: '今日', icon: 'grid' },
      { path: '/workbench/todo', label: '我的待办', icon: 'check-square' },
      { path: '/workbench/messages', label: '消息', icon: 'messages' },
    ],
  },
  {
    label: '审批与任务',
    icon: 'check-square',
    items: [
      { path: '/approval/todo', label: '待我审批', icon: 'check-square' },
      { path: '/approval/done', label: '已办', icon: 'chart' },
      { path: '/approval/started', label: '我发起的', icon: 'briefcase' },
      { path: '/approval/cc', label: '抄送我的', icon: 'messages' },
      { path: '/approval/start', label: '发起流程', icon: 'check-square' },
      { path: '/approval/draft', label: '草稿箱', icon: 'note' },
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
      { path: '/content/documents', label: '文档', icon: 'note' },
      { path: '/content/channels', label: '栏目', icon: 'forum' },
      { path: '/content/review', label: '内容审核', icon: 'check-square' },
      { path: '/content/files', label: '文件', icon: 'folder' },
      { path: '/content/search', label: '搜索', icon: 'search' },
      { path: '/content/collect', label: '我的收藏', icon: 'note' },
      { path: '/content/recycle', label: '回收站', icon: 'trash' },
    ],
  },
  {
    label: '系统管理',
    icon: 'settings',
    items: [
      { path: '/admin/settings', label: '系统设置', icon: 'settings' },
      { path: '/admin/notifications', label: '推送运维', icon: 'bell' },
      { path: '/admin/announcements', label: '公告管理', icon: 'messages' },
      { path: '/admin/automation-rules', label: '自动化规则', icon: 'clock' },
      { path: '/admin/process-bpmn', label: '流程 BPMN', icon: 'organization' },
    ],
  },
  {
    label: '日志与审计',
    icon: 'note',
    items: [
      { path: '/admin/log-viewer', label: '日志与审计', icon: 'note' },
    ],
  },
]
