// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

(function(){var a=document.activeElement;var links=[].slice.call(document.querySelectorAll(".link,[class*=link]"));var i=links.indexOf(a);return i>=0?("CTA_HIT:"+i+":"+(a.textContent||"").trim().slice(0,20)):"CTA_NO";})()
