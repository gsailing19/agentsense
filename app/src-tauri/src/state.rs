use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use crate::db;

#[derive(Clone)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum ScanStatus {
    Idle,
    Scanning,
    DataReady,
    Error(String),
}

pub struct AppState {
    #[allow(dead_code)]
    pub data_dir: PathBuf,
    pub scan_status: Arc<RwLock<ScanStatus>>,
    pub cancel_token: Arc<RwLock<Option<CancelToken>>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        if let Err(e) = db::init_db(&data_dir) {
            eprintln!("[AgentSense] SQLite init failed: {}", e);
        }

        Self {
            data_dir,
            scan_status: Arc::new(RwLock::new(ScanStatus::Idle)),
            cancel_token: Arc::new(RwLock::new(None)),
        }
    }
}
