#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LayoutKind {
    MindMap,
    LogicRight,
    LogicLeft,
    OrgDown,
    OrgUp,
    TreeRight,
    TreeLeft,
    TimelineHorizontal,
    TimelineVertical,
    FishboneLeft,
    FishboneRight,
    BraceRight,
    MatrixRow,
    TreeTable,
}

pub const ALL: &[(&str, &str)] = &[
    ("思维导图", "org.xmind.ui.map.clockwise"),
    ("逻辑图（向右）", "org.xmind.ui.logic.right"),
    ("逻辑图（向左）", "org.xmind.ui.logic.left"),
    ("组织结构图（向下）", "org.xmind.ui.org-chart.down"),
    ("组织结构图（向上）", "org.xmind.ui.org-chart.up"),
    ("树状图（向右）", "org.xmind.ui.tree.right"),
    ("树状图（向左）", "org.xmind.ui.tree.left"),
    ("时间轴（水平）", "org.xmind.ui.timeline.horizontal"),
    ("时间轴（垂直）", "org.xmind.ui.timeline.vertical"),
    ("鱼骨图（向左）", "org.xmind.ui.fishbone.leftHeaded"),
    ("鱼骨图（向右）", "org.xmind.ui.fishbone.rightHeaded"),
    ("括号图（向右）", "org.xmind.ui.brace.right"),
    ("矩阵图", "org.xmind.ui.matrix.row"),
    ("树型表格", "org.xmind.ui.treetable.toptitle"),
];

impl LayoutKind {
    pub fn from_class(s: &str) -> Option<Self> {
        match s {
            "org.xmind.ui.map.clockwise" | "org.xmind.ui.map.unbalanced" => Some(Self::MindMap),
            "org.xmind.ui.logic.right" => Some(Self::LogicRight),
            "org.xmind.ui.logic.left" => Some(Self::LogicLeft),
            "org.xmind.ui.org-chart.down" => Some(Self::OrgDown),
            "org.xmind.ui.org-chart.up" => Some(Self::OrgUp),
            "org.xmind.ui.tree.right" => Some(Self::TreeRight),
            "org.xmind.ui.tree.left" => Some(Self::TreeLeft),
            "org.xmind.ui.timeline.horizontal" => Some(Self::TimelineHorizontal),
            "org.xmind.ui.timeline.vertical" => Some(Self::TimelineVertical),
            "org.xmind.ui.fishbone.leftHeaded" => Some(Self::FishboneLeft),
            "org.xmind.ui.fishbone.rightHeaded" => Some(Self::FishboneRight),
            "org.xmind.ui.brace.right" => Some(Self::BraceRight),
            "org.xmind.ui.matrix.row" => Some(Self::MatrixRow),
            "org.xmind.ui.treetable.toptitle" => Some(Self::TreeTable),
            _ => None,
        }
    }

    pub fn from_legacy(idx: usize) -> Self {
        match idx {
            1 => Self::LogicRight,
            2 => Self::LogicLeft,
            _ => Self::MindMap,
        }
    }

    pub fn class_name(self) -> &'static str {
        match self {
            Self::MindMap => "org.xmind.ui.map.clockwise",
            Self::LogicRight => "org.xmind.ui.logic.right",
            Self::LogicLeft => "org.xmind.ui.logic.left",
            Self::OrgDown => "org.xmind.ui.org-chart.down",
            Self::OrgUp => "org.xmind.ui.org-chart.up",
            Self::TreeRight => "org.xmind.ui.tree.right",
            Self::TreeLeft => "org.xmind.ui.tree.left",
            Self::TimelineHorizontal => "org.xmind.ui.timeline.horizontal",
            Self::TimelineVertical => "org.xmind.ui.timeline.vertical",
            Self::FishboneLeft => "org.xmind.ui.fishbone.leftHeaded",
            Self::FishboneRight => "org.xmind.ui.fishbone.rightHeaded",
            Self::BraceRight => "org.xmind.ui.brace.right",
            Self::MatrixRow => "org.xmind.ui.matrix.row",
            Self::TreeTable => "org.xmind.ui.treetable.toptitle",
        }
    }

    #[allow(dead_code)]
    pub fn is_classic_horizontal(self) -> bool {
        matches!(self, Self::MindMap | Self::LogicRight | Self::LogicLeft)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_structures_round_trip() {
        assert_eq!(ALL.len(), 14);
        for (_, class) in ALL {
            let kind = LayoutKind::from_class(class).unwrap();
            assert_eq!(kind.class_name(), *class);
        }
        assert!(LayoutKind::from_class("org.xmind.ui.map.unbalanced") == Some(LayoutKind::MindMap));
        assert!(LayoutKind::from_class("").is_none());
    }
}
