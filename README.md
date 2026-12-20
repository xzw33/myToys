# myToys 桌面工具箱

myToys 是一个面向 Windows 的桌面效率工具箱，使用 Tauri 2 + Rust 构建后端、Vue 3 + TypeScript 构建前端，将多个常用小工具统一集成在一个轻量桌面应用中。

## 功能模块

- **工作台（Workspaces）**
  - 多工作区管理，支持图标、颜色与全局快捷键。
  - 动作类型：应用、网址、文件夹、PowerShell 脚本。
  - 支持执行前延迟、单实例策略（聚焦 / 跳过 / 新开）、窗口状态、运行状态与日志面板。
  - 「选择应用」支持「全部应用」与「当前桌面激活的软件」两类列表，带搜索、真实软件图标与一键添加。
  - 配置支持导入、导出与自动备份。
- **快捷启动器（Launcher）**
  - 浮动启动器窗口，支持应用与文件搜索、网页搜索与常用快捷动作。
- **高级粘贴（Paste）**
  - 剪贴板中转站：自动收录复制的文本 / HTML，支持去重、搜索式选择器、再次粘贴。
  - 支持将记录长期「存起来」，未保存记录在软件退出时自动清理。
  - 离线格式转换：纯文本、Markdown、JSON。
  - 不占用全局快捷键，可通过页面按钮、托盘菜单或快捷启动器打开。
- **颜色选取器（Picker）**
  - 冻结屏幕并放大取色，左键复制 HEX / RGB / HSL 颜色代码。
  - 支持放大镜网格尺寸、复制格式与大小写设置。
  - 通过页面按钮、托盘菜单或快捷启动器启动。

## 技术栈

- **桌面框架**：Tauri 2（Rust）
- **前端**：Vue 3、TypeScript、Pinia、Vue Router、Naive UI、Vite
- **测试**：Vitest、Rust `cargo test`
- **包管理**：pnpm
- **平台**：Windows 10/11（NSIS 安装包）

## 环境要求

- Windows 10 / 11
- Node.js 22+
- pnpm 9+
- Rust stable（MSVC 工具链）
- WebView2 Runtime（一般系统已自带）

## 快速开始

```bash
# 安装依赖
pnpm install

# 启动开发模式（Vite + Tauri）
pnpm tauri dev

# 构建 Windows NSIS 安装包
pnpm tauri build --bundles nsis
```

## 测试与检查

```bash
# 前端类型检查
pnpm vue-tsc --noEmit

# 前端单元测试
pnpm test

# 前端构建
pnpm build

# Rust 测试
cargo test --manifest-path src-tauri/Cargo.toml

# Rust 静态检查
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

## 目录结构

```text
.
├─ .github/workflows/       # CI 与自动发布工作流
├─ src/                     # Vue 前端
│  ├─ api/                  # Tauri invoke 与事件封装
│  ├─ components/           # 通用组件（含更新弹窗）
│  ├─ shell/                # 外壳、侧边栏、常规设置页
│  ├─ stores/               # Pinia 状态（应用配置、更新状态）
│  ├─ types/                # 前端类型定义
│  └─ modules/
│     ├─ workbench/         # 工作台
│     ├─ launcher/          # 快捷启动器
│     ├─ paste/             # 高级粘贴 / 剪贴板中转站
│     └─ picker/            # 颜色选取器
├─ src-tauri/               # Tauri / Rust 后端
│  ├─ capabilities/         # 窗口与插件权限
│  ├─ src/app/              # 应用外壳：配置、托盘、窗口、热键、命令
│  ├─ src/modules/          # 各业务模块后端
│  ├─ tests/                # Rust 集成测试
│  └─ tauri.conf.json       # Tauri 配置与更新配置
└─ scripts/                 # 辅助脚本
```

## 配置与数据

应用默认使用 Tauri 配置目录（Windows 下为 `%APPDATA%\com.mytoys.app`）：

- `config.json`：应用级设置（启动行为、主题、日志保留、自动更新检查等）。
- `modules/*.json`：各模块配置（工作台、快捷启动器、高级粘贴、颜色选取器）。
- `modules/paste_saved.json`：高级粘贴中手动长期保存的记录。
- `backup/`：配置写入或损坏恢复时产生的备份文件。

## 自动发布与自动更新

- 推送 `v*` 标签（例如 `v1.0.1`）会触发 `.github/workflows/release.yml`，自动运行测试、构建 NSIS 安装包并发布 GitHub Release。
- 发布产物包含安装包、更新签名 `.sig` 与 `latest.json` 更新清单。
- 发布前需保证 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 三处版本号一致。
- 仓库 Actions Secrets 需要配置 `TAURI_SIGNING_PRIVATE_KEY`（Tauri 更新签名私钥）。
- 客户端使用 `tauri-plugin-updater` 检测更新，默认启动时自动检查，可在「常规设置 → 更新」中关闭自动检查、手动检查、查看更新说明与下载安装；Windows 采用 passive 模式显示安装进度。

## 开发规范

编码规范见 [AGENTS.md](./AGENTS.md)，其中「强制编码规则（最高优先级）」适用于所有新增或修改的代码。
