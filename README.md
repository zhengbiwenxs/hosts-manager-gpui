# Hosts 管理器（GPUI 版）

原 Python/Tkinter 版 Hosts 管理器的 Rust + GPUI 重写，界面布局、交互与功能保持一致。

## 功能（与原 Python 版对齐）

- 同域名多 IP 环境切换（启用互斥，同域名同时只启用一个）
- 域名列表：搜索过滤（输入即过滤）、IP 数量、当前启用 IP、备注
- IP 环境配置：添加 / 修改 / 删除 / 启用 / 禁用（带状态防呆提示）
- 预览变更、应用到系统（自动备份 hosts，基线 + 时间戳，只保留最近 5 份）
- 清除系统托管配置（只移除托管区块，不动其他软件的配置）
- 🟢/🟡 同步状态徽章；成功提示 2 秒后自动恢复为“就绪”
- 关闭窗口时若配置尚未应用到系统，会先弹出退出确认
- **配置文件与原 Python 版完全兼容**：`~/.hosts_manager/hosts_config.json`，可直接无缝替换使用
- Windows 下非管理员启动时自动 UAC 提权重启（传 `--no-admin` 可跳过）

## 代码结构

```
src/
├── main.rs      # 入口：UAC 提权、窗口尺寸/主题、打开主窗口
├── manager.rs   # 核心逻辑：hosts 解析/写入、备份、本地 JSON 配置（测试在文件末尾）
├── app.rs       # 应用状态、业务动作、对话框流程
└── ui/
    ├── mod.rs   # 整体布局：标题栏 → 工具栏 → 左右分栏
    ├── theme.rs # 配色与尺寸常量、分组框/表头等基础组件
    ├── panels.rs# 左侧域名列表、右侧 IP 环境配置
    └── dialogs.rs # 模态对话框与预览
```

## 构建（本地）

前置：安装 [Rust](https://rustup.rs/)（stable）

```bash
# Windows 还需要 Visual Studio C++ 生成工具；macOS 需要 Xcode Command Line Tools
cargo run            # 调试运行
cargo test           # 运行核心逻辑单元测试
cargo build --release # 发布构建
```

Windows 下产出 exe：`target\release\hosts-manager.exe`（双击 `build-exe.bat` 一键构建）。
macOS / Linux 下为同名二进制，代码完全跨平台（hosts 路径、配置目录自动适配）。

### Linux 额外系统依赖（按需）

```bash
sudo apt install libxcb-xfixes0-dev libxcb-shape0-dev libxcb-randr0-dev \
  libxcb-xkb-dev libxkbcommon-dev libfontconfig1-dev libasound2-dev pkg-config
```

## 打包 Windows exe

方式一（本地）：`build-exe.bat` → `target\release\hosts-manager.exe`（单文件，已 strip）。

方式二（CI）：把项目推到 GitHub，`.github/workflows/build.yml` 会在
windows-latest 上自动构建、跑单元测试，并上传 `hosts-manager-windows` 构件（内含 exe），
无需本机装任何工具链。

CI 无论成功失败都会把 `build.log` / `test.log` / `status.txt` 推到 `ci-logs` 分支，
无需登录即可排错：

```bash
git fetch origin ci-logs
git show origin/ci-logs:logs/status.txt      # build=ok test=ok
git show origin/ci-logs:logs/build.log | grep error
```

## 已知差异（相比 Python 版）

- 列表选择高亮用的是浅色背景（Tk Treeview 为系统蓝），其余配色尽量贴近原版。
- 对话框为窗口内自绘模态框（原版是独立 Toplevel 窗口）。
- macOS / Linux 下写 /etc/hosts 需 root 权限，错误会在状态栏和弹窗中提示。

## 注意

- GPUI / gpui-component 是快速演进中的框架（跟随 gpui-kit 1.x），
  若升级依赖后出现 API 报错（如 `InputState`/`Input` 命名、
  `focus_handle` 签名、`Root::new` 参数变化），属正常情况——把报错贴给 AI，
  按当前版本微调即可。首次编译依赖较多，需要较长时间并联网拉取。
