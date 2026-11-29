use crate::document::{sheet, topic, Document};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    All,
    Work,
    Analysis,
    Study,
    Org,
    Life,
}

impl Category {
    pub const FILTERS: &'static [Self] = &[
        Self::All,
        Self::Work,
        Self::Analysis,
        Self::Study,
        Self::Org,
        Self::Life,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Work => "工作",
            Self::Analysis => "分析",
            Self::Study => "学习",
            Self::Org => "组织",
            Self::Life => "生活",
        }
    }
}

pub struct TemplateSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub structure_label: &'static str,
    pub keywords: &'static str,
}

pub const ALL: &[TemplateSpec] = &[
    TemplateSpec { id: "project-plan", name: "项目全周期规划", category: Category::Work, structure_label: "逻辑图", keywords: "项目 排期 里程碑 风险 交付" },
    TemplateSpec { id: "meeting-notes", name: "会议纪要与行动项", category: Category::Work, structure_label: "树形表格", keywords: "会议 纪要 议题 待办 结论" },
    TemplateSpec { id: "okr-plan", name: "季度 OKR 目标拆解", category: Category::Work, structure_label: "逻辑图", keywords: "OKR 目标 关键结果 KPI 季度" },
    TemplateSpec { id: "weekly-review", name: "周报与工作复盘", category: Category::Work, structure_label: "树状图", keywords: "周报 总结 复盘 下周 计划" },
    TemplateSpec { id: "product-prd", name: "产品需求 PRD 梳理", category: Category::Work, structure_label: "思维导图", keywords: "需求 产品 PRD 功能 验收" },
    TemplateSpec { id: "roadmap-timeline", name: "产品发布路线图", category: Category::Work, structure_label: "时间轴", keywords: "路线图 roadmap 版本 迭代 发布" },
    TemplateSpec { id: "fishbone-rca", name: "鱼骨图根因分析", category: Category::Analysis, structure_label: "鱼骨图", keywords: "鱼骨图 因果 问题 排查 6M" },
    TemplateSpec { id: "swot-matrix", name: "SWOT 战略矩阵", category: Category::Analysis, structure_label: "矩阵", keywords: "SWOT 优势 劣势 机会 威胁 战略" },
    TemplateSpec { id: "decision-compare", name: "多方案对比决策", category: Category::Analysis, structure_label: "思维导图", keywords: "决策 对比 选型 利弊 方案" },
    TemplateSpec { id: "brainstorm", name: "头脑风暴发散图", category: Category::Analysis, structure_label: "思维导图", keywords: "脑暴 创意 发散 灵感 选题" },
    TemplateSpec { id: "reading-notes", name: "深度读书笔记", category: Category::Study, structure_label: "思维导图", keywords: "读书 笔记 书摘 思考 行动" },
    TemplateSpec { id: "study-outline", name: "课程与考试复习", category: Category::Study, structure_label: "树状图", keywords: "学习 复习 考试 考点 错题" },
    TemplateSpec { id: "research-paper", name: "论文与技术调研", category: Category::Study, structure_label: "逻辑图", keywords: "论文 调研 文献 实验 结论" },
    TemplateSpec { id: "pkm-map", name: "个人知识体系", category: Category::Study, structure_label: "思维导图", keywords: "知识库 PKM 体系 领域 输出" },
    TemplateSpec { id: "org-chart", name: "团队组织架构图", category: Category::Org, structure_label: "组织图", keywords: "组织 架构 部门 岗位 汇报" },
    TemplateSpec { id: "career-growth", name: "个人职业成长规划", category: Category::Org, structure_label: "垂直时间轴", keywords: "职业 规划 成长 技能 晋升" },
    TemplateSpec { id: "travel-plan", name: "旅行攻略与行程", category: Category::Life, structure_label: "思维导图", keywords: "旅行 出行 行程 预算 清单" },
    TemplateSpec { id: "annual-plan", name: "年度计划与习惯", category: Category::Life, structure_label: "思维导图", keywords: "年度 目标 习惯 健康 财务" },
];

pub fn spec(id: &str) -> Option<&'static TemplateSpec> {
    ALL.iter().find(|t| t.id == id)
}

fn node(title: &str, kids: &[&str]) -> Value {
    let mut t = topic(title);
    if !kids.is_empty() {
        t["children"]["attached"] = Value::Array(kids.iter().map(|k| topic(k)).collect());
    }
    t
}

