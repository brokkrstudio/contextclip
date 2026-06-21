//! Shared application state held in Tauri's managed state.

use parking_lot::Mutex;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};

pub struct CaptureState {
    /// Epoch ms until which capture is paused. 0 = not paused.
    paused_until_ms: AtomicI64,
    /// Hash of the last value we saw or wrote, to avoid re-capturing our own
    /// writes and to dedupe rapid identical reads.
    pub last_hash: Mutex<Option<String>>,
    /// Foreground window captured right before the smart-paste overlay opened.
    /// Used as the ranking/paste target so the overlay's own focus is ignored.
    pub last_foreground: Mutex<Option<crate::models::WindowContext>>,
}

impl Default for CaptureState {
    fn default() -> Self {
        Self {
            paused_until_ms: AtomicI64::new(0),
            last_hash: Mutex::new(None),
            last_foreground: Mutex::new(None),
        }
    }
}

impl CaptureState {
    pub fn pause_until(&self, epoch_ms: i64) {
        self.paused_until_ms.store(epoch_ms, Ordering::SeqCst);
    }
    pub fn resume(&self) {
        self.paused_until_ms.store(0, Ordering::SeqCst);
    }
    pub fn paused_until(&self) -> i64 {
        self.paused_until_ms.load(Ordering::SeqCst)
    }
    pub fn is_paused(&self, now_ms: i64) -> bool {
        let until = self.paused_until();
        until > now_ms
    }
    pub fn set_last_hash(&self, hash: Option<String>) {
        *self.last_hash.lock() = hash;
    }
    pub fn set_last_foreground(&self, ctx: crate::models::WindowContext) {
        *self.last_foreground.lock() = Some(ctx);
    }
    pub fn last_foreground(&self) -> Option<crate::models::WindowContext> {
        self.last_foreground.lock().clone()
    }
}

pub struct AppState {
    /// Shared connection used by command handlers.
    pub db: Mutex<Connection>,
    pub db_path: PathBuf,
    pub data_dir: PathBuf,
    /// Retained for completeness/diagnostics; the capture worker owns its own copy.
    #[allow(dead_code)]
    pub images_dir: PathBuf,
    pub capture: std::sync::Arc<CaptureState>,
}
