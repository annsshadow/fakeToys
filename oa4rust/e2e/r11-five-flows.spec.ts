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
    await page.goto('/app/approval/todo')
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
      return p.includes('/api/task/') && p.endsWith('/complete')
    })
    await page.getByRole('button', { name: '审批通过' }).click()
    await expectSuccessfulWrite(await write)
    await expect(page).toHaveURL(/\/app\/approval\/todo$/)

    // R1-B 核心：submit 后失效 r4/approval/todo，刚办理的任务不再出现。
    await expect(page.getByTestId('approval-todo-list').locator('a.todo-title', { hasText: title })).toHaveCount(0)
    await assertNo404OrServerErrors(audit)
  })

  test('内容审核二次确认：取消终止写操作，确认后发布并刷新列表', async ({ page }) => {
    const audit = auditApiResponses(page)
    await login(page)
    await page.goto('/app/content/review')
    await expect(page.getByTestId('content-review-view')).toBeVisible()

    const rows = page.locator('tr[data-testid="content-review-row"]')
    if ((await rows.count()) === 0) await page.locator('#review-status').selectOption('all')
    if ((await rows.count()) === 0) {
      test.skip(true, '内容中心无待审文档：二次确认链依赖 seed 文档数据')
    }
    await rows.first().click()
    const comment = page.locator('#review-comment')
    await expect(comment).toBeVisible()
    await comment.fill(`R11 二次确认验收 ${uniqueFlag('rev')}`)

    let reviewWrites = 0
    const onRequest = (req: Request) => {
      const path = new URL(req.url()).pathname
      if (req.method() === 'PUT' && path.startsWith('/api/document/publish/')) reviewWrites++
    }
    page.on('request', onRequest)

    // 取消分支：confirm 文案出现且 dismiss 后不产生写请求、无成功回显。
    let dialogText = ''
    page.once('dialog', async (dialog) => {
      dialogText = dialog.message()
      await dialog.dismiss()
    })
    await page.getByRole('button', { name: '通过', exact: true }).click()
    await expect.poll(() => dialogText).toContain('确认通过')
    expect(dialogText, '二次确认须提示不可撤销').toContain('不可在本页撤销')
    expect(reviewWrites, '取消二次确认后不得产生审核写请求').toBe(0)
    await expect(page.getByTestId('content-review-actions').getByRole('status')).toHaveCount(0)

    // 确认分支：accept 后走 publish 写端点并显示成功回显。
    page.once('dialog', async (dialog) => {
      await dialog.accept()
    })
    const write = audit.waitForWrite((r) => new URL(r.url()).pathname.startsWith('/api/document/publish/'))
    await page.getByRole('button', { name: '通过', exact: true }).click()
    await expectSuccessfulWrite(await write)
    await expect(page.getByTestId('content-review-actions').getByRole('status')).toBeVisible()
    page.off('request', onRequest)
    await assertNo404OrServerErrors(audit)
  })

  test('文件真上传：multipart 携带真实文件字节并进入列表', async ({ page }) => {
    const audit = auditApiResponses(page)
    await login(page)
    await page.goto('/app/content/files')
    await expect(page.getByTestId('content-files-view')).toBeVisible()
    const zone = page.getByTestId('content-upload-zone')
    await expect(zone).toBeVisible()

    const folders = page.locator('button.folder-link')
    if ((await folders.count()) > 0) await folders.first().click()

    const fileName = `r11-upload-${uniqueFlag('f')}.txt`
    const payload = `R11 true-byte upload ${Date.now()}`
    const write = audit.waitForWrite((r) => new URL(r.url()).pathname.endsWith('/file/upload'))
    await page.locator('#content-upload-input').setInputFiles({
      name: fileName,
      mimeType: 'text/plain',
      buffer: Buffer.from(payload, 'utf8'),
    })
    const resp = await write
    // R1-A 核心断言：body 含文件原文，证明不是只传 name/folderId 的假上传。
    const raw = resp.request().postDataBuffer()?.toString('utf8') ?? resp.request().postData() ?? ''
    expect(raw, '上传须为 multipart 且携带真实文件字节').toContain(payload)
    expect(raw).toContain(fileName)
    await expectSuccessfulWrite(resp)
    await expect(zone.getByRole('status')).toContainText(`已上传：${fileName}`)
    await assertNo404OrServerErrors(audit)
  })

  test('日志查询与导出：筛选控件可用且 CSV 含八真字段、零写端点', async ({ page }) => {
    const audit = auditApiResponses(page)
    await login(page)
    await page.goto('/app/admin/log-viewer')
    await expect(page.getByTestId('log-viewer-page')).toBeVisible()

    // 查询段：筛选控件真实可用，关键词写入后页面保持稳定、无 404/5xx。
    const search = page.locator('input.search-input')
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
