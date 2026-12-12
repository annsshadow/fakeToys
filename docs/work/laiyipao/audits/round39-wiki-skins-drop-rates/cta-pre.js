// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(() => { try {
  const q=s=>document.querySelector(s); const txt=e=>e?(e.innerText||e.textContent||"").trim():"";
  const sec=q(".r39-skin-mechanics"); const cta=q(".r39-ai-cta a",sec||document);
  return JSON.stringify({hashBefore:location.hash,sectionVisible:!!sec&&sec.offsetParent!==null,
    rowCount:sec?sec.querySelectorAll(".el-table__body tbody tr").length:0,
    ctaText:txt(cta),ctaHref:cta?cta.getAttribute("href"):null,ctaVisible:!!cta&&cta.offsetParent!==null,err:null});
}catch(e){return JSON.stringify({error:String(e)})}})()
