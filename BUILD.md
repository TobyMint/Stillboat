# 从源码运行归舟

目标为 Windows 11 x64。这个版本使用 Rust 2024、GPUI 0.3.0、`gpui_platform_windows` 的 Direct3D 11 后端以及 `windows-sys`。程序没有 WebView、常驻服务或后端进程。

## 准备环境

- Rust stable 的 MSVC x64 工具链。当前构建使用 rustc 1.101.0。
- Visual Studio C++ Build Tools，包含 MSVC x64 编译器和链接器。
- Windows SDK，需要头文件、库、`rc.exe` 和 `fxc.exe`。当前构建使用 10.0.26100.0 版工具。如果 GPUI 未定位到着色器编译器，可把 `GPUI_FXC_PATH` 设为 `fxc.exe` 的完整路径。
- 在 x64 开发者 PowerShell 中进入包含 `Cargo.toml` 的目录。首次构建通过 Cargo 获取锁定版本的依赖。

## 开发与验证

```powershell
cargo run --locked
cargo fmt -- --check
cargo test --locked --features ui-tests
cargo clippy --locked --all-features --all-targets -- -D warnings
```

使用 `STILLBOAT_HOME` 可指定独立数据目录。开发版额外支持用 `STILLBOAT_FIXTURE` 提供模拟窗口标题。打包的发行版没有这个模拟分支。应用同一 Windows 会话只运行一份，开发前请先保存并退出已有实例。

`ui-tests` 启用 GPUI 的内存测试平台。常规测试不打开原生窗口、不注册热键，也不获取用户的前台标题或输入内容。它可以检查页面渲染、状态切换、关闭偏好和旧配置迁移。

带桌面环境的 Windows 上还可以单独运行原生托盘测试。它使用一个不获取焦点的零尺寸测试窗口和一个隐藏图标，检查图标注册、窗口收起、丢失图标后的恢复和退出清理。它不点击用户的托盘菜单，也不重启资源管理器。

```powershell
cargo test --locked native_tray_registration_hide_and_recovery -- --ignored
```

在有 Direct3D 11 的 Windows 桌面环境中，可用以下命令检查首次提醒、重复显示和浮窗高度切换。测试把独立的测试浮窗放在桌面范围以外，只读取测试程序自己渲染的画面。无需点击窗口或退出日常使用的归舟。

```powershell
cargo test --locked --features native-popup-tests first_popup_renders_without_input -- --ignored --nocapture --test-threads=1
```

以下命令会一并执行托盘、Raw Input 注册与注销、原生浮窗、键鼠界面及常规回归测试。键鼠测试使用合成数据，独立的注册测试不读取桌面上的实际输入。如需保留渲染结果，可以把 `STILLBOAT_TEST_FRAMES` 指向一个空文件夹，测试会把不同窗口尺寸和统计页面的 PNG 写入该目录。

```powershell
cargo test --locked --features native-popup-tests -- --include-ignored --test-threads=1
```

## 生成单文件发行版

```powershell
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
cargo test --locked --release --features ui-tests --target x86_64-pc-windows-msvc
cargo build --locked --release --target x86_64-pc-windows-msvc
Copy-Item -LiteralPath '.\target\x86_64-pc-windows-msvc\release\stillboat.exe' -Destination '.\归舟.exe'
```

如果设置了 `CARGO_TARGET_DIR`，可执行文件会在该目录下的目标平台子目录中。发行版启用 Windows 图形子系统，静态链接 C 运行库。图像、图标、DPI 清单和许可文本均嵌入可执行文件。

## 代码入口

| 文件 | 作用 |
| --- | --- |
| `src/main.rs` | 应用入口、用户操作、两扇窗口的共享状态与定时更新 |
| `src/session.rs` | 时间段记账、茶泡、临时事项、跨午夜合计、下次时长建议 |
| `src/attention.rs` | 任务相关性、带衰减的反馈计数、随时间变化的走神迹象、返回窗口排序 |
| `src/windows.rs` | 原生托盘、单实例、热键、空闲时长、前台应用和浮窗位置 |
| `src/counter.rs`、`src/metrics.rs` | [Windows Raw Input](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input)、速度、按日和专注分段汇总、回溯修正 |
| `src/activity.rs`、`src/keystats_import.rs` | 统计范围、汇总、导出与 KeyStats Windows 数据导入 |
| `src/dashboard.rs`、`src/keymap.rs`、`src/dashboard_frames.rs` | GPUI 统计图、键盘热图和合成数据渲染测试 |
| `src/view.rs`、`src/pages.rs`、`src/bubble.rs`、`src/design.rs` | 主界面、回顾、设置、浮窗和通用控件 |
| `src/input.rs` | 中文输入法、UTF-16 范围、选择、撤销、剪贴板与横向滚动 |
| `src/store.rs` | 本机 JSON、落盘、同盘替换与备份恢复 |
| `src/render_tests.rs` | GPUI 内存渲染和跨模块回归测试 |

文本框改写自 GPUI 0.3.0 的 `examples/input.rs`，修改说明见文件头。GPUI 的许可文本见 [LICENSE-GPUI.txt](LICENSE-GPUI.txt)。其他依赖声明见 [THIRD-PARTY.txt](THIRD-PARTY.txt)，它同时作为 RCDATA 100 嵌入发行版。
