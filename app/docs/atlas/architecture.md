# 结构

格式面板的固定页头、标签和每页独立滚动由 `format_sidebar.rs` 管理。`topic_inspector.rs` 使用画布上一帧选中图形的实测宽度、字号、字体和颜色；`slide_sidebar.rs` 读取当前主题生成预览并可启动全屏演说；`map_inspector.rs` 编辑当前工作表设置（含渐细分支、手绘风格等）。

`editor::zones` 读写工作表的 `zones`，在 `canvas.rs` 已测量主题之后、绘制连线之前画专区背景与缩放/折叠控制点。Git 位于工作区顶层，Rust 工程在 `app/`。

编辑器拥有两个独立状态 `LeftPanel` 与 `Panel`。各侧栏模块是 `editor.rs` 的子模块，复用选区与工作簿历史；新插入的图片与附件资源由 `Document` 持有，保存时只写仍被工作簿引用的部分。

核心模块分工：
- `main.rs` & `macos_window.rs`：创建原生窗口并内嵌 `packaging/icon_128.rgba` 作为窗口图标，在 macOS 上将红绿灯窗口按钮对齐到首页侧栏卡片左上角内侧，并通过 `NSAppleEventManager` (`kAEOpenDocuments`) 接收访达双击或「打开方式」传入的 `.xmind` 文件。
- `workspace.rs`：管理首页、多文档标签页（`tabs`、`⌘W`/`⌘1~9`）、`⌘,` 偏好设置快捷键、访达文件队列分发与编辑器切换。
- `library.rs`、`templates.rs` & `settings.rs`：管理本应用的本地最近文件、收藏、18 套分类模板库、实时预览，以及可悬浮在首页和编辑器之上的 5 标签页偏好设置弹窗（`SettingsModal`：常规 / 编辑器 / 日历 / 导出 / 快捷键）。
- `editor.rs`：持有工作簿、当前画布、多选、下钻作用域、撤销栈与快捷键分发。
- `interface.rs`：绘制窗口控件、浮动工具栏、大纲/甘特/演说视图入口与深色模式主题切换。
- `canvas.rs` & `layouts.rs`：负责 14 种专业布局、逐分支混合结构、命中测试、框选、渐细/手绘线条与绘制。
- `document.rs`、`import.rs`、`export.rs`、`recovery.rs`：管理 `.xmind` ZIP 读写、多格式导入导出与自动保存恢复。
- `structures.rs`、`math.rs`、`gantt.rs`、`outliner.rs`、`pitch.rs`：分别负责外框/概要/任务标记、LaTeX 公式排版、甘特图、交互式大纲与全屏演说模式。
- `packaging/`：存放 `Info.plist`（含 `CFBundleDocumentTypes`）与 MindCraft 应用图标资源（`AppIcon.icns`、`Assets.car`、`icon_128.rgba`、`AppIcon.icon`），由 `package.zsh` 打入 `MindCraft.app/Contents/Resources/`。
