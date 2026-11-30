# 当前状态

已完成 MindCraft 图标迁移、开源发布文档与工程规范整理，以及本地桌面端全量功能实现：
- **P0 基础交互与读写**：框选多选、多行/Markdown 粘贴转树、多选复制/剪切/粘贴与组拖拽、纯本地导出（PNG/SVG/PDF/Markdown/OPML/DOCX/XLSX/PPTX，含透明背景 PNG）、导入（Markdown/OPML/FreeMind/旧版 `.xmind` `content.xml`）、工作表副本/移动/删除、`Info.plist` UTI 关联与访达双击直开、Deflate ZIP 压缩、保存自动生成缩略图、定时自动保存。
- **P1-A 专业布局**：14 种布局与逐分支混合 `structureClass` 支持。
- **P1-B 对象与细节**：Callout 标注、本地图片/超链接/附件、LaTeX 公式、扩展形状与外框、联系线控制点与标题编辑、专区缩放折叠与配色、系统字体选择、格式刷、下钻聚焦横幅。
- **P2 高级视图与体验**：全屏演说模式（Pitch Mode）、甘特图与任务汇总、交互式大纲、渐细/手绘线条、画布高亮筛选、全局深浅色模式（默认跟随系统并覆盖主页与编辑器）、悬浮式 5 标签偏好设置弹窗（常规/编辑器/日历/导出/快捷键）、18 套日常全场景模板中心（含分类筛选/收藏/实时预览）、概要节点「＋」添加子主题、统一美化下拉/右键菜单、macOS 红绿灯窗口按钮与主页侧栏同心对齐、专注模式计时/字数 HUD、多文档标签页（`⌘W`/`⌘1~9`/`⌘,`）。
- **拖拽换序**：同级之间的空隙整段都算插入区（`Map` 命中 → 同列最近兄弟，横向 ±24pt），近失不再 `Detach`（需离所有主题 ≥28pt），拖拽靠近画布边缘自动滚动（`edge = 46.0`，二次方牵引），起拖阈值 2pt → 4pt；提示沿用既有蓝线（插入点）与青绿描边（新父级）。

全部 163 项单元测试通过（`cargo test --locked`），Release 打包（`zsh package.zsh`）及 `codesign --verify --strict MindCraft.app` 验签通过。

## 演说播放器重写（最新）
- `app/src/pitch.rs` 重写为演示级播放器：调色板与侧栏预览共用 `editor::slide_sidebar::palette`（7 套 `slide-appearance` 全支持），按 `slide-aspect-ratio` 做 letterbox（垫色 = 主题底色 ×0.9 浅 / ×0.45 深），带祖先面包屑、`Section`/`Content` 两种版式、`all-at-once` 与逐条揭示、封面（标题+副标题+议程+根备注）。
- 字号随舞台高度缩放（`stage.height()/720`，夹在 `0.55..2.4`），条目按 30/26/22/18 起算并 ×0.92 收缩到适配或 12pt。
- 交互：`空格/→/↓/PageDown/Enter` 前进、`←/↑/PageUp/Backspace` 后退、`Home/End` 首尾、`N` 备注、`F` 全屏、`H`/`?` 提示、`Esc` 退出；点击前进、右键后退；闲置 2.2s 后界面淡出并隐藏光标；底部有进度线、页码与键位提示，备注开启时 HUD 上移。
- 修掉两处老问题：封面首按空格只改数字不动画面；第 11+ 条内容被 `if idx > 9 { break }` 静默丢弃。
- 截图入口：`--panel pitch`、`--panel pitch:<slide>`、`--panel pitch:<slide>:<revealed>`、后缀 `-notes`；`interface.rs` 的 pitch 分支现在会继续调用 `finish_frame`，否则 `--screenshot` 永不落盘。
- 证据：`app/shots/pitch/{01-cover,02-content,03-notes,04-section,05-content-full,06-default-cover,07-default-content,08-aspect-16x9,09-slide-sidebar}.png`；非演说画面与改动前逐像素 `changed=0/3,587,200`。

