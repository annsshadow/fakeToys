// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R15 P4-03 内容审核契约：/content/review 从 redirect 空壳改为领域专属审核视图。
 * 待审列表（标题/栏目/提交人/时间）+审核动作区（通过/退回）+查看内容，列表上下文闭环。
 * 防回归：R6-F1 死控件、R11-F1 位置拆分、R2-F1 未注册端点、R14-F1 跨函数宽松匹配。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentReviewView.vue')
const MAIN_TS = readFileSync(resolve(VDIR, '../main.ts'), 'utf8')
const FACADE = resolve(VDIR, '../../../../packages/apis/src/domainFacades.ts')
const has = () => existsSync(VIEW)
const src = () => (has() ? readFileSync(VIEW, 'utf8') : '')

const calls: Array<{ verb: string; path: string }> = []
const putBodies: unknown[] = []
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => { calls.push({ verb: 'get', path }); return Promise.resolve({ data: {} }) },
    post: (path: string) => { calls.push({ verb: 'post', path }); return Promise.resolve({ data: {} }) },
    put: (path: string, body?: unknown) => { calls.push({ verb: 'put', path }); putBodies.push(body); return Promise.resolve({ data: {} }) },
    delete: (path: string) => { calls.push({ verb: 'delete', path }); return Promise.resolve({ data: {} }) },
  },
}))
beforeEach(() => { calls.length = 0; putBodies.length = 0 })

