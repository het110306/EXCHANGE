//! First-frame authorization keeps browser tokens out of URLs and subprotocols.
use std::time::Duration;
use axum::extract::{State, ws::{Message, WebSocket, WebSocketUpgrade,
    rejection::WebSocketUpgradeRejection}};
use axum::response::Response;
use serde::Deserialize;
use tokio::{sync::broadcast::error::RecvError, time::timeout};

use crate::{App, Problem, bad};

const TIMEOUT: Duration = Duration::from_secs(5);

pub async fn upgrade(State(app): State<App>, ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>)
    -> Result<Response, Problem>
{
    Ok(ws.map_err(|_| bad("ExpectedWebSocket"))?
        .max_frame_size(1024).max_message_size(1024)
        .on_upgrade(move |socket| stream(socket, app)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login { token: String }

async fn send(socket: &mut WebSocket, data: &str) -> bool {
    matches!(timeout(TIMEOUT, socket.send(Message::Text(data.into()))).await, Ok(Ok(())))
}

async fn stream(mut socket: WebSocket, app: App) {
    let owner = match timeout(TIMEOUT, socket.recv()).await {
        Ok(Some(Ok(Message::Text(text)))) if text.trim_start().starts_with('{') => serde_json::from_str::<Login>(&text).ok()
            .and_then(|login| app.authenticate(&login.token)),
        _ => None,
    };
    let Some(owner) = owner else {
        send(&mut socket, r#"{"error":{"code":"Unauthorized"}}"#).await;
        return;
    };
    let mut gap = false;
    loop {
        let mut feed = match app.queue.subscribe(owner, gap).await {
            Ok(feed) => feed,
            Err(error) => {
                let code = Problem::from(error).1;
                send(&mut socket, &serde_json::json!({"error":{"code":code}}).to_string()).await;
                return;
            }
        };
        if !send(&mut socket, &feed.snapshot.to_string()).await { return; }
        loop {
            tokio::select! {
                frame = socket.recv() => match frame {
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    _ => return,
                },
                event = feed.updates.recv() => match event {
                    Ok(text) => if !send(&mut socket, &text).await { return; },
                    Err(RecvError::Closed) => return,
                    Err(RecvError::Lagged(_)) => {
                        if !send(&mut socket, r#"{"type":"gap"}"#).await { return; }
                        gap = true;
                        break;
                    }
                }
            }
        }
    }
}
