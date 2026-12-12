// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var body=document.body.innerText;var aiCards=[].slice.call(document.querySelectorAll('.r6-rec,.r3-ai,.r7-impact')).map(function(e){return (e.className||'')+'::'+(e.innerText||'').slice(0,200)});var cta=[].slice.call(document.querySelectorAll('[role=button],.r7-btn')).map(function(e){return e.innerText});return 'STATE '+JSON.stringify({url:location.href,hasToken:!!localStorage.getItem('lyp_token'),noHistory:body.indexOf('NO_HISTORY')>=0,realHeadline:body.indexOf('场均击杀')>=0,cards:aiCards,cta:cta.slice(0,10)})})()
