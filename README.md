# UA 黑白名单

在 codex-proxy-rs 选路和选号之前，按入站 User-Agent 筛选外部模型请求。白名单和黑名单可独立开启。**两者同时开启时，黑名单优先。**

| 白名单 | 黑名单 | 绑定范围内的处理方式 |
| --- | --- | --- |
| 关 | 关 | 放行全部请求 |
| 关 | 开 | 拦截黑名单命中的 UA |
| 开 | 关 | 只放行白名单命中的 UA |
| 开 | 开 | 先拦截黑名单命中的 UA，其余请求须命中白名单 |

首次安装时两个开关均关闭。只想屏蔽特定客户端时，先单独开启黑名单。建议先绑定一个测试 Key 验证效果

![UA 黑白名单管理页](docs/screenshots/light.png)

[深色主题](docs/screenshots/dark.png) · [窄屏布局](docs/screenshots/mobile.png)

## 安装与生效

适用于 CPR 3.70.0 至 4.0.0 之前的版本。安装包面向 Linux x86_64，要求 glibc 2.34 或更高

**宿主升级**　CPR 3.69.0 请使用 [v0.2.0](https://github.com/SilentFlower/cpr-ua-allowlist/releases/tag/v0.2.0)。升级至 CPR 3.70.0 后，在原实例切换至 v0.2.2，确认插件运行正常再恢复流量。切换后检查黑白名单规则、开关和绑定范围。已有 WebSocket 连接需重新连接

1. 在「插件管理」上传 `.tar.gz`，核对来源、版本和 SHA-256 后确认完整信任。插件与宿主以同一系统身份运行。已发布的安装包也可从 [GitHub Releases](https://github.com/SilentFlower/cpr-ua-allowlist/releases) 获取
2. 已安装旧包时，在原实例上切换版本。插件 ID 沿用 `silentflower.ua-allowlist`。从 0.1.0 首次升级会保留原白名单、开关和绑定。新黑名单默认为空且关闭
3. 在「高级设置」检查模型请求绑定。留空表示全部请求范围，也可按 Key、账号分组和模型限定。失败策略建议保留「拒绝」
4. 打开「插件 → UA 黑白名单」，每行填写一个前缀，选择开关。在「规则试匹配」输入完整 UA，查看草稿的放行结果和两份名单各自的命中项。已关闭的名单只展示匹配详情
5. 点击「保存设置」并刷新页面核对结果。已有 WebSocket 连接需重连后应用新规则

关闭某份名单会保留对应规则。两个开关都关闭时仍有插件进程通信开销。要停止挂载，可在「插件管理」停用插件

## 规则

例如白名单填写 `codex-tui/`，黑名单填写 `codex-tui/*Preview/`。两者同时开启时，`codex-tui/1.0` 放行，`codex-tui/1.0 Preview/2` 会被拦截

- 固定文本从 UA 开头匹配，末尾允许其他内容。星号匹配任意长度的字符，其他字符按字面匹配。仅含星号的规则匹配所有非空 UA
- 忽略大小写、首尾空白、空行和重复项。每份名单最多 32 条不同规则，每条最多 256 个 UTF-8 字节。启用某份名单时须至少填写一条有效规则
- 缺失或空白 UA 视为两份名单均未命中。开启白名单时拒绝此类请求。只开黑名单时放行此类请求
- 任一开关开启时，重复 UA 头或非法 UTF-8 均会被拒绝。HTTP 返回 403，Responses WebSocket 按轮返回 403 错误事件

WebSocket 读取握手头。管理页面、健康检查、宿主内部探测与插件内部模型调用沿用宿主处理。前置代理改写 UA 会影响匹配结果。UA 可由调用方设置，访问授权仍由宿主 Client Key 和模型权限控制

## 运行与构建

使用清单 v2、RPC v9、middleware v7 与 management v2。SDK 固定到 CPR 3.70.0 对应的提交 `e110812fe1b6726459ce709ec11e7cb4f59c9643`

模型处理复用握手时编译的规则，按请求读取入站头。请求正文保留在宿主，响应以 SDK 原始句柄透传。白名单使用 `enforce` 和 `patterns`，黑名单使用 `blockEnabled` 和 `blockPatterns`。两份名单一起保存，沿用宿主的版本校验与绑定范围

使用 Rust 1.99.1、Node.js 26.13.0、pnpm 12.30.1 和目标宿主的 cpr-plugin 命令。将 CLI 放入 PATH 或用环境变量 CPR_PLUGIN_CLI 指定路径

```bash
cargo fmt --all --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
bash scripts/package.sh
cd dist && sha256sum -c *.tar.gz.sha256
```

安装包和校验文件输出到 `dist/`。插件页面通过宿主管理桥读取、试匹配和保存配置

## 许可证

Apache-2.0，第三方依赖许可见 [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt)
