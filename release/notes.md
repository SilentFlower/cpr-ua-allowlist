# v0.2.2

- 更新 DOMPurify、Vite、pnpm 和前端检查工具的依赖，修复安全审计发现的问题
- 适用于 CPR 3.70.0 的 RPC v9 和 middleware v7
- 切换后检查黑白名单规则、开关和绑定范围。已有 WebSocket 连接需重新连接

## 升级须知

CPR 3.69.0 请继续使用 [v0.2.0](https://github.com/SilentFlower/cpr-ua-allowlist/releases/tag/v0.2.0)。按照[宿主升级说明](https://github.com/zyycn/codex-proxy-rs/releases/tag/v3.70.0)备份并停流升级。随后在原实例切换至本版，确认运行状态、设置及绑定再恢复流量

安装包面向 Linux x86_64，要求 glibc 2.34 或更高版本