fn node_tree(title: &str, branches: &[(&str, &[&str])]) -> Value {
    let mut t = topic(title);
    if !branches.is_empty() {
        t["children"]["attached"] = Value::Array(
            branches.iter().map(|(sub, leaves)| node(sub, leaves)).collect(),
        );
    }
    t
}

fn with_task(mut t: Value, progress: f64, priority: Option<u64>) -> Value {
    let mut content = serde_json::Map::new();
    content.insert("progress".into(), json!(progress));
    if let Some(p) = priority {
        content.insert("priority".into(), json!(p));
    }
    t["extensions"] = json!([{"provider": "org.xmind.ui.task", "content": Value::Object(content)}]);
    t
}

fn with_labels(mut t: Value, labels: &[&str]) -> Value {
    t["labels"] = json!(labels);
    t
}

fn set_palette(s: &mut Value, colors: &str) {
    s["style"]["properties"]["multi-line-colors"] = json!(colors);
}

fn add_summary(root: &mut Value, range: &str, title: &str) {
    let sum_topic = topic(title);
    let tid = sum_topic["id"].as_str().unwrap_or("").to_owned();
    let sid = format!("sum-{}", tid);
    if let Some(arr) = root["summaries"].as_array_mut() {
        arr.push(json!({"id": sid, "topicId": tid, "range": range}));
    } else {
        root["summaries"] = json!([{"id": sid, "topicId": tid, "range": range}]);
    }
    if let Some(arr) = root["children"]["summary"].as_array_mut() {
        arr.push(sum_topic);
    } else {
        root["children"]["summary"] = json!([sum_topic]);
    }
}

fn add_boundary(root: &mut Value, range: &str, title: &str) {
    let bid = format!("bd-{}", root["id"].as_str().unwrap_or("r"));
    let item = json!({"id": bid, "range": range, "title": title});
    if let Some(arr) = root["boundaries"].as_array_mut() {
        arr.push(item);
    } else {
        root["boundaries"] = json!([item]);
    }
}

fn add_callout(t: &mut Value, text: &str) {
    t["children"]["callout"] = json!([topic(text)]);
}

