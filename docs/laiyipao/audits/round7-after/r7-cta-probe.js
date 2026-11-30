// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var b=document.body.innerText;var cta=[].slice.call(document.querySelectorAll('.r7-btn.primary')).find(function(x){return (x.innerText||'').indexOf('收益对比')>=0});var r7=document.querySelectorAll('.r7-impact').length;var g=cta?cta.getBoundingClientRect():null;return 'R7IMPACT='+r7+' CTA='+(!!cta)+'XY='+(g?Math.round(g.x+g.width/2)+','+Math.round(g.y+g.height/2):'-')+' TEXT='+(cta?cta.innerText.slice(0,40):'-')+' HASDATA='+(b.indexOf('真实收益预估')>=0)})()
