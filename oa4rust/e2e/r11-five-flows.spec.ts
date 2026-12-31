// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { expect, type Request, test } from '@playwright/test'
import { assertNo404OrServerErrors, auditApiResponses, expectSuccessfulWrite, login, uniqueFlag } from './support/live'

/**
 * R11-A 五段关键点击链验收（真实 GUI 控件触发，端点响应仅作旁证）。
 * 映射 t3 审计断点与修复点：
 *  1) 审批提交 -> 待办失效（R1-B：submit 后失效 r4/approval/todo 等三键）
 *  2) 内容审核二次确认（R1-C：意见必填 + confirm 可终止 + 列表 refetch）
 *  3) 文件真上传（R1-A/t11：multipart 携带真实文件字节，非 JSON 空壳）
 *  4) 日志查询（R5：关键词/级别/日期筛选 + 唯一读端点 /api/log/list）
 *  5) 日志导出（R5：Blob 纯前端 CSV，八真字段真名，零写端点）
 * 环境沿用 support/live.ts + global-setup.ts：BASE_URL / E2E_USERNAME /
 * E2E_PASSWORD 从环境变量读取，凭证绝不入库。依赖 seed 数据的链在无数据
 * 时显式 skip，绝不冒充成功。
 */
test.describe('R11 五段关键点击链', () => {
  test('审批提交后待办列表失效：详情办理 -> 提交 -> 返回列表不再出现该任务', async ({ page }) => {
    const audit = auditApiResponses(page)
    await login(page)
    await page.goto('approval/todo')
    await expect(page.getByTestId('approval-todo-view')).toBeVisible()

    const list = page.getByTestId('approval-todo-list')
    if ((await list.locator('li').count()) === 0) {
      test.skip(true, '当前登录人无待办任务：审批失效链依赖 seed 待办数据')
    }
    const first = list.locator('li').first()
    const title = (await first.locator('a.todo-title').innerText()).trim()
    await first.getByRole('link', { name: '办理' }).click()

    await expect(page.getByTestId('approval-task-detail-view')).toBeVisible()
    const opinion = page.locator('#approval-opinion')
    await expect(opinion).toBeVisible()
    await opinion.fill(`R11 端到端验收 ${uniqueFlag('op')}`)

    const write = audit.waitForWrite((r) => {
      const p = new URL(r.url()).pathname
      // 真实写路径 /oa4rust-api/task/{id}/complete：base '/oa4rust-api' + '/task/...'，无 /api 段。
      return /\/task\/[^/]+\/complete$/.test(p)
    })
    await page.getByRole('button', { name: '审批通过' }).click()
    await expectSuccessfulWrite(await write)
    await expect(page).toHaveURL(/\/approval\/todo$/)

    // R1-B 核心：submit 后失效 r4/approval/todo，刚办理的任务不再出现。
    await expect(page.getByTestId('approval-todo-list').locator('a.todo-title', { hasText: title })).toHaveCount(0)
    await assertNo404OrServerErrors(audit)
  })

  test('内容审核二次确认：取消终止写操作，确认后发布并刷新列表', async ({ page }) => {
    const audit = auditApiResponses(page)
    await login(page)
    await page.goto('content/review')
    await expect(page.getByTestId('content-review-view')).toBeVisible()

    const rows = page.locator('tr[data-testid="content-review-row"]')
    if ((await rows.count()) === 0) await page.locator('#review-status').selectOption('all')
    if ((await rows.count()) === 0) {
      test.skip(true, '内容中心无待审文档：二次确认链依赖 seed 文档数据')
    }
    const targetTitle = (await rows.first().innerText()).trim().split(/\s+/)[0]
    await rows.first().click()
    const comment = page.locator('#review-comment')
    await expect(comment).toBeVisible()
    const opinion = `R11 二次确认验收 ${uniqueFlag('rev')}`
    await comment.fill(opinion)

    // 断言范围：同时核对写请求方法、路径、审核意见载荷与最终列表/回显状态，
    // 避免仅凭「发出过 publish 请求」或「出现任意 status」给出虚假通过信号。
    const reviewWrites: { url: string; body: string }[] = []
    const onRequest = (req: Request) => {
      const path = new URL(req.url()).pathname
      if (req.method() === 'PUT' && path.includes('/document/publish/')) {
        reviewWrites.push({ url: req.url(), body: req.postData() ?? '' })
      }
    }
    page.on('request', onRequest)

    // 取消分支：确认框文案出现且取消后不产生写请求、无成功回显。
    await page.getByRole('button', { name: '通过', exact: true }).click()
    const confirmDialog = page.getByRole('dialog', { name: '确认审核操作' })
    await expect(confirmDialog).toBeVisible()
    await expect(confirmDialog.locator('.o2-dialog__message')).toContainText('确认通过')
    await expect(confirmDialog.locator('.o2-dialog__message'), '二次确认须提示不可撤销').toContainText('不可在本页撤销')
    await confirmDialog.getByRole('button', { name: '取消' }).click()
    await expect(confirmDialog).toBeHidden()
    expect(reviewWrites, '取消二次确认后不得产生审核写请求').toEqual([])
    await expect(page.getByTestId('content-review-actions').getByRole('status')).toHaveCount(0)

    // 确认分支：走带审核意见的 publish /review 写端点，成功后列表 refetch 且文案/意见一致。
    const write = audit.waitForWrite((r) => new URL(r.url()).pathname.includes('/document/publish/'))
    await page.getByRole('button', { name: '通过', exact: true }).click()
    await confirmDialog.getByRole('button', { name: '确认执行' }).click()
    await expect(confirmDialog).toBeHidden()
    const resp = await write
    await expectSuccessfulWrite(resp)
    expect(new URL(resp.url()).pathname, '须调用带审核意见的 publish /review 端点').toMatch(/\/document\/publish\/[^/]+\/review$/)
    expect(resp.request().postData() ?? '', '审核意见须随写请求提交').toContain(opinion)
    expect(reviewWrites.length, '确认后应恰好一次审核写请求').toBe(1)
    const actions = page.getByTestId('content-review-actions')
    await expect(actions.getByRole('status'), '成功回显须说明已发布且带审核意见').toContainText('已发布该文档')
    await expect(actions.getByRole('status')).toContainText(opinion)
    await expect(actions.getByRole('alert')).toHaveCount(0)
    await expect(comment, '成功后审核意见输入须清空').toHaveValue('')
    // 列表 refetch 后：该文档要么从当前待审筛选消失，要么状态已变为「已发布」。
    const matching = rows.filter({ hasText: targetTitle })
    if ((await matching.count()) > 0) await expect(matching.first()).toContainText('已发布')
    page.off('request', onRequest)
    await assertNo404OrServerErrors(audit)
  })

  test('文件真上传：multipart 携带真实文件字节并进入列表', async ({ page }) => {
    const audit = auditApiResponses(page)
    await login(page)
    await page.goto('content/files')
    await expect(page.getByTestId('content-files-view')).toBeVisible()
    const zone = page.getByTestId('content-upload-zone')
    await expect(zone).toBeVisible()

    const folders = page.locator('button.folder-link')
    const folderCount = await folders.count()
    const folderName = folderCount > 0 ? (await folders.first().locator('.folder-name').innerText()).trim() : ''
    if (folderCount > 0) await folders.first().click()

    const fileName = `r11-upload-${uniqueFlag('f')}.txt`
    const payload = `R11 true-byte upload ${Date.now()}`
    const write = audit.waitForWrite((r) => new URL(r.url()).pathname.endsWith('/file/upload'))
    await page.locator('#content-upload-input').setInputFiles({
      name: fileName,
      mimeType: 'text/plain',
      buffer: Buffer.from(payload, 'utf8'),
    })
    const resp = await write
    // R1-A 核心断言：请求必须是 multipart 且带 boundary，证明不是只传 name/folderId 的 JSON 空壳。
    // 限制：Playwright 对 multipart 请求体的 postDataBuffer()/postData() 均为空，无法在此断言文件原文；
    // 真实字节由后端成功落库 + 列表回显「已上传到<落点>：<文件名>」佐证（落点=选中目录名或根目录）。
    // 文案与 ContentFilesView.vue:39 一致：选中目录时上传到该目录（t59 后前端带 folderId），未选目录时显示「根目录」。
    const contentType = (await resp.request().allHeaders())['content-type'] ?? ''
    expect(contentType, '上传须为 multipart/form-data').toContain('multipart/form-data')
    expect(contentType, 'multipart 须带 boundary').toContain('boundary=')
    await expectSuccessfulWrite(resp)
    await expect(zone.getByRole('status')).toContainText(folderName ? `已上传到「${folderName}」：${fileName}` : `已上传到根目录：${fileName}`)
    await assertNo404OrServerErrors(audit)
  })

  test('日志查询与导出：筛选控件可用且 CSV 含八真字段、零写端点', async ({ page }) => {
    const audit = auditApiResponses(page)
    await login(page)
    await page.goto('admin/log-viewer')
    await expect(page.getByTestId('log-viewer-page')).toBeVisible()

    // 查询段：筛选控件真实可用，关键词写入后页面保持稳定、无 404/5xx。
    const search = page.locator('#log-search')
    await expect(search).toBeVisible()
    await search.fill('r11-query-token')
    await expect(page.getByTestId('log-viewer-page')).toBeVisible()
    await expect(page.locator('#log-date-from')).toBeVisible()
    await expect(page.locator('#log-date-to')).toBeVisible()
    await expect(page.locator('#log-level')).toBeVisible()
    await search.fill('')

    // 导出段：Blob 纯前端下载，文件名固定、表头为 x_cms_log 真字段、含 BOM。
    const dl = page.waitForEvent('download')
    await page.getByTestId('log-export-csv').click()
    const download = await dl
    expect(download.suggestedFilename()).toBe('log-export.csv')
    const stream = await download.createReadStream()
    const chunks: Buffer[] = []
    for await (const chunk of stream) chunks.push(Buffer.from(chunk))
    const csv = Buffer.concat(chunks).toString('utf8')
    expect(csv.charCodeAt(0), 'CSV 须带 BOM 兼容表格软件').toBe(0xfeff)
    const header = csv.split(String.fromCharCode(10))[0]
    for (const col of [
      'id',
      'app_id',
      'operation_type',
      'operation_level',
      'operation_detail',
      'person_id',
      'ip_address',
      'create_time',
    ]) {
      expect(header, `CSV 表头须含真字段 ${col}`).toContain(col)
    }
    await assertNo404OrServerErrors(audit)
  })
})