pub fn build(id: &str) -> Option<Document> {
    let s_meta = spec(id)?;
    let mut s = sheet(s_meta.name);
    let root = &mut s["rootTopic"];

    match id {
        "project-plan" => {
            root["title"] = json!("新项目全周期规划");
            root["structureClass"] = json!("org.xmind.ui.logic.right");
            root["children"]["attached"] = json!([
                with_task(node("立项与调研", &["需求背景确认", "干系人对齐", "立项评审"]), 1.0, Some(1)),
                with_task(node("方案与设计", &["架构与技术选型", "交互原型定稿", "排期与资源评估"]), 0.6, Some(1)),
                with_task(node("研发与联调", &["核心模块开发", "前后端联调", "自动化测试"]), 0.25, Some(2)),
                with_task(node("上线与复盘", &["灰度发布", "监控告警", "项目复盘文档"]), 0.0, None),
            ]);
            add_boundary(root, "(0,1)", "前期筹备");
            add_summary(root, "(2,3)", "核心交付阶段");
            set_palette(&mut s, "#2b6cb0 #319795 #d69e2e #e53e3e");
        }
        "meeting-notes" => {
            root["title"] = json!("产品周会纪要");
            root["structureClass"] = json!("org.xmind.ui.treetable.toptitle");
            root["children"]["attached"] = json!([
                node("会议信息", &["时间：本周三 14:00", "参会：产品 / 研发 / 设计", "主持人：项目负责人"]),
                node("核心议题", &["新版编辑器交互体验", "性能优化与内存控制", "下周发布节奏确认"]),
                node("关键结论", &[
                    "优先打磨大纲快捷键流畅度",
                    "模板库上线后收集首周反馈",
                ]),
                with_task(with_labels(node("行动项 (Action Items)", &["补充导出测试报告 @测试", "完成官网文档更新 @运营"]), &["本周五前"]), 0.4, Some(1)),
            ]);
            set_palette(&mut s, "#3b82f6 #6366f1 #10b981 #f59e0b");
        }
        "okr-plan" => {
            root["title"] = json!("Q4 季度 OKR 规划");
            root["structureClass"] = json!("org.xmind.ui.logic.right");
            root["children"]["attached"] = json!([
                with_task(node("O1：提升核心产品留存率", &[
                    "KR1：次日留存提升至 45%",
                    "KR2：新手模板使用率 > 60%",
                    "KR3：崩溃率控制在 0.1% 以内",
                ]), 0.65, Some(1)),
                with_task(node("O2：打造高口碑专业工具体验", &[
                    "KR1：导出格式覆盖主流办公软件",
                    "KR2：大导图渲染帧率稳定 60fps",
                ]), 0.5, Some(2)),
                with_task(node("O3：建立团队高效交付节奏", &[
                    "KR1：自动化测试覆盖率达 80%",
                    "KR2：双周稳定发版零回滚",
                ]), 0.8, None),
            ]);
            set_palette(&mut s, "#8b5cf6 #ec4899 #06b6d4");
        }
        "weekly-review" => {
            root["title"] = json!("周报与工作复盘");
            root["structureClass"] = json!("org.xmind.ui.tree.right");
            root["children"]["attached"] = json!([
                node("本周核心产出", &["完成模板中心方案设计与开发", "修复暗色模式视觉对比度问题", "推进客户端性能基准测试"]),
                node("数据与指标变化", &["核心流程耗时降低 35%", "单元测试通过数增至 110+"]),
                node("问题与阻塞", &["部分旧格式边界情况需补充回归样本"]),
                node("下周重点计划", &["完成大纲拖拽与键盘流打磨", "准备 Beta 版本内测"]),
            ]);
            set_palette(&mut s, "#0ea5e9 #14b8a6 #f97316 #6366f1");
        }
        "product-prd" => {
            root["title"] = json!("新功能 PRD 梳理");
            root["structureClass"] = json!("org.xmind.ui.map.clockwise");
            root["children"]["attached"] = json!([
                with_labels(node("背景与目标", &["用户痛点：冷启动空白页迷茫", "核心目标：3 步内完成首张导图"]), &["P0"]),
                node("用户角色与场景", &["职场人：会议/OKR/复盘", "学生：复习大纲/读书笔记"]),
                node("核心功能模块", &["分类筛选与关键词搜索", "实时缩略图预览", "一键创建不覆盖原模板"]),
                node("非功能需求", &["切换分类零卡顿", "支持浅色与深色双外观"]),
            ]);
            add_boundary(root, "(0,1)", "问题定义");
            set_palette(&mut s, "#4f46e5 #0891b2 #059669 #d97706");
        }
        "roadmap-timeline" => {
            root["title"] = json!("2026 产品发布路线图");
            root["structureClass"] = json!("org.xmind.ui.timeline.horizontal");
            root["children"]["attached"] = json!([
                node("M1 · 基础夯实", &["核心画布与文件读写", "多标签与自动保存"]),
                node("M2 · 专业结构", &["14 种专业布局上线", "混合结构与样式检查器"]),
                node("M3 · 多维视图", &["全屏演说模式", "甘特图与交互大纲"]),
                node("M4 · 生态开放", &["多格式无损导入导出", "原创高频模板中心"]),
            ]);
            set_palette(&mut s, "#2563eb #7c3aed #db2777 #0d9488");
        }
        "fishbone-rca" => {
            root["title"] = json!("线上故障根因分析");
            root["structureClass"] = json!("org.xmind.ui.fishbone.leftHeaded");
            root["children"]["attached"] = json!([
                node("人员 (Man)", &["变更评审未双人复核", "值班告警响应延迟"]),
                node("流程 (Method)", &["缺少灰度放量观察期", "回滚预案未提前演练"]),
                node("技术 (Machine)", &["连接池上限配置过低", "超时重试放大下游雪崩"]),
                node("数据 (Material)", &["异常大文件未做大小熔断"]),
                node("环境 (Environment)", &["高峰期并发流量翻倍"]),
                node("监控 (Measurement)", &["缺少 P99 延迟阈值告警"]),
            ]);
            set_palette(&mut s, "#dc2626 #ea580c #d97706 #0d9488 #2563eb #7c3aed");
        }
        "swot-matrix" => {
            root["title"] = json!("业务战略 SWOT 分析");
            root["structureClass"] = json!("org.xmind.ui.matrix.row");
            root["children"]["attached"] = json!([
                node("S · 内部优势", &["纯本地极速渲染，无卡顿", "原生轻量体积，隐私零上传", "完整兼容主流格式读写"]),
                node("W · 内部劣势", &["暂未提供云端多人实时协同", "生态插件市场尚在起步期"]),
                node("O · 外部机会", &["本地隐私与离线办公诉求上升", "桌面原生应用体验回归"]),
                node("T · 外部威胁", &["头部竞品捆绑云服务生态", "在线白板工具替代部分脑暴场景"]),
            ]);
            set_palette(&mut s, "#16a34a #d97706 #2563eb #dc2626");
        }
        "decision-compare" => {
            root["title"] = json!("技术选型对比决策");
            root["structureClass"] = json!("org.xmind.ui.map.clockwise");
            let mut opt_a = node_tree("方案 A：纯原生自研", &[("优点", &["性能极致", "包体轻量"]), ("缺点", &["研发周期较长"])]);
            add_callout(&mut opt_a, "推荐作为长期主线");
            let opt_b = node_tree("方案 B：跨端框架集成", &[("优点", &["开发速度快", "生态现成"]), ("缺点", &["内存占用偏高", "原生细节受限"])]);
            let opt_c = node("评估维度", &["开发与维护成本", "运行时性能与内存", "长期可控性与扩展性"]);
            root["children"]["attached"] = json!([opt_a, opt_b, opt_c]);
            add_summary(root, "(0,1)", "综合推荐：方案 A");
            set_palette(&mut s, "#2563eb #64748b #0d9488");
        }
        "brainstorm" => {
            root["title"] = json!("新增长点头脑风暴");
            root["structureClass"] = json!("org.xmind.ui.map.clockwise");
            root["children"]["attached"] = json!([
                node("内容获客", &["效率工作流短视频", "精选模板分享海报", "场景化案例合集"]),
                node("产品自传播", &["一键导出高清长图带水印", "Markdown 双向无缝粘贴"]),
                node("高频场景深耕", &["读书笔记卡片化", "周报一键生成大纲"]),
                node("用户共创", &["模板征集大赛", "开源社区反馈榜单"]),
            ]);
            set_palette(&mut s, "#f43f5e #8b5cf6 #0ea5e9 #10b981");
        }
        "reading-notes" => {
            root["title"] = json!("《深度思考法》读书笔记");
            root["structureClass"] = json!("org.xmind.ui.map.clockwise");
            root["children"]["attached"] = json!([
                node("核心主旨", &["用第一性原理拆解复杂问题", "区分现象与底层规律"]),
                node("关键章节摘录", &["第一章：信息过载与注意力回收", "第三章：建立心智模型库", "第五章：刻意练习与输出倒逼"]),
                node("启发与联想", &["画导图本身就是结构化思考训练", "每次读完书必须提炼 3 条行动"]),
                node("立即行动清单", &["每周做一次跨学科主题整理", "用鱼骨图复盘一次工作失误"]),
            ]);
            add_boundary(root, "(0,1)", "原书输入");
            add_summary(root, "(2,3)", "内化与实践");
            set_palette(&mut s, "#0284c7 #7c3aed #059669 #d97706");
        }
        "study-outline" => {
            root["title"] = json!("期末 / 考证复习大纲");
            root["structureClass"] = json!("org.xmind.ui.tree.right");
            root["children"]["attached"] = json!([
                with_labels(node("第一章：基础概念与原理", &["核心定义背诵", "易混淆概念对比"]), &["必考"]),
                with_labels(node("第二章：核心公式与推导", &["高频计算题型", "边界条件特例"]), &["重点"]),
                node("第三章：综合案例分析", &["答题模板三段式", "历年真题思路拆解"]),
                node("错题本与冲刺", &["高频错题二刷", "考前 3 天模拟计时"]),
            ]);
            set_palette(&mut s, "#e11d48 #f59e0b #2563eb #10b981");
        }
        "research-paper" => {
            root["title"] = json!("论文阅读与技术调研");
            root["structureClass"] = json!("org.xmind.ui.logic.right");
            root["children"]["attached"] = json!([
                node("1. 研究问题 (Problem)", &["现有方案的瓶颈是什么？", "核心假设与适用边界"]),
                node("2. 核心方法 (Method)", &["整体系统架构", "关键算法创新点"]),
                node("3. 实验与结果 (Evaluation)", &["对比基准 (Baselines)", "关键指标提升幅度"]),
                node("4. 局限与启发 (Takeaway)", &["可复用到当前项目的点", "待验证的开放问题"]),
            ]);
            set_palette(&mut s, "#4f46e5 #0891b2 #059669 #64748b");
        }
        "pkm-map" => {
            root["title"] = json!("个人知识体系 (PKM)");
            root["structureClass"] = json!("org.xmind.ui.map.clockwise");
            root["children"]["attached"] = json!([
                node("输入收集 (Inbox)", &["日常闪念与灵感", "优质长文与播客摘录"]),
                node("领域知识库", &["专业技术栈", "产品与设计方法论", "跨学科通识"]),
                node("项目实战库", &["已完成项目归档", "踩坑与最佳实践"]),
                node("持续输出", &["技术博客 / 笔记", "内部分享与讲义"]),
            ]);
            set_palette(&mut s, "#0ea5e9 #8b5cf6 #10b981 #f59e0b");
        }
        "org-chart" => {
            root["title"] = json!("研发中心组织架构");
            root["structureClass"] = json!("org.xmind.ui.org-chart.down");
            root["children"]["attached"] = json!([
                node("产品设计部", &["产品经理组", "UI / 交互设计组"]),
                node("客户端研发部", &["桌面端核心组", "渲染引擎组", "平台工程组"]),
                node("质量保障部", &["自动化测试组", "发布与运维组"]),
            ]);
            set_palette(&mut s, "#2563eb #0d9488 #7c3aed");
        }
        "career-growth" => {
            root["title"] = json!("三年职业成长路线");
            root["structureClass"] = json!("org.xmind.ui.timeline.vertical");
            root["children"]["attached"] = json!([
                node("第一年 · 夯实专业深度", &["独立负责核心模块交付", "补齐底层架构与性能调优"]),
                node("第二年 · 拓宽业务视野", &["主导跨团队复杂项目", "建立技术影响力与分享习惯"]),
                node("第三年 · 系统化带队", &["构建方法论与工程规范", "培养新人并驱动业务突破"]),
            ]);
            set_palette(&mut s, "#0284c7 #7c3aed #059669");
        }
        "travel-plan" => {
            root["title"] = json!("五日城市深度旅行攻略");
            root["structureClass"] = json!("org.xmind.ui.map.clockwise");
            root["children"]["attached"] = json!([
                node("交通与住宿", &["往返高铁/航班时刻", "市中心地铁沿线酒店"]),
                node("每日行程安排", &["Day 1：老城区漫步与博物馆", "Day 2：山海步道与日落观景", "Day 3：特色市集与咖啡探店"]),
                node("必吃美食清单", &["本地老字号早餐", "夜市人气小吃"]),
                node("行前物品 & 预算", &["证件/充电宝/防晒雨具", "交通餐饮门票预算控制"]),
            ]);
            set_palette(&mut s, "#f97316 #0ea5e9 #ec4899 #10b981");
        }
        "annual-plan" => {
            root["title"] = json!("2026 年度计划与自我提升");
            root["structureClass"] = json!("org.xmind.ui.map.clockwise");
            root["children"]["attached"] = json!([
                node("事业与专业", &["掌握一门新领域核心技能", "完成 2 个代表性作品"]),
                node("健康与作息", &["每周运动 3 次以上", "保持 23:30 前入睡"]),
                node("财务与储蓄", &["每月固定储蓄比例 30%", "建立清晰记账复盘习惯"]),
                node("阅读与体验", &["精读 12 本好书并输出笔记", "带家人完成 1 次长途旅行"]),
            ]);
            set_palette(&mut s, "#6366f1 #10b981 #f59e0b #ec4899");
        }
        _ => return None,
    }

    Some(Document::from_sheets(vec![s]))
}

