// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  myCals: [] as any[],
  unitCals: [] as any[],
  events: {} as Record<string, any[]>,
  blocked: new Set<string>(),
  pending: {} as Record<string, { resolve: (v: any) => void; reject: (e: any) => void }>,
  failPages: {} as Record<string, string>,
  meta: { follow: true as any, mgr: true as any, managers: [{ id: 'm1' }] as any },
  calls: [] as Array<{ verb: string; path: string; body?: any }>,
  toasts: [] as string[],
  confirmValue: true,
}));
const ok = (data: any) => ({ type: 'success', data });
// 测试夹具固定在 2026-12，避免随宿主系统业务日漂移而失效。
vi.mock('../utils/calendarGrid', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../utils/calendarGrid')>();
  return {
    ...actual,
    calendarBusinessToday: () => ({ year: 2026, month: 12, day: 10 }),
  };
});
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ verb: 'GET', path });
      if (path === '/calendar/calendar/list/my')
        return Promise.resolve(ok({ my_calendars: H.myCals, unit_calendars: H.unitCals, follow_calendars: [] }));
      if (path === '/calendar/calendar/list/public') return Promise.resolve(ok([]));
      if (path === '/calendar_assemble_control/message/list') return Promise.resolve(ok([]));
      if (path.startsWith('/calendar/event/list/')) {
        const [rawPath, qs] = path.split('?');
        const id = rawPath.split('/').pop() || '';
        const query = new URLSearchParams(qs ?? '');
        const page = Number(query.get('page') ?? '1');
        const size = Number(query.get('size') ?? '100');
        const key = page > 1 ? `${id}#${page}` : id;
        if (H.blocked.has(key)) return new Promise((resolve, reject) => { H.pending[key] = { resolve, reject }; });
        if (H.failPages[key]) return Promise.reject(new Error(H.failPages[key]));
        const norm = (v: unknown) => String(v ?? '').replace(' ', 'T');
        let rows = [...(H.events[id] ?? [])];
        const start = query.get('start_time');
        const end = query.get('end_time');
        if (start) rows = rows.filter((r) => norm(r.start_time ?? r.startTime) >= start.replace(' ', 'T'));
        if (end) rows = rows.filter((r) => norm(r.start_time ?? r.startTime) <= end.replace(' ', 'T'));
        rows.sort((a, b) => norm(a.start_time ?? a.startTime).localeCompare(norm(b.start_time ?? b.startTime)));
        if (query.has('size')) rows = rows.slice((page - 1) * size, page * size);
        return Promise.resolve(ok(rows));
      }
      if (path.includes('/calendar/follow/'))
        return H.meta.follow === 'error' ? Promise.reject(new Error('timeout')) : Promise.resolve(ok({ value: H.meta.follow }));
      if (path.includes('/ismanager/calendar/'))
        return H.meta.mgr === 'error' ? Promise.reject(new Error('timeout')) : Promise.resolve(ok({ value: H.meta.mgr }));
      if (path.includes('/manager/list/with/person/'))
        return H.meta.managers === 'error' ? Promise.reject(new Error('timeout')) : Promise.resolve(ok(H.meta.managers));
      return Promise.resolve(ok(null));
    },
    post: (path: string, body?: any) => {
      H.calls.push({ verb: 'POST', path, body });
      if (path === '/calendar/calendar/remove') {
        H.myCals = H.myCals.filter((c) => String(c.id) !== String(body?.id));
        H.unitCals = H.unitCals.filter((c) => String(c.id) !== String(body?.id));
      }
      return Promise.resolve(ok({ id: 'new-cal' }));
    },
    put: () => Promise.resolve(ok([])),
    delete: () => Promise.resolve(ok({})),
  },
  ApiError: class ApiError extends Error {},
  extractErrorMessage: () => '',
}));
vi.mock('../utils/toast', () => ({
  toast: { success: (m: string) => H.toasts.push(String(m)), error: (m: string) => H.toasts.push(String(m)) },
  confirmMsg: () => Promise.resolve(H.confirmValue),
}));

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) { await nextTick(); await new Promise((r) => setTimeout(r, 0)); }
}
async function mountApp() {
  const { default: View } = await import('./CalendarApp.vue');
  const host = document.createElement('div');
  document.body.appendChild(host);
  const app = createApp(View);
  app.mount(host);
  await flush();
  return { host, unmount: () => { app.unmount(); host.remove(); } };
}
async function click(el: Element | null): Promise<void> {
  if (!el) throw new Error('元素缺失');
  (el as HTMLElement).click();
  await flush();
}
function chip(host: HTMLElement, name: string): Element | null {
  return Array.from(host.querySelectorAll('.cal-chip')).find((c) => c.textContent?.includes(name)) ?? null;
}
function currentMonthLabel(host: HTMLElement): string {
  return host.querySelector('.month-label')?.textContent?.trim() ?? '';
}
async function navigateToMonth(host: HTMLElement, label: string): Promise<void> {
  for (let i = 0; i < 30 && currentMonthLabel(host) !== label; i++) {
    await click(host.querySelector('[aria-label="下一月"]'));
  }
  expect(currentMonthLabel(host)).toBe(label);
}
function dayCell(host: HTMLElement, day: number): Element | null {
  return Array.from(host.querySelectorAll('.day-cell'))
    .filter((c) => !c.classList.contains('otherMonth'))
    .find((c) => c.querySelector('.day-num')?.textContent?.trim() === String(day)) ?? null;
}