describe('R15 P4-03 内容审核：待审列表 + 审核动作区一页一职责', () => {
  it('视图存在：待审列表四字段+审核动作区+查看内容入口一页一职责，空态 role=alert 不造假', () => {
    expect(has(), '领域专属内容审核视图必须存在').toBe(true)
    const text = src()
    expect(normSrc(text)).toContain(normSrc('data-testid="content-review-view"'))
    expect(text, '待审列表区块').toContain(normSrc('data-testid="content-review-list"'))
    expect(text, '审核动作区').toContain(normSrc('data-testid="content-review-actions"'))
    expect(text, '查看内容入口').toMatch(/\/content\/detail\//)
    expect(text, '标题字段').toMatch(/row\.title/)
    expect(text, '栏目真列字段').toMatch(/row\.category_id/)
    expect(text, '提交人真列字段').toMatch(/row\.creator/)
    expect(text, '时间真列字段').toMatch(/row\.create_time/)
    expect(text, '空态 role=alert').toMatch(/role="alert"/)
    expect(text, '无造假占位').toMatch(/暂无|—/)
  })

  it('数据走门面：listForReview/listDocuments + review，视图无 api 字面端点', () => {
    const text = src()
    expect(text, '必须调用 ContentCenterService 门面').toMatch(/contentCenterService\.(listForReview|listDocuments)\(/)
    expect(text, '审核动作必须走门面 review').toMatch(/contentCenterService\.review\(/)
    expect(text, '不得直连 api 字面端点').not.toMatch(/api\.(get|post|put|delete)\(/)
  })

  it('审核动作真消费：通过/退回→review(id,action)→状态反馈→列表刷新，缺 id 拦截', () => {
    const s = src()
    const tpl = s.slice(s.indexOf('<template>'), s.indexOf('</template>'))
    const start = s.indexOf('async function review(')
    const end = start >= 0 ? s.indexOf('\nfunction ', start + 1) : -1
    const block = start >= 0 && end > start ? s.slice(start, end) : ''
    expect(block, 'review 处理函数未找到').not.toBe('')
    expect(block, '必须调用门面 review(id,action)').toMatch(/contentCenterService\.review\(/)
    expect(tpl, '通过按钮未绑定 doReview').toMatch(/@click="doReview\([^"]*'approve'[^"]*\)"/)
    expect(tpl, '退回按钮未绑定 doReview').toMatch(/@click="doReview\([^"]*'reject'[^"]*\)"/)
    expect(tpl, '审核动作区未消费选中项').toMatch(/selectedReviewId/)
    expect(block, '缺 id 必须被拦截').toMatch(/if \(!id\)/)
    expect(block, '成功状态必须写入 reviewMessage').toMatch(/reviewMessage\.value\s*=/)
    expect(block, '列表刷新必须 refetch').toMatch(/refetch\(/)
  })

  it('筛选/查看真消费：keyword→onSearch→appliedKeyword，selectedReviewId 由点开行写入', () => {
    const s = src()
    const tpl = s.slice(s.indexOf('<template>'), s.indexOf('</template>'))
    expect(tpl, '筛选输入未绑定 keyword').toMatch(/v-model="keyword"/)
    expect(tpl, '筛选提交未绑定 onSearch').toMatch(/@submit\.prevent="onSearch"/)
    const start = s.indexOf('const pendingReviews = computed')
    const end = start >= 0 ? s.indexOf('\nconst ', start + 1) : -1
    const block = start >= 0 && end > start ? s.slice(start, end) : ''
    expect(block, '待审列表 computed 未找到').not.toBe('')
    expect(block, '过滤必须消费 appliedKeyword').toMatch(/appliedKeyword\.value/)
    expect(s, 'onSearch 必须写入 appliedKeyword').toMatch(/function onSearch\(\)(?::\s*void)?\s*\{[^}]*appliedKeyword\.value\s*=/s)
    const selStart = s.indexOf('function selectReview(')
    const selEnd = selStart >= 0 ? s.indexOf('\nasync function ', selStart + 1) : -1
    const selBlock = selStart >= 0 && selEnd > selStart ? s.slice(selStart, selEnd) : ''
    expect(selBlock, 'selectReview 函数块未找到').not.toBe('')
    expect(selBlock, '点开行必须写入 selectedReviewId').toMatch(/selectedReviewId\.value\s*=/)
    expect(tpl, '列表行须响应点开').toMatch(/@click="selectReview\(/)
  })

  it('字段按名取值不按位置拆分：标题/栏目/提交人/时间读命名字段，无 split/parts[0]', () => {
    const s = src()
    const tpl = s.slice(s.indexOf('<template>'), s.indexOf('</template>'))
    expect(tpl, '标题未按名').toMatch(/row\.title/)
    expect(tpl, '栏目未按名').toMatch(/row\.category_id/)
    expect(tpl, '提交人未按名').toMatch(/row\.creator/)
    expect(tpl, '时间未按名').toMatch(/row\.create_time/)
    expect(s, '禁位置拆分').not.toMatch(/\.split\(|\[0\]|\[1\]|parts\[/)
  })

  it('门面 document 维度闭环：listForReview POST /document/list/document，review PUT publish/cancel，带意见走 /review 审计端点', async () => {
    const facades = await import(FACADE)
    const o = facades.contentCenterService as any
    expect(o.listForReview, 'listForReview 必须存在').toBeTruthy()
    expect(o.review, 'review 必须存在').toBeTruthy()
    const DOC_ID = 'doc-42'
    await o.listForReview()
    await o.review(DOC_ID, 'approve')
    await o.review(DOC_ID, 'reject')
    await o.review(DOC_ID, 'approve', '同意发布')
    await o.review(DOC_ID, 'reject', '退回原因')
    expect(calls, '列表与审核必须同为 document 维度、动词正确；带意见走既有 /review 审计端点，无意见保留旧路径').toEqual([
      { verb: 'post', path: '/document/filter/list/1/size/50/manager' },
      { verb: 'put', path: '/document/publish/doc-42' },
      { verb: 'put', path: '/document/publish/doc-42/cancel' },
      { verb: 'put', path: '/document/publish/doc-42/review' },
      { verb: 'put', path: '/document/publish/doc-42/cancel/review' },
    ])
    const source = readFileSync(FACADE, 'utf8')
    expect(source, '旧 view 发布端点必须清零').not.toContain(normSrc('/cms/view/publish/'))
    expect(source, '旧 view 撤销端点必须清零').not.toContain(normSrc('/cms/view/unpublish/'))
    expect(source, '待审列表端点').toContain("api.post(`/document/filter/list/${1}/size/${50}/manager`")
    expect(source, 'approve 必须 PUT publish/{id}').toContain('/document/publish/' + '$' + '{')
    expect(source, 'reject 必须 PUT publish/{id}/cancel').toContain(normSrc('}/cancel'))
    expect(source, 'PUT 动词必须存在').toMatch(/api\.put\(/)
    expect(source, '语义映射必须是 document 发布/撤销发布').toMatch(/document 维度|发布|撤销发布/)
    expect(source, '意见落库必须调用既有 review 审计端点（无意见时向后兼容旧路径）').toMatch(/\/document\/publish\/\$\{encodeURIComponent\(documentId\)\}\/cancel\/review/)
    expect(putBodies.slice(2), '审核意见必须作为 body.opinion 传到后端审计端点').toEqual([
      { opinion: '同意发布' },
      { opinion: '退回原因' },
    ])
    expect(source, 'Object.assign content 键仍在').toMatch(/Object\.assign\(apis, \{[\s\S]*?content: contentCenterService/)
    expect(source, 'workbench 键仍在').toContain(normSrc('workbench: workbenchService'))
    expect(source, 'approval 键仍在').toContain(normSrc('approval: approvalTaskService'))
    expect(source, 'org 键仍在').toContain(normSrc('org: orgPersonService'))
  })

  it('R15-F2 id 域一致：选中 id 只来自列表行 document id，key/选中/详情入口同源，禁 viewId??id 混合', () => {
    const s = src()
    const selStart = s.indexOf('function selectReview(')
    const selEnd = selStart >= 0 ? s.indexOf('\nasync function ', selStart + 1) : -1
    const selBlock = selStart >= 0 && selEnd > selStart ? s.slice(selStart, selEnd) : ''
    expect(selBlock, 'selectReview 函数块未找到').not.toBe('')
    expect(selBlock, '选中 id 必须来自行 id').toMatch(/selectedReviewId\.value\s*=\s*String\(row\.id/)
    const tpl = s.slice(s.indexOf('<template>'), s.indexOf('</template>'))
    expect(tpl, '行 key 必须取 row.id').toMatch(/:key="String\(row\.id/)
    expect(tpl, '选中态必须取 row.id').toMatch(/selectedReviewId === String\(row\.id/)
    expect(tpl, '详情入口必须取 row.id').toMatch(/detail\/' \+ String\(row\.id/)
    expect(s, '全视图禁 row.viewId').not.toMatch(/row\.viewId/)
    expect(s, '全视图禁 view 维度端点').not.toMatch(/\/api\/cms\/view/)
  })

  it('R15-F2 错误分支：review 块保留 error/not found 信封检查，先写 reviewError 再 return，不冒充成功', () => {
    const s = src()
    const start = s.indexOf('async function review(')
    const end = start >= 0 ? s.indexOf('\nfunction ', start + 1) : -1
    const block = start >= 0 && end > start ? s.slice(start, end) : ''
    expect(block, 'review 函数块未找到').not.toBe('')
    expect(block, '信封 type 判定保留').toMatch(/envelopeType\(response\)/)
    expect(block, 'not found/error 判定保留').toMatch(/not found|error|fail/i)
    expect(block, '错误必须写 reviewError').toMatch(/reviewError\.value\s*=/)
    const successIdx = block.search(/reviewMessage\.value\s*=\s*action/)
    const typeIdx = block.indexOf('envelopeType(response)')
    expect(successIdx, '成功文案必须存在').toBeGreaterThan(-1)
    expect(typeIdx, '信封判定必须存在').toBeGreaterThan(-1)
    expect(successIdx, '成功文案必须在信封判定之后').toBeGreaterThan(typeIdx)
    const errBranch = block.slice(typeIdx, successIdx)
    expect(errBranch, '错误分支必须判定 not found/error/fail').toMatch(/not found|error|fail/i)
    expect(errBranch, '错误分支必须写 reviewError').toMatch(/reviewError\.value\s*=/)
    expect(errBranch, '错误分支必须 return 阻断成功文案').toMatch(/return/)
    expect(errBranch, '错误分支不得先写成功文案').not.toMatch(/reviewMessage\.value\s*=\s*action/)
  })

  it('/content/review 权威 component；旧别名彻底删除；login 兜底保留；ContentDocuments/Files 未改', () => {
    expect(MAIN_TS).toMatch(/path: '\/content\/review',\s*name: 'ContentReviewView',\s*component: \(\) => import\('\.\/views\/ContentReviewView\.vue'\)/)
    expect(MAIN_TS).not.toMatch(/path: '\/content\/review',\s*redirect:/)
    const redirects = [...MAIN_TS.matchAll(/redirect: '([^']+)'/g)].map((m) => m[1])
    expect(redirects.sort(), '旧 58 别名已整体删除').toEqual(['/login', '/workbench/today'])
    expect(MAIN_TS).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(MAIN_TS, '旧 /file redirect 已裁撤').not.toContain("redirect: '/file'")
    expect(MAIN_TS).toContain("component: () => import('./views/ContentDocumentsView.vue')")
    expect(MAIN_TS).toContain("component: () => import('./views/ContentFilesView.vue')")
  })

  it('R1-C 状态筛选可切换：枚举选项 + selectedStatus 消费，不再仅写死 draft', () => {
    const s = src()
    const tpl = s.slice(s.indexOf('<template>'), s.indexOf('</template>'))
    const start = s.indexOf('const pendingReviews = computed')
    const end = start >= 0 ? s.indexOf('\nconst ', start + 1) : -1
    const block = start >= 0 && end > start ? s.slice(start, end) : ''
    expect(block, '待审列表 computed 未找到').not.toBe('')
    expect(s, '状态枚举必须声明').toMatch(/REVIEW_STATUSES\s*=\s*\['draft', 'pending', 'published', 'canceled'\]/)
    expect(s, '状态筛选 ref 必须存在且默认 draft').toMatch(/selectedStatus = ref<string>\('draft'\)/)
    expect(block, '筛选必须消费 selectedStatus 而非写死 draft').toMatch(/selectedStatus\.value/)
    expect(block, '其它枚举状态须按名匹配').toMatch(/status === wanted/)
    expect(tpl, '模板须有 status select 并绑定 selectedStatus').toMatch(/<select[^>]*v-model="selectedStatus"/)
    expect(tpl, '枚举必须渲染为 option').toMatch(/v-for="s in REVIEW_STATUSES"/)
  })

  it('R1-C 审核安全：意见必填 + window.confirm 二次确认 + 意见本地留痕', () => {
    const s = src()
    const start = s.indexOf('async function review(')
    const end = start >= 0 ? s.indexOf('\nfunction ', start + 1) : -1
    const block = start >= 0 && end > start ? s.slice(start, end) : ''
    expect(block, 'review 函数块未找到').not.toBe('')
    expect(block, '审核意见必填拦截').toMatch(/if \(!comment\)/)
    expect(block, '意见空值必须写 reviewError').toMatch(/审核意见必填/)
    expect(s, '必须 ConfirmDialog 二次确认').toContain(normSrc('<ConfirmDialog'))
    expect(s, '确认弹窗须绑定确认与取消').toMatch(/@confirm="confirmReview"/)
    expect(s, '确认弹窗须绑定取消').toMatch(/@cancel="cancelReview"/)
    expect(s, '确认文案须含文档标题、意见与不可撤销提示').toMatch(/function confirmText\(\): string[\s\S]*selectedReviewTitle[\s\S]*reviewComment[\s\S]*不可在本页撤销/)
    expect(block, '门面 review 调用仍保留并将意见作为参数传入').toMatch(/contentCenterService\.review\(id, action(?:, comment)?\)/)
    expect(block, '意见须在成功回执本地留痕').toMatch(/reviewMessage\.value \+= [\s\S]*comment/)
    const tpl = s.slice(s.indexOf('<template>'), s.indexOf('</template>'))
    expect(tpl, '意见输入须绑定 reviewComment').toMatch(/v-model="reviewComment"/)
    expect(tpl, '意见输入须标记必填').toMatch(/审核意见（必填/)
  })

  it('R1-C 可读展示 + document 域详情：字段映射不裸露 ID，详情入口带 source=document', () => {
    const s = src()
    const tpl = s.slice(s.indexOf('<template>'), s.indexOf('</template>'))
    expect(s, '选中标题须单独记录').toMatch(/selectedReviewTitle = ref\(''\)/)
    expect(s, '状态中文映射须存在').toMatch(/const labels: Record<string, string> = \{ draft: '草稿'/)
    expect(tpl, '栏目可读映射优先 categoryName').toMatch(/row\.categoryName \?\? row\.category_title \?\? row\.category_id/)
    expect(tpl, '提交人可读映射优先 creatorName').toMatch(/row\.creatorName \?\? row\.submitter \?\? row\.creator/)
    expect(tpl, '审核面板须显示标题而非仅 ID').toMatch(/selectedReviewTitle \|\| selectedReviewId/)
    expect(tpl, '详情链接必须保留 document 域 id 并按名加 source=document').toMatch(/detail\/' \+ String\(row\.id[^)]*\) \+ '\?source=document'/)
    expect(tpl, '详情入口文案须标明文档域').toContain(normSrc('查看内容（文档）'))
    expect(s, '禁硬编码 #4c8bf5').not.toContain(normSrc('#4c8bf5'))
    expect(s, '禁硬编码 #666').not.toContain(normSrc('#666'))
    expect(s, '用 o2 令牌 hairline').toContain(normSrc('var(--hairline)'))
    expect(s, '用 o2 令牌 ink-muted').toContain(normSrc('var(--ink-muted)'))
  })
})
