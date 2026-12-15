# UA 白名单

给 codex-proxy-rs 的外部模型请求增加 User-Agent 白名单。规则在模型请求阶段、路由和上游选号之前执行。管理页面、健康检查、宿主内部探测与插件内部模型调用沿用宿主处理

**首次安装默认关闭拦截。** 建议先在单个测试 Key 上试用，确认常用客户端均能通过后再扩大范围

![UA 白名单管理页](docs/screenshots/light.png)

[深色主题](docs/screenshots/dark.png) · [窄屏布局](docs/screenshots/mobile.png)

## 安装与生效

适用于 CPR 3.63.0 至 4.0.0 之前的版本。发行包面向 Linux x86_64，要求 glibc 2.34 或更高

1. 在「插件管理」选择 GitHub 来源，填写 `SilentFlower/cpr-ua-allowlist`，留空标签选择最新稳定版的 `.tar.gz` 附件。也可从 [GitHub Releases](https://github.com/SilentFlower/cpr-ua-allowlist/releases/latest) 下载插件包和同名 `.sha256` 文件，校验后手动上传。核对版本、来源与摘要并接受完整信任，插件与宿主以同一系统身份运行
2. 在「高级设置」检查模型请求绑定。留空表示全部请求范围，也可按账号分组和模型限定。失败策略建议保留「拒绝」
3. 打开「插件 → UA 白名单」，每行填写一个前缀。使用「规则试匹配」检查样本，试匹配只读取当前草稿
4. 开启「白名单拦截」并保存，刷新页面核对结果。已有 WebSocket 连接需重连后应用新规则

关闭拦截保留规则和请求挂载，仍有进程通信开销。要停止新请求进入插件，可在「插件管理」停用插件

## 规则

例如仅放行以下两类前缀

```text
codex-tui/
Codex Desktop/
```

- 大小写不敏感，忽略首尾空白、空行和重复项。多条规则命中任意一条即放行
- 固定文本从 UA 开头匹配，末尾允许出现其他内容。星号匹配任意长度的字符，其他字符按字面匹配
- `codex-tui/*Orca/` 要求先以 `codex-tui/` 开头，再出现 `Orca/`。要只允许该子集，应移除更宽的 `codex-tui/` 规则
- `*Orca/` 可命中任意位置的标记。只写 `*` 会放行任意非空有效 UA
- 最多 32 条不同的规则，单条最多 256 个 UTF-8 字节。开启拦截时至少需要一条有效规则，校验失败保留原配置
- 缺失、空白、非法 UTF-8、重复 UA 头及未命中名单的请求在绑定范围内被拒绝。HTTP 返回 403，Responses WebSocket 按轮返回 403 错误事件

只匹配到达宿主的入口 UA，WebSocket 读取握手头。前置代理改写 UA 会影响匹配结果。UA 可由调用方设置，访问授权仍由宿主 Client Key 和模型权限控制。插件使用显式规则，所有客户端均按同一标准检查

## 运行与构建

使用清单 v2、RPC v7、middleware v6 与 management v2。SDK 固定到 CPR 3.63.0 对应的提交 `c394aa48e9cee5b2246928eeb7748fe2a14486cb`

模型处理复用握手时编译的规则，按请求读取入站头。请求正文保留在宿主，响应以 SDK 原始句柄透传。规则保存在实例配置 `enforce` 和 `patterns` 中，保存沿用宿主的版本校验与绑定范围

使用 Rust 1.99.1、Node.js 24、pnpm 12.6.0 和目标宿主的 cpr-plugin 命令。将 CLI 放入 PATH 或用环境变量 CPR_PLUGIN_CLI 指定路径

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
