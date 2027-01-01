// SPDX-License-Identifier: AGPL-3.0-or-later
import './theme-init.js';

const api = globalThis.PctTheme;
export const {
  PROTOCOL, VERSION, STORAGE_KEY, THEMES, SCENES,
  applyTheme, readTheme,
  prefersReducedMotion, prefersReducedTransparency, supportsBackdropFilter,
  createThemeSync,
} = api;
export default api;
