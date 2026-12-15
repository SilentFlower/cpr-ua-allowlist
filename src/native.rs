//! 通过宿主分派读取和更新当前插件配置，沿用管理身份和配置版本校验

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::middleware::{MiddlewareHeader, http::Version},
    client::{HostClient, HttpBody, HttpFrame, HttpRequest},
};
use serde_json::{Value, from_slice, to_vec};

/// 仅允许管理页访问宿主实例列表及更新接口
/// @param host 本次管理调用的宿主客户端
/// @param update 有值时提交完整实例更新，空值时读取列表
/// @return 宿主确认的数据或脱敏的失败原因
pub(crate) async fn instances(
    host: &HostClient,
    update: Option<Value>,
) -> Result<Value, PluginFault> {
    let (method, uri, headers, body) = match update {
        Some(value) => (
            "POST",
            "/api/admin/plugins/instances/update",
            vec![MiddlewareHeader {
                name: "content-type".into(),
                value: b"application/json".to_vec(),
            }],
            HttpBody::from_bytes(to_vec(&value).map_err(|_| unavailable())?),
        ),
        None => (
            "GET",
            "/api/admin/plugins/instances",
            Vec::new(),
            HttpBody::empty(),
        ),
    };
    let mut response = host
        .dispatch_http(HttpRequest {
            settings: Value::Null,
            method: method.into(),
            uri: uri.into(),
            version: Version::Http11,
            headers,
            timeout_ms: None,
            body,
        })
        .await
        .map_err(|_| unavailable())?;
    let mut bytes = Vec::new();
    while let Some(frame) = response.body.read().await.map_err(|_| unavailable())? {
        if let HttpFrame::Data(chunk) = frame {
            // 只读配置元数据，防止异常响应导致管理调用占用过多内存
            if bytes.len().saturating_add(chunk.len()) > 8 * 1024 * 1024 {
                let _ = response.body.close().await;
                return Err(unavailable());
            }
            bytes.extend(chunk);
        }
    }
    let mut value: Value = from_slice(&bytes).map_err(|_| unavailable())?;
    match response.status {
        200..=299 if value.get("code").and_then(Value::as_u64) == Some(200) => {
            Ok(value["data"].take())
        }
        409 => Err(conflict()),
        400 => Err(PluginFault::new(
            ErrorCode::InvalidInput,
            "宿主拒绝此配置，请检查规则和绑定范围",
        )),
        _ => Err(unavailable()),
    }
}

/// 统一报告配置版本失效，避免覆盖并发编辑
/// @return 可供管理页识别的冲突
pub(crate) fn conflict() -> PluginFault {
    PluginFault::new(ErrorCode::Conflict, "插件配置已变化，请刷新页面后核对")
}

/// 断开连接时保留结果未知语义，交由管理员确认
/// @return 安全的操作结果提示
pub(crate) fn unavailable() -> PluginFault {
    PluginFault::new(ErrorCode::Uncertain, "无法确认宿主操作结果，请刷新页面核对")
}
