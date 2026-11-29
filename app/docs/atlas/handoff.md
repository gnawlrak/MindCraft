# 当前状态

已完成 MindCraft 图标迁移、开源发布文档与工程规范整理，以及本地桌面端全量功能实现：
- **P0 基础交互与读写**：框选多选、多行/Markdown 粘贴转树、多选复制/剪切/粘贴与组拖拽、纯本地导出（PNG/SVG/PDF/Markdown/OPML/DOCX/XLSX/PPTX，含透明背景 PNG）、导入（Markdown/OPML/FreeMind/旧版 `.xmind` `content.xml`）、工作表副本/移动/删除、`Info.plist` UTI 关联与访达双击直开、Deflate ZIP 压缩、保存自动生成缩略图、定时自动保存。
- **P1-A 专业布局**：14 种布局与逐分支混合 `structureClass` 支持。
- **P1-B 对象与细节**：Callout 标注、本地图片/超链接/附件、LaTeX 公式、扩展形状与外框、联系线控制点与标题编辑、专区缩放折叠与配色、系统字体选择、格式刷、下钻聚焦横幅。
- **P2 高级视图与体验**：全屏演说模式（Pitch Mode）、甘特图与任务汇总、交互式大纲、渐细/手绘线条、画布高亮筛选、全局深浅色模式（默认跟随系统并覆盖主页与编辑器）、悬浮式 5 标签偏好设置弹窗（常规/编辑器/日历/导出/快捷键）、18 套日常全场景模板中心（含分类筛选/收藏/实时预览）、概要节点「＋」添加子主题、统一美化下拉/右键菜单、macOS 红绿灯窗口按钮与主页侧栏同心对齐、专注模式计时/字数 HUD、多文档标签页（`⌘W`/`⌘1~9`/`⌘,`）。

全部 125 项单元测试通过（`cargo test --locked`），Release 打包（`zsh package.zsh`）及 `codesign --verify --strict MindCraft.app` 验签通过。
