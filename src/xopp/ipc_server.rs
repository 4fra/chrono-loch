use std::io::Read;
use std::sync::mpsc::Sender;
use std::thread;

use eframe::egui;
use serde::Deserialize;
use tiny_http::{Response, Server, StatusCode};

pub const IPC_BIND_ADDR: &str = "127.0.0.1:47321";

#[derive(Debug, Clone, Deserialize)]
pub struct XoppActionPayload {
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub page: i64,
}

#[derive(Debug, Clone)]
pub enum IpcEvent {
    Submit(XoppActionPayload),
    Hint(XoppActionPayload),
    Retreat(XoppActionPayload),
}

pub fn spawn_ipc_server(tx: Sender<IpcEvent>, ctx: egui::Context) {
    thread::spawn(move || {
        let Ok(server) = Server::http(IPC_BIND_ADDR) else {
            return;
        };
        for mut req in server.incoming_requests() {
            let url = req.url().to_string();
            if url == "/api/health" {
                let _ = req.respond(Response::from_string("{\"ok\":true}"));
                continue;
            }
            let mut body = String::new();
            let _ = req.as_reader().read_to_string(&mut body);
            let payload: XoppActionPayload = serde_json::from_str(&body).unwrap_or(XoppActionPayload {
                file: String::new(),
                page: 1,
            });
            let event = match url.as_str() {
                "/api/xopp/submit" => Some(IpcEvent::Submit(payload)),
                "/api/xopp/hint" => Some(IpcEvent::Hint(payload)),
                "/api/xopp/retreat" => Some(IpcEvent::Retreat(payload)),
                _ => None,
            };
            if let Some(ev) = event {
                let _ = tx.send(ev);
                ctx.request_repaint();
                let _ = req.respond(Response::from_string("{\"ok\":true}"));
            } else {
                let _ = req.respond(
                    Response::from_string("{\"ok\":false}").with_status_code(StatusCode(404)),
                );
            }
        }
    });
}
