use std::fmt;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::ipc::{InvokeResponse, InvokeResponseBody};

const CHANNEL_JSON: u8 = 0;
const CHANNEL_BYTES: u8 = 1;
const ANSWER_JSON: u8 = 2;
const ANSWER_BYTES: u8 = 3;
const FAILURE: u8 = 4;
const PAGE: u8 = 5;
const HEAD: usize = 13;
const BATCH: usize = 1024 * 1024;
const CHANNEL_BITS: u32 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageId {
    run: u64,
    turn: u64,
}

impl PageId {
    fn first_of_run() -> Self {
        Self {
            run: RandomState::new().hash_one(std::process::id()),
            turn: 0,
        }
    }

    fn next(self) -> Self {
        Self {
            turn: self.turn + 1,
            ..self
        }
    }

    pub fn first_channel(self) -> u32 {
        (self.turn as u32) << CHANNEL_BITS
    }

    fn owns(self, channel: u32) -> bool {
        channel >> CHANNEL_BITS == self.first_channel() >> CHANNEL_BITS
    }
}

impl fmt::Display for PageId {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(text, "{:016x}-{}", self.run, self.turn)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub messages: usize,
    pub everything: usize,
    pub answer: usize,
}

impl Default for Room {
    fn default() -> Self {
        Self {
            messages: 64 * 1024 * 1024,
            everything: 128 * 1024 * 1024,
            answer: 32 * 1024 * 1024,
        }
    }
}

struct Queue {
    frames: Sender<Vec<u8>>,
    unread: Arc<AtomicUsize>,
}

impl Queue {
    fn push(&self, frame: Vec<u8>) {
        self.unread.fetch_add(frame.len(), Ordering::Relaxed);
        let _ = self.frames.send(frame);
    }
}

pub struct Frames {
    waiting: Receiver<Vec<u8>>,
    unread: Arc<AtomicUsize>,
}

impl Frames {
    pub fn next(&self, longest: Duration) -> Result<Vec<u8>, RecvTimeoutError> {
        let mut batch = self.waiting.recv_timeout(longest)?;
        while batch.len() < BATCH
            && let Ok(frame) = self.waiting.try_recv()
        {
            batch.extend(frame);
        }
        Ok(batch)
    }

    pub fn delivered(&self, bytes: usize) {
        self.unread.fetch_sub(bytes, Ordering::Relaxed);
    }

    pub fn unread(&self) -> usize {
        self.unread.load(Ordering::Relaxed)
    }
}

struct Reader {
    page: PageId,
    queue: Option<Queue>,
    is_free: bool,
}

impl Reader {
    fn admits(&self, returning: &str) -> bool {
        self.page.to_string() == returning || (self.queue.is_none() && self.is_free)
    }
}

pub struct Outbox {
    reader: Mutex<Reader>,
    handover: Mutex<()>,
    room: Room,
}

impl Default for Outbox {
    fn default() -> Self {
        Self::with_room(Room::default())
    }
}

impl Outbox {
    pub fn with_room(room: Room) -> Self {
        Self {
            reader: Mutex::new(Reader {
                page: PageId::first_of_run(),
                queue: None,
                is_free: true,
            }),
            handover: Mutex::default(),
            room,
        }
    }

    pub fn open(&self) -> (PageId, Frames) {
        Self::seat(&mut self.reader())
    }

    pub fn reopen(&self, returning: &str) -> Option<(PageId, Frames)> {
        let mut reader = self.reader();
        reader.admits(returning).then(|| Self::seat(&mut reader))
    }

    pub fn admits(&self, returning: &str) -> bool {
        self.reader().admits(returning)
    }

    fn seat(reader: &mut Reader) -> (PageId, Frames) {
        let (sender, waiting) = channel();
        let unread = Arc::new(AtomicUsize::new(0));
        let queue = Queue {
            frames: sender,
            unread: Arc::clone(&unread),
        };
        reader.page = reader.page.next();
        reader.is_free = false;
        if let Some(previous) = reader.queue.replace(queue) {
            previous.push(event(&json!({ "type": "replaced" })));
        }
        (reader.page, Frames { waiting, unread })
    }

