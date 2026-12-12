// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { const cta=document.querySelector('.r28-feed-cta'); if(!cta) return JSON.stringify({cta:false}); const r=cta.getBoundingClientRect(); const el=document.elementFromPoint(r.left+r.width/2,r.top+r.height/2); return JSON.stringify({cta:true,text:cta.textContent.trim(),rect:{l:Math.round(r.left),t:Math.round(r.top),w:Math.round(r.width),h:Math.round(r.height)},hit:el?String(el.className||el.tagName).slice(0,60):null}); })()