## v0.3.0 发布与 M1–M4 痛点攻坚（最新）
- **M1（性能与无痛导出）**：`LayoutCache` 布局缓存（平移/缩放 0 重排）、矢量多页 PDF 导出（`pdf_export.rs`，FlateDecode 压缩 + 中英文轮廓矢量化）、导出时自动展开折叠分支（`export_expand_folded`）、Markdown 导出自动解包图片至 `<stem>_assets/`、Home 首页多选批量导出（PDF/PNG/SVG/MD）。
- **M2（自由模式与增强联系线）**：自由排版模式开关与显式警告弹窗（禁止导出 `.xmind`，默认自有 `.mindcraft` 格式，可无损切回树形布局）；联系线支持 `curve` / `straight` / `elbow` 路由、实虚点线型、双向箭头端点及翻转/重置。
- **M3（多级目录与双向 Markdown 同步）**：Home 侧边栏支持本地多级目录树挂载与面包屑导航；外部 `.md` 文件双向实时同步（`md_sync.rs`，保留 YAML frontmatter、1 秒外部变更轮询与冲突弹窗）。
- **M4（内联富文本与跨平台对齐）**：主题内联富文本语法（`==高亮==`、`**加粗**`、`*斜体*`、`~~删除线~~`、`` `代码` ``、`{#hex|颜色}`）与备注面板 Markdown 实时预览（`rich_text.rs`）；修复 Windows / Linux 布局与快捷键差异，补齐 `.github/workflows/{ci,release}.yml` 跨平台构建与发布流水线。
- **发布与本地安装**：PR #7 合入 `main`（`9a712fb`），发布 `v0.3.0`（build 5）及 `MindCraft-0.3.0-macos-arm64.dmg`；本地 `main` 已同步且 `163 passed; 0 failed`，`/Applications/MindCraft.app` 已就地更新至 `0.3.0`（build 5）。

## 灵活自由主题开关上移到工具栏（最新）
- `灵活自由主题`（`floatingTopicFlexible`）现在在 44pt 工具栏 `自由模式` 旁有独立开关（Lucide `move`，`\u{e124}`），画布检查器里的同名开关继续有效；两者读同一 sheet 键，不会出现状态漂移。
- 切换时由 `Editor::toggle_floating_flexible()`（`map_inspector.rs`）写入 `true` / 删除键值，并调用 `Editor::notice()` 记录 `(文案, Instant)`；`Editor::canvas_notice()` 在工具栏下方绘制珊瑚色描边的警告条（`注意` 标题 + 说明 + 关闭按钮），停留 9 秒——没有复用底部 3 秒 toast，因为这条开关改变的是主题能落在哪。
- 验证：`cargo test --locked` **164 passed, 0 failed**（`interface::chrome_tests::the_flexible_floating_toggle_sits_in_the_toolbar_and_warns_when_flipped` 对删按钮、改标题、删后果描述三种变异均失败）；`cargo clippy --all-targets` 0 errors。
- 证据：`app/shots/polish/toolbar-{off,on}.png`（关闭 / 开启态）、`app/shots/polish/toolbar-notice{,-on}.png`（警告条两种文案）。

## 评审收尾（最新）
- 用 `open-code-review` 审 `origin/main..HEAD`（`ocr_review.sh --from origin/main --to HEAD --effort medium`），在 `app/src/canvas.rs` 报出三条，逐条核对后**全部成立**：笔刷线宽单位（`stroke.width` 已乘过 `v.z`，笔刷又按地图单位乘一次 ⇒ 缩放时粗两次）、层叠避让只量主题自身而非整棵子树、手绘边框把 `border-line-pattern` 吃掉。
- 三条都改掉，并且每条都有守卫测试：把修复还原就会失败（`tapered_branches_thicken_once_per_zoom_level` 经 `draw_edges` 在 z=1 与 z=2 量网格宽度、`settling_keeps_whole_subtrees_apart_not_just_the_topics`、`hand_drawn_borders_keep_their_line_pattern` 断言没有一笔绕完整个主题）。
- `cargo test --locked` **168 passed, 0 failed**；clippy 0 error；100% 缩放的画面与上一轮逐像素相同，改动只在放大时可见。

