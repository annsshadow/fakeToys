---
title: About
description: Stack, scope, and maintenance notes for this docs site.
type: docs
weight: 90
---

# About

Built with **Hugo** and the [OINK](https://oink.pgsty.com/) theme, published via GitHub Pages. Source lives under docs/ in the annsshadow/fakeToys repository.

## Stack

- Hugo 0.172 (Extended), OINK v1.9.0 as a Hugo Module; no Node.js at build time.
- Config: `docs/site/hugo.yaml`; theme dependency: `docs/site/go.mod`.
- Homepage content: `docs/site/data/home/zh.yaml` for Chinese and `docs/site/data/home/en.yaml` for English, kept in sync.
- Project Markdown is mounted directly through `module.mounts`; no files are copied.

## Scope

- Five projects are published, with **PhotoMosaic first**: `photomosaic`, `oa4rust`, `laiyipao`, `augmentor`, `llm-lab`. Together they contain **56 project documents** (including each project `README.md` overview, counted from the actual Markdown files under `docs/projects/`, excluding this index).
- PhotoMosaic is the first project in the homepage cards, top navigation, document index and section ordering.
- Source trees, raw audit data, secret files and environment values are not published.
- Paths like `laiyipao/server/...` refer to the source repository root, not this docs site.

## Local preview

```bash
cd docs/site
hugo server --noBuildLock
```

The production build outputs to `docs/site/public/`, which is gitignored.