beforeEach(() => {
  H.myCals = [{ id: 'A', name: '日历A' }, { id: 'B', name: '日历B' }];
  H.unitCals = [];
  H.events = {};
  H.blocked.clear();
  H.pending = {};
  H.failPages = {};
  H.meta = { follow: true, mgr: true, managers: [{ id: 'm1' }] };
  H.calls = [];
  H.toasts = [];
  H.confirmValue = true;
  document.body.innerHTML = '';
});

describe('CalendarApp 回归：issue 582/583/584/587/588/589/590', () => {
  it('issue-582：我的日历合并单位日历并可点击进入其日程', async () => {
    H.myCals = [];
    H.unitCals = [{ id: 'U', name: '单位日历' }];
    const { host, unmount } = await mountApp();
    expect(chip(host, '单位日历')).not.toBeNull();
    await click(chip(host, '单位日历'));
    expect(H.calls.some((c) => c.path.split('?')[0] === '/calendar/event/list/U')).toBe(true);
    unmount();
  });

  it('issue-583：慢 A 快 B 切换，迟到的 A 事件不得覆盖 B 日程', async () => {
    H.blocked.add('A');
    H.events = { A: [{ id: 'A1', title: '事件A1', start_time: '2026-12-23 11:00', end_time: '2026-12-23 12:00' }], B: [{ id: 'B1', title: '事件B1', start_time: '2026-12-23 11:00', end_time: '2026-12-23 12:00' }] };
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    await click(chip(host, '日历B'));
    H.pending['A']?.resolve(ok(H.events['A']));
    await flush();
    const mgr = host.querySelector('[data-testid="calendar-event-manager"]');
    expect(mgr?.textContent).toContain('事件B1');
    expect(mgr?.textContent).not.toContain('事件A1');
    unmount();
  });

  it('issue-584：改名草稿在切换日历后自动取消，不残留 A 草稿', async () => {
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    await click(host.querySelector('[data-testid="calendar-rename-entry"]'));
    const input = host.querySelector('[data-testid="calendar-rename-form"] input') as HTMLInputElement;
    input.value = 'A 新名称';
    input.dispatchEvent(new Event('input'));
    await flush();
    await click(chip(host, '日历B'));
    expect(host.querySelector('[data-testid="calendar-rename-form"]')).toBeNull();
    unmount();
  });

  it('issue-587：带 Z 时区的跨 UTC+8 午夜事件归属业务日期（月格与当日详情一致）', async () => {
    H.events = { A: [{ id: 'X1', title: '跨午夜事件', start_time: '2026-11-30T17:00:00Z', end_time: '2026-11-30T18:00:00Z' }] };
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    await navigateToMonth(host, '2026年12月');
    await click(dayCell(host, 1));
    expect(host.querySelector('[data-testid="calendar-day-events"]')?.textContent).toContain('跨午夜事件');
    expect(dayCell(host, 1)?.classList.contains('hasEvent')).toBe(true);
    await click(host.querySelector('[aria-label="上一月"]'));
    expect(dayCell(host, 30)?.classList.contains('hasEvent')).toBe(false);
    unmount();
  });

  it('issue-588：结束早于开始的日程被拒绝，不发写入请求', async () => {
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    const form = host.querySelector('[data-testid="calendar-event-form"]') as HTMLFormElement;
    (form.querySelector('[aria-label="日程标题"]') as HTMLInputElement).value = '倒置';
    (form.querySelector('[aria-label="开始时间"]') as HTMLInputElement).value = '2026-12-29T11:00';
    (form.querySelector('[aria-label="结束时间"]') as HTMLInputElement).value = '2026-12-29T10:00';
    form.querySelectorAll('input').forEach((i) => i.dispatchEvent(new Event('input')));
    await flush();
    form.dispatchEvent(new Event('submit', { cancelable: true }));
    await flush();
    expect(H.calls.some((c) => c.verb === 'POST' && c.path === '/calendar/event/create')).toBe(false);
    expect(H.toasts.join('|')).toContain('结束时间不能早于开始时间');
    unmount();
  });

  it('issue-589：删除当前日历成功后清空月格圆点与当日日程', async () => {
    H.myCals = [{ id: 'A', name: '日历A' }];
    H.events = { A: [{ id: 'A1', title: 'A1', start_time: '2026-12-23T11:00', end_time: '2026-12-23T12:00' }] };
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    await navigateToMonth(host, '2026年12月');
    await click(dayCell(host, 23));
    expect(host.querySelector('[data-testid="calendar-day-events"]')?.textContent).toContain('A1');
    await click(host.querySelector('[data-testid="calendar-remove-entry"]'));
    expect(host.querySelector('[data-testid="calendar-event-manager"]')).toBeNull();
    expect(host.querySelector('[data-testid="calendar-day-events"]')?.textContent).toContain('当天暂无日程安排');
    expect(dayCell(host, 23)?.classList.contains('hasEvent')).toBe(false);
    unmount();
  });

  it('issue-590：辅助查询失败显示暂不可用，不伪装成未关注/非管理员/0 人', async () => {
    H.meta = { follow: 'error', mgr: 'error', managers: 'error' };
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    const meta = host.querySelector('.cal-meta')?.textContent ?? '';
    expect(meta).toContain('暂不可用');
    expect(meta).not.toContain('未关注');
    expect(meta).not.toContain('管理员 0 人');
    unmount();
  });
});

