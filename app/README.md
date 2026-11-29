# MindCraft

**MindCraft** 是一款使用 Rust、`eframe` / `egui`（`wgpu`）打造的纯本地、高速桌面思维导图应用，原生兼容 `.xmind` 格式，并提供开箱即用的多视图、模板中心与多格式导入导出能力。

## 核心特性

- **原生多标签工作区与访达直开**：支持 `⌘T` 新建、`⌘W` 关闭、`⌘1~9` 切换标签页；支持在 macOS 访达中双击 `.xmind` 直接打开（已运行时自动新建或切至对应标签）；支持可配置间隔的定时自动保存与异常退出恢复。
- **悬浮式 5 标签偏好设置（`⌘,`）**：在首页或编辑器任意位置均可唤出 macOS 风格悬浮设置窗（常规 / 编辑器 / 日历 / 导出 / 快捷键），支持外观模式（跟随系统 / 浅色 / 深色）、滚轮缩放/平移切换、快捷「＋」按钮开关、新建即编辑、默认结构与配色、日历周起始与日期格式、默认任务工期、透明背景 PNG 导出及保存缩略图开关。
- **18 套日常高频模板中心**：覆盖「工作 / 分析 / 学习 / 组织 / 生活」5 大场景，支持分类筛选、关键词搜索、收藏与实时矢量缩略图预览。
- **14 种专业布局与混合结构**：支持思维导图、向右/向左逻辑图、向下/向上组织架构图、向左/向右树状图、向右/向左/双向鱼骨图、水平/垂直时间轴、二维矩阵、树形表格，并支持逐分支独立切换 `structureClass`。
- **纯本地导入与多格式导出**：
  - 导入：现代 `.xmind`、传统 `.xmind` `content.xml`、Markdown、OPML、FreeMind `.mm`。
  - 导出：`.xmind`（Deflate 压缩并自动写入真实 `Thumbnails/thumbnail.png`）、PNG（支持透明背景与 1x/2x/3x 倍率）、SVG、PDF、Markdown、OPML、Word (`.docx`)、Excel (`.xlsx`)、PowerPoint (`.pptx`)。
- **多视图与专业画布交互**：
  - 交互式大纲视图、甘特图视图（任务进度汇总与时间轴拖拽）、全屏演说模式（Pitch Mode）、专注模式计时与字数统计。
  - 框选多选、多选复制/剪切/粘贴、跨分支成组拖放、多行/Markdown 粘贴转子树、Callout 标注、本地图片、超链接与内部跳转、附件、LaTeX 公式、外框/概要、联系线、专区、格式刷、渐细分支与手绘风格。

## 常用快捷键

| 快捷键 | 功能 |
| :--- | :--- |
| `Tab` / `Return` | 新建子主题 / 新建同级主题 |
| `Space` / `⇧Return` | 编辑标题 / 标题内换行 |
| `⌘T` / `⌘W` / `⌘1~9` | 新建 / 关闭 / 切换标签页 |
| `⌘O` / `⌘S` / `⌘,` | 打开 / 保存 / 偏好设置 |
| `⌘F` / `⌘/` / `⌘;` | 全局查找与替换 / 折叠分支 / 聚焦分支 |
| `⌘⌥1` ~ `⌘⌥9` | 批量展开选中分支至指定层级 |
| `⌥↑` / `⌥↓` | 调整同级主题顺序 |
| `Esc` | 退出编辑 / 专注模式 / 甘特图 / 弹窗 |

## 本地下载与安装（macOS Apple Silicon）

可直接在 [GitHub Releases](https://github.com/gnawlrak/MindCraft/releases) 下载 `MindCraft-0.1.0-macos-arm64.dmg`，打开后将 `MindCraft.app` 拖入「应用程序」文件夹。

> **未签名/自签名提示**：由于当前版本未使用 Apple Developer ID 证书公证，首次打开若遇到 macOS「无法验证开发者」提示，在终端执行以下命令移除隔离属性即可正常打开：
> ```zsh
> xattr -cr /Applications/MindCraft.app
> ```

## 本地构建与打包

进入 `app/` 目录：

```zsh
# 运行全部单元测试
cargo test --locked

# 直接运行 Release 版
cargo run --release --locked

# 构建 macOS .app 安装包（Thin LTO + 符号裁剪 + ad-hoc 签名 + UTI 注册）
zsh package.zsh
```

系统中文字体在运行时载入，Lucide 图标字体许可证见 `LUCIDE-LICENSE`。
