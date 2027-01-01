// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import ts from 'typescript'
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, './AttendanceApp.vue'), 'utf8');
const script = source.match(/<script setup[^>]*>([\s\S]*?)<\/script>/)?.[1] ?? '';
const js = ts.transpileModule(script, { compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext } }).outputText;
function extractFn(name: string): string {
  let i = js.indexOf(`function ${name}(`);
  if (i < 0) throw new Error(`未找到函数 ${name}`);
  if (js.slice(Math.max(0, i - 6), i) === 'async ') i -= 6;
  const open = js.indexOf('{', i);
  let depth = 0;
  for (let p = open; p < js.length; p++) {
    if (js[p] === '{') depth++;
    else if (js[p] === '}') { depth--; if (depth === 0) return js.slice(i, p + 1); }
  }
  throw new Error(`${name} 未闭合`);
}
const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: any }>,
  appeals: [] as any[],
  appealCount: 0,
  details: { type: 'success', data: [], count: 0 } as any,
  leaves: { type: 'success', data: [], count: 0 } as any,
  toasts: [] as string[],
}));
const ok = (data: any) => ({ type: 'success', data });
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'GET', path });
      if (path.startsWith('/attendance/appeal/list')) return Promise.resolve({ type: 'success', data: H.appeals, count: H.appealCount });
      if (path.startsWith('/attendance/assemble/control/attendancedetail/filter/list')) return Promise.resolve(H.details);
      return Promise.resolve(ok([]));
    },
    post: (path: string, body?: any) => {
      H.calls.push({ verb: 'POST', path, body });
      if (path.includes('/v2/leave/list/')) return Promise.resolve(H.leaves);
      return Promise.resolve(ok({}));
    },
    put: () => Promise.resolve(ok({})),
    delete: () => Promise.resolve(ok({})),
  },
  ApiError: class ApiError extends Error {},
  extractErrorMessage: () => '',
}));
vi.mock('@oa4rust/sdk/vue', () => ({ useSession: () => ({ state: { value: { user: { unique: 'u-1' } } } }) }));
vi.mock('../utils/toast', () => ({
  toast: { success: (m: string) => H.toasts.push(String(m)), error: (m: string) => H.toasts.push(String(m)), info: () => {} },
  confirmMsg: () => Promise.resolve(true),
}));
vi.mock('../utils/localPrompt', async () => {
  const { defineComponent, h } = await import('vue');
  return { LocalPromptHost: defineComponent({ name: 'LocalPromptHost', render: () => h('div') }), localPrompt: () => Promise.resolve('') };
});
vi.mock('@tanstack/vue-query', async () => {
  const { ref, watch } = await import('vue');
  const fns = new Map<string, () => Promise<unknown>>();
  const datas = new Map<string, { value: unknown }>();
  const keyOf = (key: unknown[]) => JSON.stringify(key.map((v) => (v && typeof v === 'object' && 'value' in v ? (v as any).value : v)));
  return {
    useQuery: (opts: any) => {
      const key = keyOf(opts.queryKey);
      const data = ref<unknown>(null);
      fns.set(key, opts.queryFn);
      datas.set(key, data);
      void Promise.resolve().then(async () => { data.value = await opts.queryFn(); });
      watch(() => keyOf(opts.queryKey), async () => { data.value = await opts.queryFn(); });
      return { data, error: ref(null), refetch: async () => {} };
    },
    useQueryClient: () => ({
      invalidateQueries: async ({ queryKey }: any) => {
        const key = keyOf(queryKey);
        const fn = fns.get(key);
        if (fn) datas.get(key)!.value = await fn();
      },
    }),
    useMutation: () => ({ mutate: () => {} }),
  };
});

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) { await nextTick(); await new Promise((r) => setTimeout(r, 0)); }
}
async function mountApp() {
  const { default: View } = await import('./AttendanceApp.vue');
  const host = document.createElement('div');
  document.body.appendChild(host);
  const app = createApp(View);
  app.mount(host);
  await flush();
  return { host, unmount: () => { app.unmount(); host.remove(); } };
}

beforeEach(() => {
  H.calls = [];
  H.appeals = [];
  H.appealCount = 0;
  H.details = { type: 'success', data: [], count: 0 };
  H.leaves = { type: 'success', data: [], count: 0 };
  H.toasts = [];
  document.body.innerHTML = '';
});