pub fn preview_sheet(id: &str) -> Option<&'static Value> {
    static CACHE: OnceLock<HashMap<&'static str, Value>> = OnceLock::new();
    let map = CACHE.get_or_init(|| {
        let mut m = HashMap::new();
        for t in ALL {
            if let Some(mut doc) = build(t.id) {
                if !doc.sheets.is_empty() {
                    m.insert(t.id, doc.sheets.remove(0));
                }
            }
        }
        m
    });
    map.get(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_templates_build_valid_documents_and_previews() {
        assert!(ALL.len() >= 18);
        let ctx = eframe::egui::Context::default();
        crate::interface::style(&ctx);
        for t in ALL {
            let doc = build(t.id).expect("template document");
            assert!(!doc.sheets.is_empty(), "{}", t.id);
            let archive_bytes = {
                let path = std::env::temp_dir().join(format!("mindcraft-tpl-{}-{}.xmind", t.id, std::process::id()));
                doc.save(&path).unwrap();
                let bytes = std::fs::read(&path).unwrap();
                let _ = std::fs::remove_file(&path);
                bytes
            };
            let reopened = Document::from_archive(archive_bytes).unwrap();
            assert_eq!(reopened.sheets[0]["title"], doc.sheets[0]["title"]);
            assert!(preview_sheet(t.id).is_some(), "preview missing for {}", t.id);
        }
    }
}
