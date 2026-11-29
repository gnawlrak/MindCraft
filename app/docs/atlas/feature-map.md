# 功能

- **导入与导出**：`src/import.rs` 支持 Markdown、OPML、FreeMind `.mm` 与传统 Xmind 8 `content.xml`；`src/export.rs` 纯本地导出 PNG、SVG、PDF、Markdown、OPML、DOCX、XLSX、PPTX。
- **多标签、快捷键与自动保存**：`src/workspace.rs` 支持多文档标签页、`⌘T` 新建、`⌘W` 关闭、`⌘1~9` 切换、`⌘,` 打开偏好设置，以及访达双击 `.xmind` 直接打开（已运行则新建/切换标签页）；`src/recovery.rs` 提供定时自动保存快照；`src/document.rs` 保存时使用 ZIP Deflate 压缩并自动写入 `Thumbnails/thumbnail.png` 真实缩略图。
- **14 种专业布局与混合结构**：`src/layouts.rs` 与 `src/canvas.rs` 实现思维导图、逻辑图、组织图、树状图、鱼骨图、时间轴、矩阵与树形表格，支持单分支独立切换 `structureClass`。
- **富媒体、公式与标注**：`src/canvas.rs` 与 `src/math.rs` 支持 Callout 标注、本地图片尺寸与对齐、超链接与内部跳转、附件、LaTeX 公式与扩展形状；`src/topic_inspector.rs` 与 `src/interface.rs` 提供系统字体选择、丰富右键菜单与格式刷。
- **模板中心与日常覆盖**：`src/templates.rs` 与 `src/library.rs` 提供 18 套高频日常模板（工作/分析/学习/组织/生活），支持分类筛选、搜索、收藏、实时缩略图预览及一键创建。
- **画布风格、外观与偏好设置**：`src/canvas.rs`、`src/map_inspector.rs`、`src/search_sidebar.rs` 与 `src/settings.rs` 支持渐细分支线、手绘风格、画布高亮筛选、跟随系统的全局深浅色模式，以及悬浮式 5 标签设置弹窗（外观/自动保存/滚轮缩放/快捷加号/新建即编辑/默认结构与配色/日历周起始与日期格式/默认工期/PNG 透明背景与倍率/保存缩略图开关/快捷键速查）。
- **概要与交互式菜单**：选中概要节点同样显示蓝色「＋」子主题添加按钮；`src/interface.rs` 提供统一圆角图标+快捷键风格的下拉菜单与右键菜单。
- **大纲、甘特图与全屏演说**：`src/outliner.rs` 支持缩进/升级/排序；`src/gantt.rs` 支持任务时间轴与父任务自动汇总；`src/pitch.rs` 提供全屏演说与逐条揭示；专注模式提供计时与字数 HUD。
- **画布检查器与双侧栏**：`src/map_inspector.rs`、`src/format_sidebar.rs`、`src/slide_sidebar.rs`、`src/marker_sidebar.rs`、`src/search_sidebar.rs`、`src/task_sidebar.rs`、`src/custom_markers.rs`。
- **多选、框选与组拖拽**：`src/canvas.rs` 与 `src/editor.rs` 支持框选、多选复制/剪切/粘贴、多行/Markdown 粘贴转树、跨分支组拖拽与下钻聚焦。