describe('AttendanceApp 回归：issue-615/616/619/620/628/633/634/636', () => {
  it('issue-615：同名不同 personId 同日出勤各自计数，空姓名不合并', () => {
    const derive = new Function(`${extractFn('deriveAttendanceStats')}; return deriveAttendanceStats;`)() as any;
    const rows = [
      { id: '1', personId: 'A', personName: '同名', date: '2026-11-01', status: 'normal' },
      { id: '2', personId: 'B', personName: '同名', date: '2026-11-01', status: 'late', isLate: true },
      { id: '3', personId: '', personName: '', date: '2026-11-01', status: 'normal' },
      { id: '4', personId: '', personName: '', date: '2026-11-01', status: 'normal' },
    ];
    const val = (label: string) => derive(rows, []).find((s: any) => s.label === label).value;
    expect(val('应出勤')).toBe(4);
    expect(val('实际出勤')).toBe(4);
    expect(val('迟到')).toBe(1);
  });

  it('issue-620：倒置请假区间不发写入并提示；合法跨日通过且失效月统计查询', async () => {
    const calls: any[] = [];
    const invalidations: any[] = [];
    const configForm = { value: { kind: 'leave', error: '', leaveType: '事假', leaveStart: '2026-11-07T19:00', leaveEnd: '2026-11-06T08:00' } };
    const attendanceService = { createV2Leave: async (body: any) => { calls.push(body); return ok({}); } };
    const toast = { success: () => {}, error: (m: string) => H.toasts.push(m) };
    const qc = { invalidateQueries: (o: any) => invalidations.push(o) };
    const fn = new Function('configForm', 'attendanceService', 'toast', 'qc', 'guardedWrite', 'switchMore',
      `${extractFn('addLeave')}; return addLeave;`)(configForm, attendanceService, toast, qc, (p: any) => p, () => {});
    await fn();
    expect(calls).toHaveLength(0);
    expect(configForm.value.error).toContain('结束时间不能早于开始时间');
    configForm.value.leaveEnd = '2026-11-08T08:00';
    configForm.value.error = '';
    await fn();
    expect(calls).toHaveLength(1);
    expect(invalidations.some((i) => JSON.stringify(i.queryKey).includes('leaves'))).toBe(true);
  });

  it('issue-628：桌面假期申请拒绝 2026-02-30，保留事由', async () => {
    const calls: any[] = [];
    const configForm = { value: { kind: 'holiday', error: '', holidayDate: '2026-02-30', holidayReason: '事由保留' } };
    const attendanceService = { createSelfHoliday: async (body: any) => { calls.push(body); return ok({}); } };
    const toast = { success: () => {}, error: () => {} };
    const fn = new Function('configForm', 'attendanceService', 'toast', 'guardedWrite', 'switchMore',
      `${extractFn('addSelfHoliday')}; return addSelfHoliday;`)(configForm, attendanceService, toast, (p: any) => p, () => {});
    await fn();
    expect(calls).toHaveLength(0);
    expect(configForm.value.error).toContain('有效日期');
    expect(configForm.value.holidayReason).toBe('事由保留');
  });

  it('issue-636：processing 状态显示处理中，未知状态仍为破折号', () => {
    const status = new Function(`${extractFn('appealStatus')}; return appealStatus;`)() as (s?: string) => string;
    expect(status('processing')).toBe('处理中');
    expect(status('weird')).toBe('—');
  });

  it('issue-616：请假统计逐页拉全，第 51 条历史月请假不漏', async () => {
    const pages: string[] = [];
    const attendanceService = { listLeaves: async (p: number, size: number) => {
      pages.push(`${p}/${size}`);
      return p === 1 ? { type: 'success', data: Array.from({ length: 200 }, (_, i) => ({ id: `l${i}` })), count: 201 }
        : { type: 'success', data: [{ id: 'l200' }], count: 201 };
    } };
    const unwrapPage = (r: any) => ({ rows: r.data, total: r.count });
    const fn = new Function('attendanceService', 'unwrapPage', 'LEAVE_FETCH_SIZE', `${extractFn('fetchAllLeaves')}; return fetchAllLeaves;`)(attendanceService, unwrapPage, 200);
    const rows = await fn();
    expect(pages).toEqual(['1/200', '2/200']);
    expect(rows).toHaveLength(201);
  });

  it('issue-633/634：考勤申诉标题与字段映射，21 条申诉可翻页到达第 2 页', async () => {
    H.appealCount = 21;
    H.appeals = [{ id: 'AP1', personId: 'u-9', audit_status: 'processing', createTime: '2026-11-01 09:00' }];
    const { host, unmount } = await mountApp();
    const section = host.querySelector('[data-testid="attendance-leaves"]');
    expect(section?.textContent).toContain('考勤申诉');
    expect(section?.textContent).toContain('u-9');
    expect(section?.textContent).toContain('处理中');
    expect(host.querySelector('[data-testid="attendance-appeal-pagination"]')?.textContent).toContain('第1/2页');
    await click(host.querySelector('[aria-label="下一页申诉"]'));
    expect(H.calls.some((c) => c.path.includes('/attendance/appeal/list?page=2'))).toBe(true);
    unmount();
  });

  it('issue-614：整月明细逐页拉全，21 条记录统计应出勤 21 而非当前页 20', async () => {
    const pages: string[] = [];
    const attendanceService = { listDetails: async (m: string, p: number, size: number) => {
      pages.push(`${m}/${p}/${size}`);
      return p === 1
        ? { type: 'success', data: Array.from({ length: 200 }, (_, i) => ({ id: `r${i}` })), count: 201 }
        : { type: 'success', data: [{ id: 'r200' }], count: 201 };
    } };
    const unwrapPage = (r: any) => ({ rows: r.data, total: r.count });
    const fn = new Function('attendanceService', 'unwrapPage', 'DETAIL_MONTH_SIZE',
      `${extractFn('fetchMonthDetails')}; return fetchMonthDetails;`)(attendanceService, unwrapPage, 200);
    const rows = await fn('2026-11');
    expect(pages).toEqual(['2026-11/1/200', '2026-11/2/200']);
    expect(rows).toHaveLength(201);
    const derive = new Function(`${extractFn('deriveAttendanceStats')}; return deriveAttendanceStats;`)() as any;
    const sample = Array.from({ length: 21 }, (_, i) => ({ id: `d${i}`, personName: `P${i}`, date: '2026-11-01', status: 'normal' }));
    expect(derive(sample, []).find((s: any) => s.label === '应出勤').value).toBe(21);
  });

  it('issue-617：明细 queryFn 按 queryKey 返回独立结果，不写跨页共享 ref', async () => {
    expect(source).not.toMatch(/\b(records|totalPages|totalCount|recsError)\.value\s*=(?!=)/);
    const start = source.indexOf('const recsQuery = useQuery(');
    expect(start).toBeGreaterThan(0);
    const qfn = source.indexOf('queryFn: async () => {', start);
    const end = source.indexOf('\n})', qfn);
    const block = ts.transpileModule(source.slice(qfn + 'queryFn: async () => {'.length, end),
      { compilerOptions: { target: ts.ScriptTarget.ES2020 } }).outputText;
    const AsyncFn = Object.getPrototypeOf(async () => {}).constructor;
    const run = new AsyncFn('month', 'page', 'attendanceService', 'unwrapPage',
      block + '\nreturn { month: m, page: p, rows: list, total };');
    const attendanceService = { listDetails: async (m: string, p: number) => ({
      type: 'success', data: [{ id: `${m}-${p}` }], count: m === '2026-11' ? 45 : 41,
    }) };
    const unwrapPage = (r: any) => ({ rows: r.data, total: r.count });
    const first = await run({ value: '2026-11' }, { value: 1 }, attendanceService, unwrapPage);
    const second = await run({ value: '2026-12' }, { value: 3 }, attendanceService, unwrapPage);
    expect(first).toMatchObject({ month: '2026-11', page: 1, total: 45 });
    expect(second).toMatchObject({ month: '2026-12', page: 3, total: 41 });
    expect(first.rows[0].id).toBe('2026-11-1');
    expect(second.rows[0].id).toBe('2026-12-3');
    expect(first.rows).not.toBe(second.rows);
  });
});
async function click(el: Element | null): Promise<void> {
  if (!el) throw new Error('元素缺失');
  (el as HTMLElement).click();
  await flush();
}
