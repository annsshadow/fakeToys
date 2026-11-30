// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

JSON.stringify({apiTagHidden:[...document.querySelectorAll('.api-tag')].every(function(e){return getComputedStyle(e).display==='none'}),apiTagCount:document.querySelectorAll('.api-tag').length,url:location.href})