use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use tauri::ipc::{InvokeResponse, InvokeResponseBody};

const CHANNEL_JSON: u8 = 0;
const CHANNEL_BYTES: u8 = 1;
const ANSWER_JSON: u8 = 2;
const ANSWER_BYTES: u8 = 3;
const FAILURE: u8 = 4;
const PAGE: u8 = 5;

#[derive(Default)]
struct Reader {
    turn: u64,
    frames: Option<Sender<Vec<u8>>>,
}

#[derive(Default)]
pub struct Outbox {
    reader: Mutex<Reader>,
}

impl Outbox {
    pub fn open(&self) -> (u64, Receiver<Vec<u8>>) {
        self.tell(&json!({ "type": "replaced" }));
        let (sender, frames) = channel();
        let mut reader = self.reader();
        reader.turn += 1;
        reader.frames = Some(sender);
        (reader.turn, frames)
    }

    pub fn close(&self, turn: u64) {
        let mut reader = self.reader();
        if reader.turn == turn {
            reader.frames = None;
        }
    }

    pub fn is_unread_since(&self, turn: u64) -> bool {
        let reader = self.reader();
        reader.turn == turn && reader.frames.is_none()
    }

    pub fn message(&self, channel: u32, index: usize, body: &InvokeResponseBody) {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        match body {
            InvokeResponseBody::Json(text) => {
                self.send(CHANNEL_JSON, channel, index, text.as_bytes());
            }
            InvokeResponseBody::Raw(bytes) => self.send(CHANNEL_BYTES, channel, index, bytes),
        }
    }

    pub fn answer(&self, call: u32, response: InvokeResponse) {
        match response {
            InvokeResponse::Ok(InvokeResponseBody::Json(text)) => {
                self.send(ANSWER_JSON, call, 0, text.as_bytes());
            }
            InvokeResponse::Ok(InvokeResponseBody::Raw(bytes)) => {
                self.send(ANSWER_BYTES, call, 0, &bytes);
            }
            InvokeResponse::Err(error) => {
                self.send(FAILURE, call, 0, error.0.to_string().as_bytes());
            }
        }
    }

    pub fn tell(&self, event: &Value) {
        self.send(PAGE, 0, 0, event.to_string().as_bytes());
    }

    fn send(&self, kind: u8, id: u32, index: u32, payload: &[u8]) {
        if let Some(frames) = &self.reader().frames {
            let _ = frames.send(frame(kind, id, index, payload));
        }
    }

    fn reader(&self) -> MutexGuard<'_, Reader> {
        self.reader.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn heartbeat() -> Vec<u8> {
    frame(PAGE, 0, 0, br#"{"type":"alive"}"#)
}

fn frame(kind: u8, id: u32, index: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    let mut frame = Vec::with_capacity(payload.len() + 13);
    frame.extend(length.to_be_bytes());
    frame.push(kind);
    frame.extend(id.to_be_bytes());
    frame.extend(index.to_be_bytes());
    frame.extend(payload);
    frame
}
