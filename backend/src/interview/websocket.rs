use std::{collections::HashMap, sync::Arc};

use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::{broadcast, RwLock};

use crate::{
    config::Settings,
    schemas::interview::{MockInterviewResponse, SubmitInterviewAnswerRequest},
    state::AppState,
};

#[derive(Debug, Clone, Serialize)]
pub struct IceServerConfig {
    pub urls: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IceConfigResponse {
    pub ice_servers: Vec<IceServerConfig>,
}

pub fn build_ice_servers(settings: &Settings) -> Vec<IceServerConfig> {
    let mut servers = Vec::new();
    if !settings.webrtc_stun_urls.is_empty() {
        servers.push(IceServerConfig {
            urls: settings.webrtc_stun_urls.clone(),
            username: None,
            credential: None,
        });
    }
    if let Some(turn_url) = &settings.webrtc_turn_url {
        servers.push(IceServerConfig {
            urls: vec![turn_url.clone()],
            username: settings.webrtc_turn_username.clone(),
            credential: settings.webrtc_turn_credential.clone(),
        });
    }
    servers
}

/// Broadcast hub for WebRTC signaling messages scoped by interview `session_id`.
#[derive(Clone, Default)]
pub struct SignalingHub {
    rooms: Arc<RwLock<HashMap<String, broadcast::Sender<String>>>>,
}

impl SignalingHub {
    pub async fn subscribe(&self, session_id: &str) -> (broadcast::Sender<String>, broadcast::Receiver<String>) {
        let mut rooms = self.rooms.write().await;
        let tx = rooms
            .entry(session_id.to_string())
            .or_insert_with(|| broadcast::channel(64).0)
            .clone();
        let rx = tx.subscribe();
        (tx, rx)
    }

    pub async fn cleanup_if_empty(&self, session_id: &str) {
        let mut rooms = self.rooms.write().await;
        if let Some(tx) = rooms.get(session_id) {
            if tx.receiver_count() == 0 {
                rooms.remove(session_id);
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientWsMessage {
    Ping,
    Offer { sdp: String },
    Answer { sdp: String },
    IceCandidate { candidate: serde_json::Value },
    RecordingConsent { consented: bool },
    CandidateTranscript { text: String },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerWsMessage {
    Pong,
    SessionReady {
        session: MockInterviewResponse,
        ice_servers: Vec<IceServerConfig>,
        recording_allowed: bool,
    },
    SignalingRelay {
        event: serde_json::Value,
    },
    ConsentUpdated {
        recording_allowed: bool,
    },
    AiResponse {
        session: MockInterviewResponse,
    },
    Error {
        message: String,
    },
}

pub async fn handle_ws_connection(
    socket: WebSocket,
    state: AppState,
    session_id: String,
    user_id: String,
    initial_session: MockInterviewResponse,
) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (room_tx, mut room_rx) = state.signaling_hub.subscribe(&session_id).await;
    let mut recording_allowed = false;

    let ready_msg = ServerWsMessage::SessionReady {
        session: initial_session,
        ice_servers: build_ice_servers(&state.settings),
        recording_allowed,
    };

    if let Ok(json) = serde_json::to_string(&ready_msg) {
        if ws_tx.send(Message::Text(json.into())).await.is_err() {
            state.signaling_hub.cleanup_if_empty(&session_id).await;
            return;
        }
    }

    loop {
        tokio::select! {
            incoming = ws_rx.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<ClientWsMessage>(&text) {
                            Ok(ClientWsMessage::Ping) => {
                                if send_json(&mut ws_tx, &ServerWsMessage::Pong).await.is_err() {
                                    break;
                                }
                            }
                            Ok(ClientWsMessage::Offer { sdp }) => {
                                let relay = serde_json::json!({ "type": "offer", "sdp": sdp, "from": user_id });
                                let _ = room_tx.send(relay.to_string());
                            }
                            Ok(ClientWsMessage::Answer { sdp }) => {
                                let relay = serde_json::json!({ "type": "answer", "sdp": sdp, "from": user_id });
                                let _ = room_tx.send(relay.to_string());
                            }
                            Ok(ClientWsMessage::IceCandidate { candidate }) => {
                                let relay = serde_json::json!({ "type": "ice_candidate", "candidate": candidate, "from": user_id });
                                let _ = room_tx.send(relay.to_string());
                            }
                            Ok(ClientWsMessage::RecordingConsent { consented }) => {
                                recording_allowed = consented;
                                if send_json(&mut ws_tx, &ServerWsMessage::ConsentUpdated { recording_allowed }).await.is_err() {
                                    break;
                                }
                            }
                            Ok(ClientWsMessage::CandidateTranscript { text: transcript_text }) => {
                                let req = SubmitInterviewAnswerRequest {
                                    session_id: session_id.clone(),
                                    answer: transcript_text,
                                };
                                match state.interview_service.submit_answer(&user_id, req).await {
                                    Ok(updated) => {
                                        if send_json(&mut ws_tx, &ServerWsMessage::AiResponse { session: updated }).await.is_err() {
                                            break;
                                        }
                                    }
                                    Err(err) => {
                                        let _ = send_json(&mut ws_tx, &ServerWsMessage::Error { message: err.to_string() }).await;
                                    }
                                }
                            }
                            Err(err) => {
                                let _ = send_json(&mut ws_tx, &ServerWsMessage::Error {
                                    message: format!("Invalid WebSocket message: {err}"),
                                }).await;
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        tracing::warn!(session_id = %session_id, error = %err, "WebSocket receive error");
                        break;
                    }
                }
            }
            broadcast_msg = room_rx.recv() => {
                if let Ok(raw) = broadcast_msg {
                    if let Ok(event) = serde_json::from_str::<serde_json::Value>(&raw) {
                        if send_json(&mut ws_tx, &ServerWsMessage::SignalingRelay { event }).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    }

    drop(room_rx);
    state.signaling_hub.cleanup_if_empty(&session_id).await;
    tracing::debug!(session_id = %session_id, "WebSocket connection closed");
}

async fn send_json(
    ws_tx: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    msg: &ServerWsMessage,
) -> Result<(), ()> {
    let json = serde_json::to_string(msg).map_err(|_| ())?;
    ws_tx.send(Message::Text(json.into())).await.map_err(|_| ())
}
