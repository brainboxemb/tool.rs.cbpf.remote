//! Run a bounded folder scan away from the workbench frame.

use super::Inventory;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

#[derive(Default)]
pub struct Scan {
    inventory: Option<Inventory>,
    pending: Option<Receiver<Result<Inventory, String>>>,
}

impl Scan {
    pub fn inventory(&self) -> Option<&Inventory> { self.inventory.as_ref() }
    pub fn busy(&self) -> bool { self.pending.is_some() }

    /// Keep the previous inventory until a successful replacement is available.
    pub fn start(&mut self, root: PathBuf, wake: impl FnOnce() + Send + 'static) -> Result<(), String> {
        if self.busy() { return Err("Folder scan already pending".into()); }
        let (send, receive) = mpsc::sync_channel(1);
        thread::Builder::new().name("explorer-scan".into()).spawn(move || {
            let result = Inventory::scan(&root);
            let _ = send.send(result);
            wake();
        }).map_err(|error| format!("Cannot start folder scan: {error}"))?;
        self.pending = Some(receive);
        Ok(())
    }

    /// Nonblocking. A failed refresh leaves the previous inventory available.
    pub fn poll(&mut self) -> Option<Result<(), String>> {
        let pending = self.pending.as_ref()?;
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Folder scan stopped".into()),
        };
        self.pending = None;
        Some(result.map(|inventory| { self.inventory = Some(inventory); }))
    }
}