describe('issue-586 桌面日历按月区间与自动续页', () => {
  const decEvents = (count: number) =>
    Array.from({ length: count }, (_, i) => ({
      id: `D${i + 1}`,
      title: `12月事件${i + 1}`,
      start_time: `2026-12-${String(Math.floor(i / 4) + 1).padStart(2, '0')}T${String(8 + (i % 4) * 2).padStart(2, '0')}:00`,
      end_time: `2026-12-${String(Math.floor(i / 4) + 1).padStart(2, '0')}T${String(9 + (i % 4) * 2).padStart(2, '0')}:00`,
    }));

  it('issue-586：按可视月传 start_time/end_time/page/size 并自动翻页聚合全部事件', async () => {
    H.events = {
      A: [
        { id: 'NOV', title: '11月事件', start_time: '2026-11-15T09:00', end_time: '2026-11-15T10:00' },
        ...decEvents(101),
        { id: 'JAN', title: '1月事件', start_time: '2027-01-05T09:00', end_time: '2027-01-05T10:00' },
      ],
    };
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    const eventCalls = H.calls.filter((c) => c.path.startsWith('/calendar/event/list/A'));
    expect(eventCalls.length).toBe(2);
    for (const c of eventCalls) {
      const q = new URLSearchParams(c.path.split('?')[1] ?? '');
      expect(q.get('start_time')).toBe('2026-11-30T00:00');
      expect(q.get('end_time')).toBe('2027-01-01T23:59:59');
      expect(q.get('size')).toBe('100');
    }
    expect(new URLSearchParams(eventCalls[0].path.split('?')[1] ?? '').get('page')).toBe('1');
    expect(new URLSearchParams(eventCalls[1].path.split('?')[1] ?? '').get('page')).toBe('2');
    const mgr = host.querySelector('[data-testid="calendar-event-manager"]');
    expect(mgr?.querySelectorAll('.event-card').length).toBe(101);
    expect(mgr?.textContent).not.toContain('11月事件');
    expect(mgr?.textContent).not.toContain('1月事件');
    expect(host.querySelector('[role="alert"]')).toBeNull();
    unmount();
  });

  it('issue-586：换月后按新可视月区间重新拉取并替换日程', async () => {
    H.events = {
      A: [
        { id: 'D1', title: '12月日程', start_time: '2026-12-15T09:00', end_time: '2026-12-15T10:00' },
        { id: 'N1', title: '11月日程', start_time: '2026-11-15T09:00', end_time: '2026-11-15T10:00' },
      ],
    };
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    expect(host.querySelector('[data-testid="calendar-event-manager"]')?.textContent).toContain('12月日程');
    await click(host.querySelector('[aria-label="上一月"]'));
    const novCall = H.calls.filter((c) => c.path.startsWith('/calendar/event/list/A')).at(-1);
    const q = new URLSearchParams(novCall?.path.split('?')[1] ?? '');
    expect(q.get('start_time')).toBe('2026-10-31T00:00');
    expect(q.get('end_time')).toBe('2026-12-01T23:59:59');
    expect(host.querySelector('[data-testid="calendar-event-manager"]')?.textContent).toContain('11月日程');
    expect(host.querySelector('[data-testid="calendar-event-manager"]')?.textContent).not.toContain('12月日程');
    unmount();
  });

  it('issue-586：续页失败保留已加载页并显式报错，不伪装为空日历', async () => {
    H.events = { A: decEvents(100) };
    H.failPages['A#2'] = '第二页服务不可用';
    const { host, unmount } = await mountApp();
    await click(chip(host, '日历A'));
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('第二页服务不可用');
    expect(host.querySelectorAll('[data-testid="calendar-event-manager"] .event-card').length).toBe(100);
    unmount();
  });
});
