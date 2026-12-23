//! `aether-net`: REST + Gateway connectivity for Aether.
//!
//! The [`Net`] handle is created once by the app; the UI pushes [`Command`]s
//! in and polls [`UiEvent`]s out. Nothing in here ever blocks the UI thread.

pub mod actor;
pub mod gateway;
pub mod rest;

pub use aether_common::endpoints;
pub use aether_common::events;
pub use events::{AccountUpdateKind, Command, GatewayState, LoginEvent, QrEvent, ToastKind, UiEvent};

/// Handle to the background network actor.
pub struct Net {
    pub tx: flume::Sender<Command>,
    pub rx: flume::Receiver<UiEvent>,
}

impl Net {
    /// Spawns a dedicated thread hosting the tokio runtime and the actor.
    pub fn spawn() -> Self {
        let (cmd_tx, cmd_rx) = flume::unbounded();
        let (ev_tx, ev_rx) = flume::unbounded();
        std::thread::Builder::new()
            .name("aether-net".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("aether-rt")
                    .enable_all()
                    .build()
                    .expect("failed to build tokio runtime");
                rt.block_on(actor::run(cmd_rx, ev_tx));
            })
            .expect("failed to spawn net thread");
        Self {
            tx: cmd_tx,
            rx: ev_rx,
        }
    }
}
