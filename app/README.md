<p align="center">
  <img src="../docs/images/app-icon.png" width="108" height="108" alt="MindCraft icon">
</p>

<h1 align="center">MindCraft</h1>

<p align="center">
  <strong>基于 Rust 与 GPU 渲染的纯本地高速思维导图工作室，原生兼容 <code>.xmind</code> 格式。</strong>
</p>

<p align="center">
  <a href="https://github.com/gnawlrak/MindCraft/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/gnawlrak/MindCraft/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/gnawlrak/MindCraft/releases"><img alt="Latest Release" src="https://img.shields.io/github/v/release/gnawlrak/MindCraft?style=flat-square&color=d9464e"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/Platforms-macOS%20%C2%B7%20Linux%20%C2%B7%20Windows-2b68bf?style=flat-square">
  <img alt="Stack" src="https://img.shields.io/badge/Built%20with-Rust%20%C2%B7%20egui%20%C2%B7%20wgpu-1f2328?style=flat-square">
  <a href="../LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/License-MIT-16816e?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/gnawlrak/MindCraft/releases/latest"><img alt="下载 macOS 版本" src="https://img.shields.io/badge/Download%20for%20macOS-Apple%20Silicon%20DMG-d9464e?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>

<p align="center">
  <a href="../README.md"><b>English README</b></a> ·
  <a href="#核心能力">核心能力</a> ·
  <a href="#界面预览">界面预览</a> ·
  <a href="#下载与安装">下载与安装</a> ·
  <a href="#快捷键">快捷键</a> ·
  <a href="#源码构建">源码构建</a>
</p>

> [!NOTE]
> **纯本地运行、无云端绑定、零遥测上传。** MindCraft 打包体仅 **12 MB**，原生支持打开与保存 `.xmind` 工作簿（自动保留未知字段与附件），并完整适配浅色 / 深色系统外观。

<p align="center">
  <img alt="MindCraft 编辑器主界面" src="../docs/images/hero-editor.png" width="900"><br>
  <sub>MindCraft v0.3.0 编辑器 —— 44pt 统一顶栏、30pt 停靠状态栏、实时画布渲染与双标签页格式检查器</sub>
</p>

---

## 核心能力

- **专业布局与模板中心**：支持思维导图、逻辑图、组织架构图、树形图、鱼骨图、时间轴、二维矩阵、树形表格共 **14 种结构**（支持逐分支独立切换 `structureClass`）；内置 **18 套日常高频模板**（工作 / 分析 / 学习 / 组织 / 生活），支持分类筛选、搜索、收藏与实时缩略图预览。
- **丰富对象与画布交互**：支持框选多选、成组拖放、多行/Markdown 粘贴转子树、Callout 标注、本地图片、超链接与 `xmind:#id` 内部跳转、附件、LaTeX 公式、外框/概要、联系线控制点、专区、格式刷、渐细分支与手绘风格。
- **多视图与演说**：内置交互式大纲视图、甘特图视图（支持真实日期 `MM/DD` 刻度与父任务进度自动汇总）、独立演说侧栏与全屏演说模式（Pitch Mode：与侧栏预览共用主题配色与长宽比、分节页带面包屑、条目逐条或整体出现、演讲者备注、闲置自动隐藏界面与光标）、专注模式计时/字数 HUD。
- **纯本地导入与多格式导出**：
  - 导入：现代 `.xmind`、传统 `content.xml`、Markdown、OPML、FreeMind `.mm`。
  - 导出：`.xmind`（Deflate ZIP 压缩并自动写入真实 `Thumbnails/thumbnail.png`）、PNG（1x/2x/3x 与透明背景开关）、SVG、PDF、Markdown、OPML、Word (`.docx`)、Excel (`.xlsx`)、PowerPoint (`.pptx`)。
- **原生 macOS 体验**：`44pt` 统一顶栏（红绿灯等距居中 + 撤销/重做外露）、多标签工作区（`⌘T` / `⌘W` / `⌘1~9`）、macOS 左侧栏风格设置弹窗（`⌘,`）、全高首页双栏工作台、访达双击 `.xmind` 直接打开（`kAEOpenDocuments`）、系统符号字体回退（`⇧`/`⌥`/`⌘`）、定时自动保存与异常退出恢复。

