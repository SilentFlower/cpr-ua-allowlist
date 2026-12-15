//! 在模型请求进入选路前按入站 UA 执行白名单，并注册管理页

mod management;
mod native;

use std::{
    error::Error,
    io::{stdin, stdout},
    os::fd::AsFd,
    sync::Arc,
};

use gateway_plugin_sdk::{
    ErrorCode, Manifest, PluginFault,
    call::middleware::MiddlewareTransport,
    client::{PluginBuilder, PluginSession, RequestCall, SessionConfig},
};
use serde_json::from_value;
use tokio::{
    io::{BufReader, BufWriter},
    net::unix::pipe::{Receiver, Sender},
};

use cpr_ua_allowlist::{Config, Rules};
use management::Settings;

/// 每次发布只编译一次规则，在途调用继续使用所属会话的配置
/// @return 正常关闭或握手、配置、协议错误
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    // 宿主用匿名管道传输 RPC，直接交给异步运行时可避免每个短读写都切换阻塞线程
    // 合并同一帧的头和数据读取，输出仍由 SDK 在每帧结束时刷新
    let input = Receiver::from_owned_fd(stdin().as_fd().try_clone_to_owned()?)?;
    let output = Sender::from_owned_fd(stdout().as_fd().try_clone_to_owned()?)?;
    let session = PluginSession::accept(
        BufReader::with_capacity(16 * 1024, input),
        BufWriter::new(output),
        SessionConfig::default(),
    )
    .await?;
    let handshake = session.handshake();
    let manifest = Manifest::from_author_slice(include_bytes!("../plugin.json"))?;
    if handshake.plugin_id != manifest.plugin_id()? || handshake.contributes != manifest.contributes
    {
        return Err("插件身份或能力声明不匹配".into());
    }

    let config: Config = from_value(handshake.configuration.clone())?;
    let rules = Rules::compile(&config)?;
    let settings = Arc::new(Settings::new(handshake));
    let plugin = PluginBuilder::from_manifest(manifest)?
        .middleware(move |call: RequestCall| {
            // 仅检查最初的 HTTP 快照，WebSocket 各轮共用升级握手的 UA
            let allowed = !config.enforce
                || call.request.head.transport == MiddlewareTransport::Internal
                || call
                    .context
                    .request
                    .as_deref()
                    .is_some_and(|request| rules.allows(&request.headers));
            async move {
                if !allowed {
                    return Err(PluginFault::new(
                        ErrorCode::Rejected,
                        "User-Agent is not allowed.",
                    ));
                }
                call.next.run(call.request).await
            }
        })?
        .management(management::registration(), move |call| {
            let settings = Arc::clone(&settings);
            async move { settings.handle(call).await }
        })?
        .build()?;
    session.run(plugin).await?;
    Ok(())
}
