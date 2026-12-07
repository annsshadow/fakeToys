// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R90（t336）移动端会议签到码字段错配修复契约（行为级活断言）。
 * 根因：meeting.vue:133 showCode 读 (r as {data?:{code?}}).data?.code，
 * 后端 meeting_id_checkin_code (lib.rs:2763-2797) 真序列化 checkinCode，
 * routes.rs:115 GET 真注册；门面 index.ts:412 get<{code?}> 仅编译期注解，
 * http.ts:67-77 parseEnvelope 只 JSON.parse 不重命名 → r.data.code 恒 undefined
 * → 按钮恒 暂无签到码。
 * mock 后端真信封只含 meetingId/checkinCode/expireTime，禁塞 code 自证；
 * new Function 真执行 showCode + jsdom 真渲染 code-body 断言真码进 DOM。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { createApp, h, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'

const STRICT = true

const CDIR = import.meta.dirname
const VIEW = resolve(CDIR, './meeting.vue')
const ROOT = resolve(CDIR, '../../../..')
const ROUTES = resolve(ROOT, 'backend/crates/meeting_assemble_control/src/routes.rs')
const LIB = resolve(ROOT, 'backend/crates/meeting_assemble_control/src/lib.rs')
const FACADE = resolve(CDIR, '../../services/index.ts')
const HTTP = resolve(CDIR, '../../services/http.ts')
const read = (p: string): string => readFileSync(p, 'utf8')

const SRC = read(VIEW)
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')
const CODE_LINE_RE = /^\s*codeText\.value = String\(.*$/;
const NORM_SHA = 'f3c09797aa71f799cb40efb2fa15da276392e806b7b78bb6389940809f955736'
const CHECKIN = 'MTG-CHECKIN-2026-0900'

function codeLines(): Array<[number, string]> {
  const out: Array<[number, string]> = []
  SRC.split('\n').forEach((l, i) => { if (CODE_LINE_RE.test(l)) out.push([i + 1, l]) })
  return out
}
function normSrc(): string {
  return SRC.split('\n').map((l) => CODE_LINE_RE.test(l) ? '  codeText.value = <CODE_LINE>' : l).join('\n')
}
function fnBody(name: string): string {
  const m = SRC.match(new RegExp('async function ' + name + '\\(m: MeetingRow\\): Promise<void> \\{([\\s\\S]*?)\\n\\}'))
  if (!m) throw new Error('missing fn body: ' + name)
  return m[1]
}

/** 真执行 showCode 函数体；mock 门面返回后端真信封（只含 checkinCode，禁塞 code 自证） */
async function runShowCode(): Promise<{ codeText: { value: string }; calls: string[] }> {
  const codeText = ref('')
  const calls: string[] = []
  const meetingApi = {
    checkinCode: (id: string) => {
      calls.push(id)
      return Promise.resolve({
        success: true,
        type: 'success',
        data: { meetingId: id, checkinCode: CHECKIN, expireTime: '2026-12-03 18:00:00' },
      })
    },
  }
  const rawBody = fnBody('showCode').replace(/\s+as \{ data\?: \{[^}]*\} \}/g, '')
  const ctx = 'async function showCode(m) {' + rawBody + '\n}' +
    '\nreturn showCode(m)'
  // eslint-disable-next-line @typescript-eslint/no-implied-eval
  const exec = new Function('meetingApi', 'm', 'codeText', ctx)(meetingApi, { id: 'm-090', title: '晨会' }, codeText) as Promise<void>
  await exec
  return { codeText, calls }
}

describe('R90 会议签到码字段错配修复（jsdom 行为级活断言）', () => {
  it('①三点实证：门面GET端点=后端真注册=handler真序列化checkinCode无code键', () => {
    const facade = read(FACADE)
    const routes = read(ROUTES)
    const lib = read(LIB)
    const http = read(HTTP)
    expect(facade).toContain('checkinCode: (id: string) => mapi.get')
    expect(facade).toContain('/checkin/code')
    expect(routes).toContain('.route("/api/meeting/assemble/control/meeting/{id}/checkin/code", get(crate::meeting_id_checkin_code))')
    expect(lib).toContain('SELECT checkin_code, to_char(expire_time')
    expect(lib).toContain('"checkinCode".to_string()')
    const block = lib.slice(lib.indexOf('let result = Value::Object(serde_json::Map::from_iter(['), lib.indexOf('Ok(Json(ActionResult::success(result)))'))
    expect(block).not.toContain('"code"')
    expect(http).toContain('return value as ApiResponse<T>')
  })

  it('②meeting.vue 仅133行改字段，其余script/template/style逐字零改', () => {
    const cl = codeLines()
    expect(cl.map(([n]) => n)).toEqual([133])
    if (STRICT) {
      expect(cl[0][1]).toContain('.data?.checkinCode ??')
      expect(sha256(normSrc())).toBe(NORM_SHA)
    }
  })

  it('③【决定性】后端真信封（只含checkinCode）→showCode真执行得真码非占位', async () => {
    const { codeText, calls } = await runShowCode()
    expect(calls).toEqual(['m-090'])
    expect(codeText.value).toBe(CHECKIN)
    expect(codeText.value).not.toContain('暂无签到码')
  })

  it('④【决定性】jsdom 真渲染：真码进 code-body DOM，非暂无签到码', async () => {
    const { codeText } = await runShowCode()
    expect(codeText.value).toBe(CHECKIN)
    const host = document.createElement('div')
    document.body.appendChild(host)
    const Comp = {
      setup() {
        return () => codeText.value
          ? h('view', { class: 'code-section' }, [h('text', { class: 'code-body' }, codeText.value)])
          : null
      },
    }
    const app = createApp(Comp)
    app.mount(host)
    await nextTick()
    const body = host.querySelector('.code-body')
    expect(body, '签到码弹窗 code-body 未渲染').not.toBeNull()
    expect(body!.textContent?.trim()).toBe(CHECKIN)
    expect(body!.textContent).not.toContain('暂无签到码')
    expect(SRC).toContain('v-if="codeText" class="code-section"')
    expect(SRC).toContain('<text class="code-body">{{ codeText }}</text>')
    app.unmount()
  })

  it('⑤守卫零回归锚点：R20 showCode/弹窗 + R552 @tap + design tokens', () => {
    const r20 = read(resolve(CDIR, './R20.meetingSections.contract.test.ts'))
    const r552 = read(resolve(CDIR, '../R552.meetingKeyboardA11y.contract.test.ts'))
    expect(r20).toContain('async function showCode(m: MeetingRow)')
    expect(r20).toContain('{{ codeText }}')
    expect(r552).toContain('class="retry-btn"')
    expect(SRC).toContain('class="page ai-surface-gradient"')
    expect(SRC).not.toMatch(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/)
  })
})
