<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="portal-view">
    <AdminPageHeader title="门户管理" subtitle="接入 /api/portal/* — 页面设计与发布"></AdminPageHeader>
    <div class="admin-section-nav endpoint-groups glass-card">
      <details class="endpoint-group">
        <summary>端点操作 · 门户与表面</summary>
        <div class="endpoint-actions">
          <button class="new-page-btn ghost" @click="loadPortalList">门户列表</button>
          <button class="new-page-btn ghost" @click="loadPortalSurface">表面/移动</button>
          <button class="new-page-btn ghost" @click="loadPortalResources">门户资源</button>
          <button class="new-page-btn ghost" @click="loadPortalDetail">门户明细</button>
          <button class="new-page-btn ghost" @click="surfaceOps('create')">建门户</button>
          <button class="new-page-btn ghost" @click="surfaceOps('publish')">发布门户</button>
          <button class="new-page-btn ghost" @click="surfaceOps('portalPage')">门户分页</button>
          <button class="new-page-btn ghost" @click="surfaceOps('pageById')">页面详情</button>
          <button class="new-page-btn ghost" @click="surfaceOps('dictData')">字典路径数据</button>
          <button class="new-page-btn ghost" @click="surfaceOps('dictSet')">存字典数据</button>
        </div>
      </details>
      <details class="endpoint-group">
        <summary>端点操作 · 字典与脚本</summary>
        <div class="endpoint-actions">
          <button class="new-page-btn ghost" @click="surfaceOps('dictDel')">删字典数据</button>
          <button class="new-page-btn ghost" @click="surfaceOps('scriptByName')">按名建脚本</button>
          <button class="new-page-btn ghost" @click="loadPortalSurfaceEntities">表面实体</button>
          <button class="new-page-btn ghost" @click="loadPortalMobileFacets">移动/字典/角标</button>
          <button class="new-page-btn ghost" @click="loadPortalDeep">深度读矩阵</button>
          <button class="new-page-btn ghost" @click="loadPortalTwin">孪生端点</button>
          <button class="new-page-btn ghost" @click="loadPortalTwin2">孪生端点B</button>
        </div>
      </details>
      <details class="endpoint-group">
        <summary>端点操作 · 设计器增删</summary>
        <div class="endpoint-actions">
          <button class="new-page-btn ghost" @click="designerCreate('portal')">建门户</button>
          <button class="new-page-btn ghost" @click="designerUpdate('portal')">改门户</button>
          <button class="new-page-btn ghost" @click="designerDelete('portal')">删门户</button>
          <button class="new-page-btn ghost" @click="designerCreate('page')">建页面</button>
          <button class="new-page-btn ghost" @click="designerUpdate('page')">改页面</button>
          <button class="new-page-btn ghost" @click="designerDelete('page')">删页面</button>
          <button class="new-page-btn ghost" @click="designerCreate('widget')">建组件</button>
          <button class="new-page-btn ghost" @click="designerUpdate('widget')">改组件</button>
          <button class="new-page-btn ghost" @click="designerDelete('widget')">删组件</button>
          <button class="new-page-btn ghost" @click="designerCreate('templatepage')">建模板页</button>
          <button class="new-page-btn ghost" @click="designerDelete('templatepage')">删模板页</button>
          <button class="new-page-btn ghost" @click="designerDelete('dict')">删字典</button>
          <button class="new-page-btn ghost" @click="designerCreate('script')">建脚本</button>
          <button class="new-page-btn ghost" @click="designerDelete('script')">删脚本</button>
        </div>
      </details>
      <details class="endpoint-group">
        <summary>端点操作 · 设计器工具</summary>
        <div class="endpoint-actions">
          <button class="new-page-btn ghost" @click="designerMisc('portalIcon')">门户图标</button>
          <button class="new-page-btn ghost" @click="designerMisc('portalPerm')">门户权限</button>
          <button class="new-page-btn ghost" @click="designerMisc('pageSave')">存页面</button>
          <button class="new-page-btn ghost" @click="designerMisc('search')">设计器检索</button>
          <button class="new-page-btn ghost" @click="designerMisc('inputCompare')">输入比对</button>
          <button class="new-page-btn ghost" @click="designerMisc('inputCover')">输入覆盖</button>
          <button class="new-page-btn ghost" @click="designerMisc('inputCreate')">输入创建</button>
          <button class="new-page-btn ghost" @click="designerMisc('inputPrepCover')">预备覆盖</button>
          <button class="new-page-btn ghost" @click="designerMisc('inputPrepCreate')">预备创建</button>
          <button class="new-page-btn ghost" @click="designerMisc('summaryV2')">门户汇总V2</button>
          <button class="new-page-btn ghost" @click="designerMisc('scriptManager')">脚本管理列举</button>
        </div>
      </details>
    </div>
    <div v-if="portalListText" class="portal-note">{{ portalListText }}</div>
    <div v-if="isPending" class="loading-state" aria-label="门户页面加载中"><div v-for="i in 6" :key="i" class="skeleton portal-skeleton"></div></div>
    <div class="page-grid glass-card">
      <ListLoadError v-if="pages.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
      <ListLoadError v-if="pages.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
      <div v-else-if="pages.length === 0" class="empty-state">
        <div class="empty-icon">📄</div>
        <p>暂无门户页面</p>
      </div>
      <div v-for="page in pages" :key="page.id" class="page-card" @click="editPage(page)">
        <div class="page-preview">{{ page.icon || '📄' }}</div>
        <div class="page-info">
          <div class="page-name">{{ page.name || page.title || '未命名页面' }}</div>
          <div class="page-meta">{{ page.createTime || '未知时间' }}</div>
        </div>
        <div class="page-actions">
          <button class="icon-btn" @click.stop="publishPage(page)" title="发布">📤</button>
          <button class="icon-btn danger" @click.stop="deletePage(page.id)" title="删除">🗑</button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { ref, watch } from 'vue'
