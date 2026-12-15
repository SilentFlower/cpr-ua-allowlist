//! 仅向管理员开放规则编辑和试匹配，配置由宿主实例统一持有

use gateway_plugin_sdk::{
    ErrorCode, Handshake, PluginFault,
    call::{
        management::{
            ManagementPage, ManagementRegistration, ManagementRequest, ManagementResource,
            ManagementResponse, ManagementRoute,
        },
        middleware::MiddlewareHeader,
    },
    client::{HostClient, TypedCall, TypedReply},
};
use serde::Deserialize;
use serde_json::{Value, from_slice, from_value, json, to_vec};

use cpr_ua_allowlist::{Config, Rules};

use crate::native::{conflict, instances, unavailable};

/// 注册插件页面及仅在管理会话下可用的相对路由
/// @return 管理端注册信息
pub(crate) fn registration() -> ManagementRegistration {
    ManagementRegistration {
        routes: [
            ("GET", "settings"),
            ("POST", "settings"),
            ("POST", "preview"),
        ]
        .into_iter()
        .map(|(method, path)| ManagementRoute {
            method: method.into(),
            path: path.into(),
            request_content_types: if method == "POST" {
                vec!["application/json".into()]
            } else {
                Vec::new()
            },
            response_content_types: vec!["application/json".into()],
        })
        .collect(),
        resources: ["web/index.html", "web/app.js", "web/app.css"]
            .into_iter()
            .map(|path| ManagementResource {
                path: path.into(),
                public: false,
            })
            .collect(),
        pages: vec![ManagementPage {
            id: "allowlist".into(),
            title: "UA 白名单".into(),
            description: Some("按 User-Agent 前缀筛选入站模型请求".into()),
            entry: "web/index.html".into(),
            icon: None,
        }],
        callbacks: Vec::new(),
    }
}

/// 管理目标始终取自握手，页面只能修改自身配置
pub(crate) struct Settings {
    id: String,
    artifact: String,
}

/// 更新实例时原样保留管理员设置的名称和绑定
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Instance {
    name: String,
    artifact_sha256: String,
    enabled: bool,
    configuration: Config,
    bindings: Vec<Value>,
    revision: u64,
}

/// 按读取时版本保存完整配置
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Save {
    expected_revision: u64,
    configuration: Config,
}

/// 只匹配草稿，样本不进入实例配置
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Preview {
    patterns: Vec<String>,
    user_agent: String,
}

impl Settings {
    /// 固定当前会话允许修改的对象
    /// @param handshake 已核对插件身份的握手
    /// @return 当前实例及其制品标识
    pub(crate) fn new(handshake: &Handshake) -> Self {
        Self {
            id: handshake.instance_id.clone(),
            artifact: handshake.artifact_sha256.clone(),
        }
    }

    async fn current(&self, host: &HostClient) -> Result<Instance, PluginFault> {
        let mut data = instances(host, None).await?;
        let value = data
            .as_array_mut()
            .ok_or_else(unavailable)?
            .iter_mut()
            .find(|v| v.get("id").and_then(Value::as_str) == Some(&self.id))
            .ok_or_else(conflict)?;
        let instance: Instance = from_value(value.take()).map_err(|_| unavailable())?;
        if !instance.enabled || instance.artifact_sha256 != self.artifact {
            return Err(conflict());
        }
        Ok(instance)
    }

    async fn route(&self, call: &TypedCall<ManagementRequest>) -> Result<Value, PluginFault> {
        let invalid = || PluginFault::new(ErrorCode::InvalidInput, "请检查 UA 规则和请求格式");
        if !call.request.query.is_empty() {
            return Err(invalid());
        }
        match (call.request.method.as_str(), call.request.path.as_str()) {
            ("GET", "settings") => {
                let instance = self.current(&call.host).await?;
                let bound = instance
                    .bindings
                    .iter()
                    .any(|binding| binding["stage"] == "request");
                Ok(json!({
                    "revision": instance.revision,
                    "configuration": instance.configuration,
                    "bound": bound,
                }))
            }
            ("POST", "preview") => {
                let input: Preview = from_slice(&call.payload).map_err(|_| invalid())?;
                let rules = validate(&Config {
                    enforce: true,
                    patterns: input.patterns,
                })?;
                Ok(json!({"matched": rules.matched(&input.user_agent)}))
            }
            ("POST", "settings") => {
                let Save {
                    expected_revision,
                    mut configuration,
                } = from_slice(&call.payload).map_err(|_| invalid())?;
                configuration.patterns = validate(&configuration)?.into_patterns();
                let instance = self.current(&call.host).await?;
                if instance.revision != expected_revision {
                    return Err(conflict());
                }
                // 最终并发校验由宿主提交事务完成，不重试结果未知的更新
                instances(
                    &call.host,
                    Some(json!({
                        "id": self.id,
                        "instance": {
                            "expectedRevision": expected_revision,
                            "name": instance.name,
                            "artifactSha256": self.artifact,
                            "enabled": instance.enabled,
                            "configuration": configuration,
                            "bindings": instance.bindings,
                        },
                    })),
                )
                .await?;
                Ok(json!({"saved": true}))
            }
            _ => Err(invalid()),
        }
    }

    /// 编码原始管理响应，禁止缓存配置和试匹配结果
    /// @param call 宿主校验后的管理请求
    /// @return 页面可消费的 JSON 或协议错误
    pub(crate) async fn handle(
        &self,
        call: TypedCall<ManagementRequest>,
    ) -> Result<TypedReply<ManagementResponse>, PluginFault> {
        let (status, value) = match self.route(&call).await {
            Ok(value) => (200, value),
            Err(error) => (
                match error.code {
                    ErrorCode::InvalidInput => 400,
                    ErrorCode::Conflict => 409,
                    _ => 503,
                },
                json!({"error":{"message":error.message}}),
            ),
        };
        Ok(TypedReply::new(ManagementResponse {
            status,
            content_type: "application/json".into(),
            headers: vec![MiddlewareHeader {
                name: "cache-control".into(),
                value: b"no-store".to_vec(),
            }],
        })
        .with_payload(to_vec(&value).map_err(|_| unavailable())?))
    }
}

fn validate(config: &Config) -> Result<Rules, PluginFault> {
    Rules::compile(config).map_err(|message| PluginFault::new(ErrorCode::InvalidInput, message))
}
