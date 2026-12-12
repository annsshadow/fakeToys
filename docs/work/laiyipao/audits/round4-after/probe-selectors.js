// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

JSON.stringify({url:location.href,title:document.title,classes:[...new Set([...document.querySelectorAll('[class]')].flatMap(function(e){return (e.className||'').split(/\s+/)}).filter(function(c){return /kicker|kpi|r3-|r4-|ai|filter|chip|grid|empty|section/i.test(c)}))].slice(0,60),bodyLen:document.body.innerText.length,bodyHead:document.body.innerText.slice(0,180).replace(/\n/g,' ')})