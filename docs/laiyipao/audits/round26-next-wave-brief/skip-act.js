// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { const s=[...document.querySelectorAll('.btn')].find(b=>b.textContent.includes('全部不要了')); if(s){s.click();return 'SKIP'} return 'NONE' })()