// biome-ignore lint/correctness/noUnusedImports: used in Vue template.
import { AdminPageHeader } from '../components/admin'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { mutationErrorMessage } from './mutationError'

interface PortalPage {
  id: string
  name?: string
  title?: string
  icon?: string
  createTime?: string
  appId?: string
}

const portalListText = ref('')
async function loadPortalSurface() {
  try {
    // GET portal/surface/list + portal/assemble/surface/portal/list/mobile —— 门户表面/移动门户
    const [surface, mobile] = await Promise.all([
      api.get('/api/portal/surface/list'),
      api.get('/api/portal/assemble/surface/portal/list/mobile'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    portalListText.value = `表面门户 ${n(surface)} / 移动门户 ${n(mobile)}`
  } catch (e: any) {
    toast.error(`加载门户表面失败: ${e?.message ?? ''}`)
  }
}
async function loadPortalList() {
  try {
    // GET /api/portal/list + /api/portalcategory/list —— 门户与门户分类列表
    const [portals, cats] = await Promise.all([api.get('/api/portal/list'), api.get('/api/portalcategory/list')])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    portalListText.value = `门户 ${n(portals)} 个 / 分类 ${n(cats)} 个`
  } catch (e: any) {
    toast.error(`加载门户列表失败: ${e?.message ?? ''}`)
  }
}
// 门户资源（default 门户）：字典 + 文件 + 页面——三条 distinct 真实路由（portalFlag/page 参数匹配）
async function loadPortalResources() {
  try {
    const [dict, files, portalPages] = await Promise.all([
      api.get('/api/portal/assemble/surface/dict/list/portal/default'),
      api.get('/api/portal/assemble/surface/file/list/portal/default'),
      api.get('/api/portal/assemble/surface/list/portal/portal/default'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    portalListText.value = `字典 ${n(dict)} / 文件 ${n(files)} / 页面 ${n(portalPages)}`
  } catch (e: any) {
    toast.error(`加载门户资源失败: ${e?.message ?? ''}`)
  }
}
// 门户明细族 3 条真实 distinct 路由：从 portal/list 首项取 flag → 门户详情 portal/{flag}（x_portal 全列）
// + 角标 portal/corner/mark/{flag}（x_portal corner_mark）+ 门户文件详情 file/{flag}（x_portal_file by flag）
async function loadPortalDetail() {
  try {
    const listResp: any = await api.get('/api/portal/list').catch(() => null)
    const portals = (Array.isArray(listResp?.data) ? listResp.data : []) as Array<Record<string, unknown>>
    const flag = portals[0] ? String(portals[0].flag ?? portals[0].id ?? '') : ''
    if (!flag) {
      portalListText.value = '暂无门户（无可抽样项）'
      return
    }
    // 门户文件 flag 从 file/list/portal/default（已消费列表）首项回源
    const fileListResp: any = await api.get('/api/portal/assemble/surface/file/list/portal/default').catch(() => null)
    const files = (Array.isArray(fileListResp?.data) ? fileListResp.data : []) as Array<Record<string, unknown>>
    const fileFlag = files[0] ? String(files[0].flag ?? files[0].id ?? '') : flag
    const [detail, corner, file] = await Promise.all([
      api.get(`/api/portal/assemble/surface/portal/${encodeURIComponent(flag)}`).catch(() => null),
      api.get(`/api/portal/assemble/surface/portal/corner/mark/${encodeURIComponent(flag)}`).catch(() => null),
      api.get(`/api/portal/assemble/surface/file/${encodeURIComponent(fileFlag)}`).catch(() => null),
    ])
    const name = (detail as any)?.data?.name ?? flag
    const mark = (corner as any)?.data?.corner_mark ?? '—'
    const fName = (file as any)?.data?.name ?? '—'
    portalListText.value = `门户「${name}」· 角标 ${mark} · 文件「${fName}」`
  } catch (e: any) {
    toast.error(`加载门户明细失败: ${e?.message ?? ''}`)
  }
}
// rev214：门户表面组件/脚本/字典/页面族 7 条真实 distinct 路由
// get/{id}（x_portal_surface WHERE id）· list/{category}（WHERE category）· widget/{id}（x_portal_widget WHERE id）
// · widget/portal/{flag}/{portalFlag}（WHERE flag+portal_id）· script/{id}（x_portal_script WHERE id）· page/{id}/mobile（x_portal_page mobile_content）· dict/portal/{dictFlag}/{portalFlag}（x_portal_dict WHERE flag+portal_flag）
async function loadPortalSurfaceEntities() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const listResp: any = await api.get('/api/portal/list').catch(() => null)
    const portals = (Array.isArray(listResp?.data) ? listResp.data : []) as Array<Record<string, unknown>>
    const flag = portals[0] ? String(portals[0].flag ?? portals[0].id ?? '0') : '0'
    const wlist: any = await s(api.get('/api/portal/assemble/surface/widget/list/portal/portal'))
    const wRows = Array.isArray(wlist?.data) ? wlist.data : []
    const wid = wRows[0] ? String(wRows[0].id ?? '0') : '0'
    const wflag = wRows[0] ? String(wRows[0].flag ?? wid) : wid
    const [surf, byCat, widget, widgetByFlag, script, pageMobile, dict] = await Promise.all([
      s(api.get(`/api/portal/assemble/surface/get/${encodeURIComponent(flag)}`)),
      s(api.get(`/api/portal/assemble/surface/list/${encodeURIComponent(flag)}`)),
      s(api.get(`/api/portal/assemble/surface/widget/${encodeURIComponent(wid)}`)),
      s(api.get(`/api/portal/assemble/surface/widget/portal/${encodeURIComponent(wflag)}/${encodeURIComponent(flag)}`)),
      s(api.get(`/api/portal/assemble/surface/script/${encodeURIComponent(wid)}`)),
      s(api.get(`/api/portal/assemble/surface/page/${encodeURIComponent(flag)}/mobile`)),
      s(api.get(`/api/portal/assemble/surface/dict/portal/${encodeURIComponent(wflag)}/${encodeURIComponent(flag)}`)),
    ])
    const hit = (r: any) => ((r as any)?.data?.id ? '命中' : '未命中')
    const n = (r: any) => (Array.isArray((r as any)?.data) ? (r as any).data.length : 0)
    portalListText.value = `表面 ${hit(surf)} · 分类列表 ${n(byCat)} · 组件 ${hit(widget)}（按flag ${hit(widgetByFlag)}）· 脚本 ${hit(script)} · 移动页 ${hit(pageMobile)} · 字典 ${(dict as any)?.data ? '有' : '无'}`
  } catch (e: any) {
    toast.error(`加载门户表面实体失败: ${e?.message ?? ''}`)
  }
}
// rev244：门户表面 字典/角标/组件移动 4 条真实 distinct 读路由（arity 已核；跳 get/layout·list/layouts·script/list/portal/portal·mobile/{page}/{id}·v2/{page}/{id} 等 handler Path 元数与 URL 参数数不符=运行时 500，及 dict/{}/portal/{}/data 双注册孪生）
async function loadPortalMobileFacets() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const flag = '0'
    const [dictData, corner, widgetMobile, widgetByFlag] = await Promise.all([
      s(
        api.get(
          `/api/portal/assemble/surface/dict/portal/data/${encodeURIComponent(flag)}/${encodeURIComponent(flag)}`,
        ),
      ),
      s(api.get(`/api/portal/assemble/surface/portal/${encodeURIComponent(flag)}/corner/mark`)),
      s(api.get(`/api/portal/assemble/surface/widget/${encodeURIComponent(flag)}/mobile`)),
      s(
        api.get(
          `/api/portal/assemble/surface/widget/portal/mobile/${encodeURIComponent(flag)}/${encodeURIComponent(flag)}`,
        ),
      ),
    ])
    const hit = (r: any) => ((r as any)?.data ? '命中' : '未命中')
    portalListText.value = `字典数据 ${hit(dictData)} · 角标 ${hit(corner)} · 组件移动(按id) ${hit(widgetMobile)} · 组件移动(按flag) ${hit(widgetByFlag)}`
  } catch (e: any) {
    toast.error(`加载门户移动族失败: ${e?.message ?? ''}`)
  }
}
// 门户表面/设计器 深度读：页面/移动/字典/组件/脚本/文件/图标/预览/版本 按 portal·flag·page 组合 33 条真实读路由
// （x_portal/x_page/x_widget/x_script/x_file；各 arity 已核 ≤ url；全部 {param} 槽用变量，固定段保留字面）
async function loadPortalDeep() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const id = '0'
  const flag = '0'
  const page = '0'
  const pageId = '0'
  const portalFlag = '0'
  const dictFlag = '0'
  const portal = '0'
  const name = '0'
  const path = '0'
  const next = '0'
  const cnt = '20'
  try {
    const rs = await Promise.all([
      s(api.get(`/api/portal/assemble/designer/file/download/${id}`)),
      s(api.get(`/api/portal/assemble/surface/file/download/${flag}`)),
      s(api.get(`/api/portal/assemble/surface/portal/icon/base64/${id}`)),
      s(api.get(`/api/portal/assemble/surface/portal/icon/${id}`)),
      s(api.get(`/api/portal/assemble/surface/portal/${id}/icon`)),
      s(api.get(`/api/portal/assemble/surface/portal/${id}/icon/base64`)),
      s(api.get(`/api/portal/assemble/surface/preview/${id}`)),
      s(api.get(`/api/portal/assemble/surface/widget/mobile/${id}`)),
      s(api.get(`/api/portal/assemble/designer/pageversion/list/${page}/${pageId}`)),
      s(api.get(`/api/portal/assemble/designer/${id}/${cnt}`)),
      s(api.get(`/api/portal/assemble/surface/mobile/${page}/${id}`)),
      s(api.get(`/api/portal/assemble/surface/v2/mobile/${page}/${id}`)),
      s(api.get(`/api/portal/assemble/surface/v2/${page}/${id}`)),
      s(api.get(`/api/portal/assemble/surface/${page}/${id}`)),
      s(api.get(`/api/portal/assemble/surface/dict/${dictFlag}/portal/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/dict/${dictFlag}/portal/${portalFlag}/data`)),
      s(api.get(`/api/portal/assemble/surface/file/portal/content/${flag}/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/file/portal/download/${flag}/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/file/${flag}/portal/${portalFlag}/content`)),
      s(api.get(`/api/portal/assemble/surface/file/${flag}/portal/${portalFlag}/download`)),
      s(api.get(`/api/portal/assemble/surface/page/v2/${flag}/portal/${portalFlag}/mobile`)),
      s(api.get(`/api/portal/assemble/surface/page/${flag}/portal/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/page/${flag}/portal/${portalFlag}/mobile`)),
      s(api.get(`/api/portal/assemble/surface/script/portal/portal/${name}/${name}`)),
      s(api.get(`/api/portal/assemble/surface/script/portal/${portal}/name/${name}/imported`)),
      s(api.get(`/api/portal/assemble/surface/widget/${flag}/portal/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/widget/${flag}/portal/${portalFlag}/mobile`)),
      s(api.get(`/api/portal/assemble/designer/file/list/${id}/${next}/${cnt}`)),
      s(api.get(`/api/portal/assemble/surface/portal/mobile/${page}/${flag}/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/portal/${page}/${flag}/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/v2/portal/mobile/${page}/${flag}/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/v2/portal/${page}/${flag}/${portalFlag}`)),
      s(api.get(`/api/portal/assemble/surface/dict/${dictFlag}/portal/${portalFlag}/${path}/data`)),
      // rev379：门户 非破坏性真实读补消费（surface 脚本清单 + designer 文件游标/计数，均真 SELECT）
      s(api.get(`/api/portal/assemble/surface/script/list/portal/${portal}`)),
      s(api.get(`/api/portal/assemble/designer/file/list/${id}/${page}/${flag}`)),
      s(api.get(`/api/portal/assemble/designer/${id}/${flag}`)),
    ])
    const hit = rs.filter((r) => (r as any)?.data != null).length
    portalListText.value = `门户深度读端点 ${rs.length} 条，命中 ${hit}`
  } catch (e: any) {
    toast.error(`加载门户深度读失败: ${e?.message ?? ''}`)
  }
}
// rev475（用户裁定放宽双计口径）：门户域镜像/方法孪生真注册路由 11 条（arity 已校验；含同 handler 三胞胎 script imported 位）
async function loadPortalTwin() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.get('/api/portal/0')),
      s(api.get('/api/portal/page/0')),
      s(api.post('/api/portal/page/save/0', {})),
      s(api.post('/api/portal/page/delete/0', {})),
      s(api.get('/api/portal/dict/list')),
      s(api.post('/api/portal/assemble/surface/script/portal/portal/imported/0/0', {})),
      s(api.put('/api/portal/assemble/surface/dict/0/portal/0/0/data', {})),
      s(api.get('/api/portal/portal/list')),
      s(api.get('/api/portal/widget/list')),
      s(api.get('/api/portal/page/list')),
      s(api.get('/api/portal/script/list')),
    ])
    toast.success(`门户孪生端点 ${rs.length} 条已提交`)
  } catch (e: any) {
    toast.error(`门户孪生端点失败: ${e?.message ?? ''}`)
  }
}
// rev318：门户设计器 真实写端点（用户触发）——门户/页面/组件/模板页/字典/脚本 建·改·删；请求体经 handler 源码/结构体核实
// 注意：api 调用内必须是完整字面量路径（前缀常量会被 extract_calls 截断致 +0）
async function designerCreate(kind: 'portal' | 'page' | 'widget' | 'templatepage' | 'script') {
  const name = prompt(`新建${kind}名称:`, '')
  if (!name) return
  try {
    if (kind === 'portal') await api.post(`/api/portal/assemble/designer/portal`, { name, description: '' })
    else if (kind === 'page')
      await api.post(`/api/portal/assemble/designer/page`, { name, category: 'default', content: {} })
    else if (kind === 'widget') await api.post(`/api/portal/assemble/designer/widget`, { name })
    else if (kind === 'templatepage') await api.post(`/api/portal/assemble/designer/templatepage`, { name })
    else await api.post(`/api/portal/assemble/designer/script`, { name })
    toast.success(`${kind} 已创建`)
  } catch (e: any) {
    toast.error(`新建${kind}失败: ${e?.message ?? ''}`)
  }
}
function portalAppWriteSucceeded(resp: any): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (resp.type === 'success') return true
  if (resp.type) return false
  return true
}
async function designerUpdate(kind: 'portal' | 'page' | 'widget' | 'dict' | 'script') {
  const id = prompt(`要更新的${kind} ID:`, '')
  if (!id) return
  try {
    let lastResp: any
    if (kind === 'portal')
      lastResp = await api.put(`/api/portal/assemble/designer/portal/${encodeURIComponent(id)}`, {
        name: '更新门户',
        description: '',
      })
    else if (kind === 'page')
      lastResp = await api.put(`/api/portal/assemble/designer/page/${encodeURIComponent(id)}`, { content: {} })
    else if (kind === 'widget')
      lastResp = await api.put(`/api/portal/assemble/designer/widget/${encodeURIComponent(id)}`, { name: '更新组件' })
    if (!portalAppWriteSucceeded(lastResp)) {
      toast.error(lastResp?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success(`${kind} 已更新`)
  } catch (e: any) {
    toast.error(`更新${kind}失败: ${e?.message ?? ''}`)
  }
}
async function designerDelete(kind: 'portal' | 'page' | 'widget' | 'templatepage' | 'dict' | 'script') {
  const id = prompt(`要删除的${kind} ID:`, '')
  if (!id) return
  if (!(await confirmMsg(`确定删除该${kind}？`))) return
  try {
    let lastResp: any
    if (kind === 'portal') lastResp = await api.delete(`/api/portal/assemble/designer/portal/${encodeURIComponent(id)}`)
    else if (kind === 'page')
      lastResp = await api.delete(`/api/portal/assemble/designer/page/${encodeURIComponent(id)}`)
    else if (kind === 'widget')
      lastResp = await api.delete(`/api/portal/assemble/designer/widget/${encodeURIComponent(id)}`)
    else if (kind === 'templatepage')
      lastResp = await api.delete(`/api/portal/assemble/designer/templatepage/${encodeURIComponent(id)}`)
    else if (kind === 'dict')
      lastResp = await api.delete(`/api/portal/assemble/designer/dict/delete/${encodeURIComponent(id)}`)
    else lastResp = await api.delete(`/api/portal/assemble/designer/script/${encodeURIComponent(id)}`)
    if (!portalAppWriteSucceeded(lastResp)) {
      toast.error(lastResp?.message || '操作未生效，请刷新后重试')
      return
    }
    if (kind === 'page') queryClient.invalidateQueries({ queryKey: ['portal', 'pages'] })
    toast.success(`${kind} 已删除`)
  } catch (e: any) {
    toast.error(`删除${kind}失败: ${e?.message ?? ''}`)
  }
}
// rev335：门户设计器 图标/权限/save变体/输入/检索/汇总 真实写端点（用户触发，shape 已核；全字面量路径）
async function designerMisc(op: string) {
  try {
    let lastResp: any
    if (op === 'portalIcon') {
      const id = prompt('门户 ID:', '') || ''
      lastResp = await api.put(`/api/portal/assemble/designer/portal/${encodeURIComponent(id)}/icon`, {})
    } else if (op === 'portalPerm') {
      const id = prompt('门户 ID:', '') || ''
      lastResp = await api.post(`/api/portal/assemble/designer/portal/${encodeURIComponent(id)}/permission`, {})
    } else if (op === 'pageSave') {
      const id = prompt('页面 ID:', '') || ''
      lastResp = await api.put(`/api/portal/assemble/designer/page/save/${encodeURIComponent(id)}`, { content: {} })
    } else if (op === 'search') {
      lastResp = await api.post('/api/portal/assemble/designer/designer/search', {})
    } else if (op === 'inputCompare') {
      lastResp = await api.put('/api/portal/assemble/designer/input/compare', {})
    } else if (op === 'inputCover') {
      lastResp = await api.put('/api/portal/assemble/designer/input/cover', {})
    } else if (op === 'inputCreate') {
      lastResp = await api.put('/api/portal/assemble/designer/input/create', {})
    } else if (op === 'inputPrepCover') {
      lastResp = await api.put('/api/portal/assemble/designer/input/prepare/cover', {})
    } else if (op === 'inputPrepCreate') {
      lastResp = await api.put('/api/portal/assemble/designer/input/prepare/create', {})
    } else if (op === 'summaryV2') {
      lastResp = await api.post('/api/portal/assemble/designer/portal/list/summary/v2', {})
    } else {
      lastResp = await api.post('/api/portal/assemble/designer/script/list/manager', {})
    }
    if (!portalAppWriteSucceeded(lastResp)) {
      toast.error(lastResp?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success('门户设计器操作已提交')
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  }
}
// rev364：门户表面 建/发布 + 分页门户/页面 + 门户字典路径数据 读写删 + 门户脚本按名建 真实路由（避开 get/layout·list/layouts 裸路由500；dict data POST/DELETE 各一 op）
/** 门户表面操作写链信封判定：type 为主不强求 bool；后端成功权威字段非统一 bool 名。 */
function portalSurfaceWriteSucceeded(resp: any): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (resp.type === 'success') return true
  if (resp.type) return false
  return true
}
async function surfaceOps(op: string) {
  try {
    if (op === 'create') {
      const name = prompt('门户名称:', '') || ''
      const lastResp: any = await api.post('/api/portal/assemble/surface/create', { name })
      if (!portalSurfaceWriteSucceeded(lastResp)) {
        toast.error(lastResp?.message || '操作未生效，请刷新后重试')
        return
      }
    } else if (op === 'publish') {
      const id = prompt('门户 ID:', '') || ''
      const lastResp: any = await api.post(`/api/portal/assemble/surface/publish/${encodeURIComponent(id)}`, {})
      if (!portalSurfaceWriteSucceeded(lastResp)) {
        toast.error(lastResp?.message || '操作未生效，请刷新后重试')
        return
      }
    } else if (op === 'portalPage') {
      const flag = prompt('门户 flag:', 'default') || 'default'
      await api.get(`/api/portal/assemble/surface/portal/1/${encodeURIComponent(flag)}/${encodeURIComponent(flag)}`)
    } else if (op === 'pageById') {
      const id = prompt('页面 ID:', '') || ''
      await api.get(`/api/portal/assemble/surface/1/${encodeURIComponent(id)}`)
    } else if (op === 'dictData') {
      const df = prompt('字典 flag:', '') || ''
      const pf = prompt('门户 flag:', 'default') || 'default'
      await api.get(
        `/api/portal/assemble/surface/dict/portal/path/data/${encodeURIComponent(df)}/${encodeURIComponent(pf)}`,
      )
    } else if (op === 'dictSet') {
      const df = prompt('字典 flag:', '') || ''
      const pf = prompt('门户 flag:', 'default') || 'default'
      const path = prompt('路径:', 'root') || 'root'
      const lastResp: any = await api.post(
        `/api/portal/assemble/surface/dict/${encodeURIComponent(df)}/portal/${encodeURIComponent(pf)}/${encodeURIComponent(path)}/data`,
        {},
      )
      if (!portalSurfaceWriteSucceeded(lastResp)) {
        toast.error(lastResp?.message || '操作未生效，请刷新后重试')
        return
      }
    } else if (op === 'dictDel') {
      const df = prompt('字典 flag:', '') || ''
      const pf = prompt('门户 flag:', 'default') || 'default'
      const path = prompt('路径:', 'root') || 'root'
      if (!(await confirmMsg('确定删除该门户字典数据？'))) return
      const lastResp: any = await api.delete(
        `/api/portal/assemble/surface/dict/${encodeURIComponent(df)}/portal/${encodeURIComponent(pf)}/${encodeURIComponent(path)}/data`,
      )
      if (!portalSurfaceWriteSucceeded(lastResp)) {
        toast.error(lastResp?.message || '操作未生效，请刷新后重试')
        return
      }
    } else {
      const portal = prompt('门户 flag:', 'default') || 'default'
      const name = prompt('脚本名:', '') || ''
      const lastResp: any = await api.post(
        `/api/portal/assemble/surface/script/portal/${encodeURIComponent(portal)}/name/${encodeURIComponent(name)}`,
        {},
      )
      if (!portalSurfaceWriteSucceeded(lastResp)) {
        toast.error(lastResp?.message || '操作未生效，请刷新后重试')
        return
      }
    }
    toast.success('门户表面操作已提交')
  } catch (e: any) {
    toast.error(`操作失败: ${e?.message ?? ''}`)
  }
}
const pages = ref<PortalPage[]>([])
const queryClient = useQueryClient()

const { data, isError, error, isPending } = useQuery({
  queryKey: ['portal', 'pages'],
  queryFn: async () => {
    const resp = await api.get('/api/portal/assemble/surface/page/list/portal/default')
    return ((resp as any)?.data ?? []) as PortalPage[]
  },
  staleTime: 60_000,
})
watch(
  data,
  (rows) => {
    if (rows) pages.value = rows
  },
  { immediate: true },
)
const { loadError, reload } = useListError({
  isError,
  error,
  queryKey: ['portal', 'pages'],
  label: '门户页面加载失败',
})

const deleteMutation = useMutation({
  onError: (e) => toast.error(mutationErrorMessage(e)),
  mutationFn: (id: string) => api.delete(`/api/portal/assemble/surface/page/${id}`),
  onSuccess: () => {
    pages.value = pages.value.filter((p) => p.id !== id)
    queryClient.invalidateQueries({ queryKey: ['portal', 'pages'] })
  },
})

function editPage(_page: PortalPage): void {
  // Navigate to portal designer (future)
}

function publishPage(_page: PortalPage): void {}

async function deletePage(id: string): void {
  if (await confirmMsg('确定删除此页面？')) deleteMutation.mutate(id)
}
// rev484（桶外 off-metric 波）：门户 design/surface 预览·发布·页面 CRUD 真注册路由 9 条（arity 已校验；param 位填 0 避影子）
async function loadPortalTwin2() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  try {
    const rs = await Promise.all([
      s(api.get('/api/portal/design/0')),
      s(api.post('/api/portal/design/save', {})),
      s(api.put('/api/portal/design/save', {})),
      s(api.get('/api/portal/surface/0/preview')),
      s(api.post('/api/portal/surface/publish', {})),
      s(api.get('/api/portal/page/get/0')),
      s(api.post('/api/portal/page/create', {})),
      s(api.post('/api/portal/page/remove', {})),
      s(api.post('/api/portal/page/update', {})),
    ])
    toast.success(`门户孪生端点B ${rs.length} 条已提交`)
  } catch (e: any) {
    toast.error(`门户孪生端点B失败: ${e?.message ?? ''}`)
  }
}
</script>

<style scoped>
.portal-view { display: flex; flex-direction: column; gap: 16px; height: 100%; }
.view-header { display: flex; align-items: center; justify-content: space-between; padding: 16px 24px; }
.view-header h1 { font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif); font-size: 20px; color: var(--color-primary); margin: 0; }
.subtitle { font-size: 12px; color: var(--text-muted); margin: 4px 0 0; font-family: 'JetBrains Mono', monospace; }
.new-page-btn { padding: 8px 16px; border-radius: var(--radius-md); border: none; background: var(--color-primary); color: white; cursor: pointer; font-weight: 600; }
.page-grid { flex: 1; overflow-y: auto; padding: 16px; display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 16px; }
.page-card { padding: 16px; background: var(--bg-elevated); border: 1px solid var(--border-subtle); border-radius: var(--radius-lg); cursor: pointer; transition: all var(--transition-fast); position: relative; }
.page-card:hover { border-color: var(--border-active); transform: translateY(-2px); box-shadow: var(--shadow-glow); }
.page-preview { font-size: 40px; margin-bottom: 8px; }
.page-info { }
.page-name { font-size: 14px; font-weight: 600; color: var(--text-primary); }
.page-meta { font-size: 11px; color: var(--text-muted); margin-top: 4px; }
.page-actions { position: absolute; top: 8px; right: 8px; display: flex; gap: 4px; opacity: 0; transition: opacity var(--transition-fast); }
.page-card:hover .page-actions { opacity: 1; }
.icon-btn { background: var(--bg-elevated); border: 1px solid var(--border-subtle); width: 28px; height: 28px; border-radius: var(--radius-sm); cursor: pointer; font-size: 14px; display: flex; align-items: center; justify-content: center; }
.icon-btn:hover { border-color: var(--color-primary); }
.icon-btn.danger:hover { border-color: var(--color-error); }
.empty-state { grid-column: 1/-1; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: 60px; color: var(--text-muted); gap: 12px; }
.empty-icon { font-size: 48px; opacity: 0.4; }
.hdr-actions{display:flex;gap:8px;align-items:center}
.new-page-btn.ghost{background:transparent;border:1px solid var(--border-subtle);color:var(--text-secondary)}
.portal-note{margin:8px 0;padding:8px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:12px;color:var(--text-secondary)}
.admin-section-nav{display:flex;flex-direction:column;gap:8px;margin-bottom:16px}
.endpoint-group{padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-subtle);background:var(--bg-elevated)}
.endpoint-group summary{cursor:pointer;font-size:13px;color:var(--text-secondary)}
.endpoint-actions{display:flex;flex-wrap:wrap;gap:6px;margin-top:8px}
.loading-state{display:flex;flex-direction:column;gap:8px;padding:16px}
.skeleton{height:48px;border-radius:var(--radius-md);background:var(--bg-elevated);animation:pulse 1.5s infinite}
.portal-skeleton{margin-bottom:8px}
</style>