    pub fn handover(&self) -> MutexGuard<'_, ()> {
        self.handover.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn holder(&self) -> Option<PageId> {
        let reader = self.reader();
        reader.queue.is_some().then_some(reader.page)
    }

    pub fn close(&self, page: PageId) {
        let mut reader = self.reader();
        if reader.page == page {
            reader.queue = None;
        }
    }

    pub fn give_up(&self, page: PageId) -> bool {
        let mut reader = self.reader();
        let has_left = reader.page == page && reader.queue.is_none();
        reader.is_free |= has_left;
        has_left
    }

    pub fn message(&self, channel: u32, index: usize, body: &InvokeResponseBody) {
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        match body {
            InvokeResponseBody::Json(text) => {
                self.send(None, CHANNEL_JSON, channel, index, text.as_bytes());
            }
            InvokeResponseBody::Raw(bytes) => {
                self.send(None, CHANNEL_BYTES, channel, index, bytes);
            }
        }
    }

    pub fn answer(&self, page: PageId, call: u32, response: InvokeResponse) {
        match response {
            InvokeResponse::Ok(InvokeResponseBody::Json(text)) => {
                self.succeed(page, ANSWER_JSON, call, text.as_bytes());
            }
            InvokeResponse::Ok(InvokeResponseBody::Raw(bytes)) => {
                self.succeed(page, ANSWER_BYTES, call, &bytes);
            }
            InvokeResponse::Err(error) => {
                self.send(Some(page), FAILURE, call, 0, error.0.to_string().as_bytes());
            }
        }
    }

    pub fn tell(&self, message: &Value) {
        self.send(None, PAGE, 0, 0, message.to_string().as_bytes());
    }

    fn succeed(&self, page: PageId, kind: u8, call: u32, payload: &[u8]) {
        if payload.len() <= self.room.answer {
            return self.send(Some(page), kind, call, 0, payload);
        }
        let reason = format!(
            "the answer has {} bytes, more than the {} FLOW sends to a browser",
            payload.len(),
            self.room.answer
        );
        self.send(
            Some(page),
            FAILURE,
            call,
            0,
            json!(reason).to_string().as_bytes(),
        );
    }

    fn send(&self, page: Option<PageId>, kind: u8, id: u32, index: u32, payload: &[u8]) {
        let mut reader = self.reader();
        let Some(queue) = &reader.queue else {
            return;
        };
        let is_message = matches!(kind, CHANNEL_JSON | CHANNEL_BYTES);
        let is_for_another_page =
            page.is_some_and(|page| page != reader.page) || (is_message && !reader.page.owns(id));
        if is_for_another_page {
            return;
        }
        let room = if is_message {
            self.room.messages
        } else {
            self.room.everything
        };
        let unread = queue.unread.load(Ordering::Relaxed);
        if unread + HEAD + payload.len() > room {
            reader.queue = None;
            eprintln!("the browser left {unread} bytes unread; FLOW disconnects it");
            return;
        }
        queue.push(frame(kind, id, index, payload));
    }

