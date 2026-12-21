// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { SiteAdapter } from "../types.js";
import { agentrouterAdapter } from "./agentrouter.js";
import { xingchiAdapter } from "./xingchi.js";

/** 所有已注册的站点适配器 */
export const adapters: SiteAdapter[] = [
  agentrouterAdapter,
  xingchiAdapter,
];

export function getAdapter(siteId: string): SiteAdapter | undefined {
  return adapters.find((a) => a.id === siteId);
}
