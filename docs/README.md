# fakeToys 文档站（Hugo + OINK）

本站由 [Hugo](https://gohugo.io/) 与 [OINK](https://oink.pgsty.com/) 主题驱动，替代原先的 MkDocs Material 发布流程。

## 目录来源

五个子项目的 Markdown 文档通过 `docs/site/hugo.yaml` 里的 `module.mounts` 直接挂载，源文件归位在 `docs/projects/<project>/`，不复制。下表按站点总览顺序排列（**PhotoMosaic 第一**），文档数为各项目目录内已发布 `.md` 实数、含各项目 README 总览，五项目合计 **56 篇**：

| 项目 | 源目录 | 站点路径 | 文档数（含 README） |
| --- | --- | --- | --- |
| PhotoMosaic | `docs/projects/photomosaic/` | `/photomosaic/` | 3 |
| OA4Rust | `docs/projects/oa4rust/` | `/oa4rust/` | 11 |
| 来一炮 | `docs/projects/laiyipao/` | `/laiyipao/` | 16 |
| Augmentor | `docs/projects/augmentor/` | `/augmentor/` | 13 |
| LLM 实验 | `docs/projects/llm-lab/` | `/llm-lab/` | 13 |

首页、关于页、首页数据块与样式在 `docs/site/content/`、`docs/site/data/home/`、`docs/site/assets/css/`。

laiyipao 的 `audits/round*/` 与 `audits/baseline-*/` 逐轮审计/基线报告**只保留在仓库，不进入站点构建**；常规审计（`audits/*.md`）与 `PROGRESS.md` 仍会发布。规则在 `docs/site/hugo.yaml` 的 laiyipao mount `files` 中，用放在列表最前的否定模式实现。

## 本地预览

需要 Hugo >= 0.172.0 Extended 与 Go >= 1.27.4（OINK 是 Hugo Module，会自动下载）：

```bash
cd docs/site
hugo server --noBuildLock
```

Windows / DSH 环境若遇到文件锁或路径权限问题，可在 `docs/site/` 同级临时目录构建验证，或先预创建 `public/` 与 `resources/` 目录再构建。

## 生产构建

```bash
cd docs/site
hugo --noBuildLock --cleanDestinationDir --gc --minify --environment production
```

产物在 `docs/site/public/`（已加入 `.gitignore`）。

## 模板覆盖

`docs/site/layouts/` 覆盖 OINK 的两个局部模板：`_partials/page-title.html` 在没有 frontmatter 的页面上不输出空 `<h1>`；`_partials/shell/sidebar-node.html` 在 `linkTitle` 缺失时从正文首个 `<h1>` 取侧边栏标签。这样挂载的五个项目原始 Markdown 无需批量加 frontmatter。

## 发布

push 到 `main` 分支时，`.github/workflows/docs.yml` 会构建并发布到 GitHub Pages；也支持在 Actions 页手动触发。发布前会校验五个项目栏目页面均存在、首页第一张项目卡片是 PhotoMosaic，并检查栏目索引卡片与侧栏标签/标题正常渲染。
