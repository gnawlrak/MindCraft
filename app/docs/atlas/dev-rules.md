# 开发检查

从 Cargo.toml 所在目录运行 `cargo build --locked`、`cargo test --locked`。打包执行 `zsh package.zsh`，会以 `--release --locked`（开启 thin LTO 与符号裁剪）构建并安装 `packaging/AppIcon.icns`、`packaging/Assets.car` 并执行 ad-hoc 签名校验。界面修改应同时生成首页及导图窗口截图；实际运行仅限可退出的截图模式。

侧栏用 `--panel search,markers` 或 `--panel task,slide` 配合截图验证；演说播放器用 `--panel pitch`、`--panel pitch:<页码>`、`--panel pitch:<页码>:<已揭示条数>`、`--panel pitch:1:2-notes` 抓帧；`interface::chrome_tests` 包括两种宽度的连续布局及跨面板指针拖放。截图、程序内模型测试与实际桌面手势对照是不同的验收项。
