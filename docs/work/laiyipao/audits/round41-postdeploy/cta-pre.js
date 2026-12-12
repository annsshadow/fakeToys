// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { const a=document.querySelector('.r41-ai-cta a'); return JSON.stringify({hash:location.hash,ctaHref:a?a.getAttribute('href'):null,ctaText:a?a.innerText.trim():null,sectionVisible:!!document.querySelector('.r41-chapter-mechanics')}); })()