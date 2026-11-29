# 路径

- 主题宽度：`topic_inspector.rs:width_digits` 先截去粘贴值的小数，上下键每次调整 1 PX；`Editor::topic_width` 将数值四舍五入、下限设为 1，写入 `customWidth`，由 `canvas.rs` 绘制。「适应」检查整个选区，一次撤销恢复所有宽度。
  画布把所选主题的实测宽度传给侧栏：宽度不一致时输入框留空；相同且全部自动时仅显示提示值。

- 专区：`command_bar` → `Editor::begin_zone` → `show_zone_map` → `zones::paint` 提供画布变换及自由分支边界 → `zone_controls` → `sheet.zones`。点击标题编辑，移除不删除成员，撤销恢复整张工作表。

- 调整概要：`Canvas::summary_controls` 按所选概要覆盖的分支边界拾取端点，预览与文档分开。松手发送 `ResizeSummary`，由 `Editor::apply` 校验父级、范围与 `topicId`，仅修改关联描述的 `range`，有效修改只记一次历史。
  双侧图用原范围的两个端点判断可拖区间：全在一侧时限于该侧，已经跨侧时允许使用全部可见同级。

- 概要：`Editor::structure` → `structures::insert_selected_summaries` 按父级拆连续段；单选为父级上的 `(i,i)`。整组选中新概要并记一次历史，重复范围不写历史。`delete_selection` 负责明确删除标签、范围与相关联系线。`canvas::hit_summary` 和 `draw_summaries` 共用括线几何；主题矩形优先。

- 清除任务日期：日历 → `task_sidebar.rs::patch_task` → 同时清除开始与截止日期，保留数值工期；每次修改任务时补正非数值进度及工期。

- 侧栏：工具栏 / ⌘F → 左或右面板状态 → `interface.rs::inspector` 先保留两边宽度 → 余下空间布局工具栏及画布。查找可定位其他工作表；应用标记/格式和替换内容写入工作簿历史；`Document::save` 保留未编辑的附带文件。

- 选中主题调整字号：`Editor::resize_titles` 按每个主题路径分别解析样式及主题继承值，`patch_each_property` 一次记录整组选区的修改。

- 画布、键盘和大纲更新 `Editor::selection`，`selected` 指定活动主题。选区本身不写入工作簿；历史快照同时保留活动主题和成员。批量删除先验证顶层分支与范围保护，再一次性记入历史。

- 分层展开：`Editor::keys` → `fold_to_level`，按选择顺序，以每个所选主题为第 0 层，只遍历 attached 子树，在指定层停止。重叠位置以后一次访问为准；最终状态有变化才记一次撤销。

- 键盘选题滚动：`reveal_keyboard_selection` 将可见区转换成导图单位，`reveal_delta` 在每侧预留该轴的 5%（至少 20 导图单位）；任一轴放不下时双轴居中。

- 快捷加号：`Canvas::show` 用同一组屏幕矩形绘制和命中按钮，返回 `Child` / `Sibling`，沿用键盘插入和撤销。

- 循环切换画布：`Editor::keys` → `activate_sheet`；导航不写入工作簿历史。

- 适应画布：`Canvas::fit` → 下一帧 `Canvas::show` 按可用区域、内容边界及每边 10 点计算连续缩放并居中。打开工作表另有初始视图规则。

- 打开：`Workspace::dispatch` 或 `Editor::load` → `Document::open` → 当前工作表。
- 编辑：键盘或 `Canvas::show` 返回动作 → `Editor::apply` → 工作表中的 JSON；历史快照不包含重复的附件数据。
- 保存：`Editor::save` → `export::to_thumbnail_png` 生成缩略图 → `Document::save_with_thumbnail`（Deflate 压缩写入 `content.json` / `manifest.json` 与 `Thumbnails/thumbnail.png`）→ 临时归档替换目的文件 → `Workspace` 刷新资料库预览缓存。
- 访达打开：`NSAppleEventManager` (`kAEOpenDocuments`) → `macos_window::decode_file_url` / `push_open_file` → `Workspace::update` 消费队列并按已打开/新标签规则打开 `.xmind`。
- 偏好设置：`⌘,` / 首页「设置」/ 编辑器「偏好设置…」 → `SettingsModal` 悬浮弹窗（Esc/点外部遮罩/⌘W 关闭） → `AppSettings` 实时同步至所有标签页、`Canvas`、`task_sidebar` 与 `export` 并持久化。
- 自由主题插入同级：`Editor::insert` → `Canvas::floating_sibling_position` 按当前画布重新测量可见分支 → `Action::Float`。坐标使用导图单位，与窗口缩放无关。
- 截图：`Editor::finish_frame` 请求视口截图，保存真正渲染的像素后退出。
- 键盘：连续插入只更新选择；`navigation.rs` 从当前局部布局找方向目标。`Canvas::show` 在标题输入收到本帧文本或 IME 确认后才提交待保存内容。
- 拖动：`Canvas::show` 解析修饰键和落点 → `Editor::apply` 单次变更并记入历史；`duplicate.rs` 为副本重建 ID 及内部引用。
