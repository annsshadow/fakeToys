// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { createSSRApp } from 'vue'
import App from './App.vue'
import { createPinia } from 'pinia'
import { ariaNative } from './directives/ariaNative'

export function createApp() {
  const app = createSSRApp(App)
  app.use(createPinia())
  app.directive('aria-native', ariaNative)
  return { app }
}