---

- **自由模式（`.mindcraft`）**：工具栏一键切换为自由画布，任意拖拽主题。自由模式无法保存/导出兼容 Xmind 的 `.xmind`（切换前明确警告），默认保存为自有 `.mindcraft` 格式；可随时切回树形自动排版且不丢内容。
- **Markdown 双向同步**：直接打开 `.md`，保留 YAML frontmatter，`⌘S` 原地回写，外部编辑器修改自动热刷新；标题支持行内富文本（`==高亮==`、`**加粗**`、`` `代码` ``、`{#D9464E|红字}`），备注支持 Markdown 预览。
- **本地文件夹库与批量导出**：挂载本地多级文件夹（面包屑导航），多选导图批量导出 PDF / PNG / SVG / Markdown；PDF 为真矢量多页（中文轮廓化、可自动展开折叠分支），Markdown 导出自动提取图片。

## 界面预览

<table>
  <tr>
    <td width="50%"><img alt="首页资料库与模板中心" src="../docs/images/home-library.png"><br><sub>首页资料库、收藏与 18 套内置模板实时矢量预览</sub></td>
    <td width="50%"><img alt="标记、贴纸与插画侧栏" src="../docs/images/markers-panel.png"><br><sub>标记、自定义贴纸与插画侧栏，支持直接拖拽到节点</sub></td>
  </tr>
  <tr>
    <td width="50%"><img alt="任务日历与演说幻灯片双侧栏" src="../docs/images/task-slide.png"><br><sub>任务日历（可配置周起始日与日期格式）与演说幻灯片预览</sub></td>
    <td width="50%"><img alt="全局查找替换与格式面板" src="../docs/images/search-format.png"><br><sub>全局查找替换（画布高亮筛选）与右侧格式检查器</sub></td>
  </tr>
</table>

---

## 下载与安装

前往 [GitHub Releases](https://github.com/gnawlrak/MindCraft/releases/latest) 下载 `MindCraft-0.3.0-macos-arm64.dmg`，打开后将 `MindCraft.app` 拖入「应用程序」文件夹。

> [!TIP]
> **未签名 / 自签名提示**：由于当前版本未使用 Apple Developer ID 证书公证，首次打开若遇到 macOS「无法验证开发者」提示，在终端执行一次以下命令即可正常打开：
> ```zsh
> xattr -cr /Applications/MindCraft.app
> ```

---

## 快捷键

<details>
<summary>展开常用快捷键列表</summary>

| 快捷键 | 功能 |
| :--- | :--- |
| `Tab` / `Return` | 新建子主题 / 新建同级主题 |
| `Space` / `⇧Return` | 编辑标题 / 标题内换行 |
| `⌘T` / `⌘W` / `⌘1~9` | 新建 / 关闭 / 切换标签页 |
| `⌘O` / `⌘S` / `⌘,` | 打开 / 保存 / 悬浮偏好设置 |
| `⌘F` / `⌘/` / `⌘;` | 全局查找与替换 / 折叠分支 / 聚焦分支 |
| `⌘⌥1` ~ `⌘⌥9` | 批量展开选中分支至指定层级 |
| `⌥↑` / `⌥↓` | 调整同级主题顺序 |
| `⌘⇧[` / `⌘⇧]` | 切换工作表 |
| `Esc` | 退出编辑 / 专注模式 / 甘特图 / 设置弹窗 |

</details>

---

## 源码构建

```zsh
git clone https://github.com/gnawlrak/MindCraft.git
cd MindCraft/app

# 运行全部 164 项单元测试
cargo test --locked

# 运行 Release 版本
cargo run --release --locked

# 构建 macOS .app 安装包（Thin LTO + 符号裁剪 + ad-hoc 签名 + UTI 注册）
zsh package.zsh
```

系统中文字体在运行时载入，Lucide 图标字体许可证见 [`LUCIDE-LICENSE`](LUCIDE-LICENSE)。
