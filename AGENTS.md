# 强制编码规则（最高优先级）

编写任何函数、接口、模块时必须遵守：

不自行增加参数校验、防御性判断；
不捕获未要求捕获的异常，异常向上抛出；
不存在静默 fallback、默认返回；
数据不存在、格式错误时直接触发原生报错；
不做额外兼容处理，契约之外的情况一律不保证正常运行。
需求写多少，代码就写多少，不额外 “帮我变健壮”。
适用范围：新增或修改的每一行代码。不要以“更健壮”“用户体验更好”“防止崩溃”为理由添加需求之外的分支。

## 项目约定

- 项目为 Windows 桌面应用：Tauri 2 + Rust 后端，Vue 3 + TypeScript + Pinia + Naive UI 前端。
- 业务按模块划分：`src/modules/<module>` 与 `src-tauri/src/modules/<module>` 一一对应。
- 前端统一通过 `src/api/commands.ts` 的 `call` 调用 Tauri 命令，通过事件封装文件监听后端事件。
- 模块配置独立存放在配置目录 `modules/<module>.json`，损坏时仅重置对应模块并保留备份。
- 界面文案使用中文；注释只在逻辑不直观时添加。

## 常用命令

```bash
pnpm install
pnpm tauri dev
pnpm vue-tsc --noEmit
pnpm test
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

## 修改与验证

- 修改前先阅读相关模块的前后端代码与测试。
- 只修改需求直接涉及的文件，不做无关重构。
- 完成后按改动范围运行前端类型检查 / 测试、Rust 测试或构建；只报告实际执行并通过的结果。
- 自动发布由推送 `v*` 标签触发，版本号需同时同步 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`。
