// SPDX-License-Identifier: AGPL-3.0-or-later
/** augmentor 反向别名适配器：只读 AntD token，仅写 --pct-*，不改 --ai-* / AntD 真源。 */
export interface AntDesignLikeToken {
  colorBgBase?: string; colorBgContainer?: string; colorBgElevated?: string;
  colorText?: string; colorTextSecondary?: string; colorTextTertiary?: string;
  colorPrimary?: string; colorPrimaryHover?: string; colorPrimaryText?: string;
  colorPrimaryBg?: string; colorBorder?: string; colorBorderSecondary?: string;
  colorError?: string; colorSuccess?: string; colorWarning?: string; colorInfo?: string;
  borderRadius?: number; [k: string]: unknown;
}
export function pctTokensFromAnt(t: AntDesignLikeToken): Record<string, string> {
  const out: Record<string, string> = {};
  const pairs: [string, unknown][] = [
    ['--pct-bg-base', t.colorBgBase], ['--pct-surface', t.colorBgContainer],
    ['--pct-bg-elevated', t.colorBgElevated], ['--pct-text-primary', t.colorText],
    ['--pct-text-secondary', t.colorTextSecondary], ['--pct-text-tertiary', t.colorTextTertiary],
    ['--pct-accent-fill', t.colorPrimary], ['--pct-accent-hover', t.colorPrimaryHover],
    ['--pct-accent-ink', t.colorPrimaryText], ['--pct-accent-soft', t.colorPrimaryBg],
    ['--pct-border-control', t.colorBorder], ['--pct-border-hairline', t.colorBorderSecondary],
    ['--pct-danger', t.colorError], ['--pct-success', t.colorSuccess],
    ['--pct-warning', t.colorWarning], ['--pct-focus-ring', t.colorInfo],
  ];
  for (const [k, v] of pairs) if (typeof v === 'string' && v) out[k] = v;
  if (typeof t.borderRadius === 'number') out['--pct-radius-md'] = `${t.borderRadius}px`;
  return out;
}
export function applyAugmentorPctTokens(
  t: AntDesignLikeToken, root: HTMLElement = document.documentElement,
): string[] {
  const m = pctTokensFromAnt(t);
  for (const k in m) root.style.setProperty(k, m[k]);
  return Object.keys(m);
}
