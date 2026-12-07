// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var m=document.querySelector('.r7-compare');if(!m)return 'NO_MODAL';return 'MODAL '+JSON.stringify({title:(document.querySelector('.r7-compare-title')||{}).innerText||'',rows:[].slice.call(document.querySelectorAll('.r7-vs-row')).map(function(e){return e.innerText}),star:(document.querySelector('.r7-star')||{}).innerText||'',basis:(document.querySelector('.r7-basis')||{}).innerText||'',actions:[].slice.call(document.querySelectorAll('.r7-actions .r7-btn')).map(function(e){return e.innerText.trim()}),text:m.innerText.slice(0,600)})})()