    fn reader(&self) -> MutexGuard<'_, Reader> {
        self.reader.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn heartbeat() -> Vec<u8> {
    event(&json!({ "type": "alive" }))
}

fn event(message: &Value) -> Vec<u8> {
    frame(PAGE, 0, 0, message.to_string().as_bytes())
}

fn frame(kind: u8, id: u32, index: u32, payload: &[u8]) -> Vec<u8> {
    let length = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    let mut frame = Vec::with_capacity(HEAD + payload.len());
    frame.extend(length.to_be_bytes());
    frame.push(kind);
    frame.extend(id.to_be_bytes());
    frame.extend(index.to_be_bytes());
    frame.extend(payload);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANNEL: u32 = 1 << CHANNEL_BITS;
    const SOON: Duration = Duration::from_millis(10);
    const ROOM: Room = Room {
        messages: 1000,
        everything: 2000,
        answer: 500,
    };

    fn raw(size: usize) -> InvokeResponseBody {
        InvokeResponseBody::Raw(vec![7; size])
    }

    fn drain(frames: &Frames) -> usize {
        let mut read = 0;
        while let Ok(batch) = frames.next(SOON) {
            frames.delivered(batch.len());
            read += batch.len();
        }
        read
    }

    #[test]
    fn kết_quả_và_tin_kênh_của_trang_cũ_không_tới_trang_mới_dù_trùng_số() {
        let outbox = Outbox::with_room(ROOM);
        let (old, _) = outbox.open();
        let (new, frames) = outbox.open();
        for response in [
            InvokeResponse::Ok(raw(1)),
            InvokeResponse::Ok(raw(501)),
            InvokeResponse::Err(tauri::ipc::InvokeError(json!("no"))),
        ] {
            outbox.answer(old, 7, response);
        }
        outbox.message(old.first_channel() + 1, 0, &raw(1));
        assert_eq!(frames.unread(), 0);
        outbox.answer(new, 7, InvokeResponse::Ok(raw(1)));
        outbox.message(new.first_channel() + 1, 0, &raw(1));
        assert_eq!(drain(&frames), 2 * (HEAD + 1));
        assert_ne!(Outbox::default().open().0, Outbox::default().open().0);
    }

    #[test]
    fn tin_kênh_đầy_chỗ_thì_kết_quả_lệnh_vẫn_còn_chỗ_riêng() {
        let outbox = Outbox::with_room(ROOM);
        let (page, frames) = outbox.open();
        for index in 0..9 {
            outbox.message(CHANNEL, index, &raw(100 - HEAD));
        }
        for call in 0..5 {
            outbox.answer(page, call, InvokeResponse::Ok(raw(200 - HEAD)));
        }
        assert_eq!(frames.unread(), 1900);
        assert_eq!(outbox.holder(), Some(page));
        assert_eq!(drain(&frames), 1900);
        assert_eq!(frames.unread(), 0);
    }

    #[test]
    fn vượt_trần_thì_ngắt_trang_và_không_nhận_thêm_khung_nào() {
        for send in [
            |outbox: &Outbox, _, index| outbox.message(CHANNEL, index, &raw(100 - HEAD)),
            |outbox: &Outbox, page, _| outbox.answer(page, 1, InvokeResponse::Ok(raw(100 - HEAD))),
            |outbox: &Outbox, _, _| outbox.tell(&json!({ "type": "style" })),
        ] {
            let outbox = Outbox::with_room(ROOM);
            let (page, frames) = outbox.open();
            for index in 0..100 {
                send(&outbox, page, index);
                assert!(frames.unread() <= ROOM.everything);
            }
            assert_eq!(outbox.holder(), None);
            let kept = frames.unread();
            outbox.tell(&json!({ "type": "alive" }));
            assert_eq!(drain(&frames), kept);
            assert!(matches!(
                frames.next(SOON),
                Err(RecvTimeoutError::Disconnected)
            ));
        }
    }

    #[test]
    fn đọc_xong_thì_có_chỗ_lại_nên_trang_theo_kịp_không_bị_ngắt() {
        let outbox = Outbox::with_room(ROOM);
        let (page, frames) = outbox.open();
        for index in 0..100 {
            outbox.message(CHANNEL, index, &raw(500));
            assert_eq!(drain(&frames), 500 + HEAD);
        }
        assert_eq!(outbox.holder(), Some(page));
    }

    #[test]
    fn kết_quả_quá_lớn_thì_lệnh_báo_lỗi_có_số_byte_chứ_không_ngắt_trang() {
        let outbox = Outbox::with_room(ROOM);
        let (page, frames) = outbox.open();
        outbox.answer(page, 4, InvokeResponse::Ok(raw(501)));
        let answer = frames.next(SOON).unwrap();
        assert_eq!((answer[4], answer[8]), (FAILURE, 4));
        let reason: String = serde_json::from_slice(&answer[HEAD..]).unwrap();
        assert!(reason.contains("501 bytes"), "{reason}");
        assert_eq!(outbox.holder(), Some(page));
    }
}
