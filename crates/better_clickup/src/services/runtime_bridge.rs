//! The bridge between gpui and tokio.
//!
//! gpui's executor is not a tokio runtime, and reqwest needs one. One runtime is created at
//! startup and kept in a gpui global; [`RuntimeBridge::load`] is the way to reach it,
//! [`RuntimeBridge::stream`] for work that tells several things over time, and
//! [`RuntimeBridge::detach`] for work whose output nobody waits for.

use std::panic::resume_unwind;

use anyhow::Context as _;
use gpui_kit::{App, Context, Global, Task};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::task::JoinHandle;

/// Network work is I/O bound, so a small fixed pool is enough.
const WORKER_THREADS: usize = 2;

/// The tokio runtime that runs all network work.
pub struct RuntimeBridge {
    runtime: Runtime,
}

impl Global for RuntimeBridge {}

impl RuntimeBridge {
    /// Creates the runtime. Called once, before the application runs.
    pub fn new() -> anyhow::Result<Self> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(WORKER_THREADS)
            .thread_name("network")
            .enable_all()
            .build()
            .context("cannot start the tokio runtime")?;
        Ok(Self { runtime })
    }

    /// A handle to the runtime, for the HTTP client gpui loads images with: gpui calls it from
    /// its own executor, outside any entity.
    pub fn handle(&self) -> Handle {
        self.runtime.handle().clone()
    }

    /// Makes the bridge reachable from every context of the application.
    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
    }

    /// Runs `work` on the tokio runtime, then applies its output to the entity on the UI thread.
    ///
    /// The caller keeps the returned task: dropping it cancels the work on the runtime and
    /// discards its output.
    pub fn load<E, T>(
        work: impl Future<Output = T> + Send + 'static,
        apply: impl FnOnce(&mut E, T, &mut Context<E>) + 'static,
        cx: &mut Context<E>,
    ) -> Task<()>
    where
        E: 'static,
        T: Send + 'static,
    {
        let mut running = AbortOnDrop(cx.global::<Self>().runtime.spawn(work));
        cx.spawn(async move |entity, cx| match (&mut running.0).await {
            Ok(output) => {
                // An entity released in the meantime has nothing left to update.
                entity
                    .update(cx, |entity, cx| apply(entity, output, cx))
                    .ok();
            }
            // A panic in the work is a bug: it surfaces here instead of leaving the entity
            // waiting forever.
            Err(error) if error.is_panic() => resume_unwind(error.into_panic()),
            // The work was cancelled, which only happens when the runtime shuts down.
            Err(_) => {}
        })
    }
}

impl RuntimeBridge {
    /// Runs on the tokio runtime the work `start` makes, and applies each item it sends to the
    /// entity on the UI thread, in order.
    ///
    /// The caller keeps the returned task: dropping it cancels the work on the runtime and
    /// discards what it has not applied yet.
    pub fn stream<E, T, W>(
        start: impl FnOnce(UnboundedSender<T>) -> W,
        mut apply: impl FnMut(&mut E, T, &mut Context<E>) + 'static,
        cx: &mut Context<E>,
    ) -> Task<()>
    where
        E: 'static,
        T: Send + 'static,
        W: Future<Output = ()> + Send + 'static,
    {
        let (sender, mut receiver) = unbounded_channel();
        let running = AbortOnDrop(cx.global::<Self>().runtime.spawn(start(sender)));
        cx.spawn(async move |entity, cx| {
            // Held until the task ends or is dropped, which cancels the work.
            let _running = running;
            while let Some(item) = receiver.recv().await {
                if entity
                    .update(cx, |entity, cx| apply(entity, item, cx))
                    .is_err()
                {
                    // The entity is released: nothing is left to update.
                    break;
                }
            }
        })
    }

    /// Runs `work` on the tokio runtime to its end, whatever becomes of the caller: for work
    /// whose output nobody waits for, such as telling the Gateway that the user signed out.
    pub fn detach(work: impl Future<Output = ()> + Send + 'static, cx: &App) {
        // Dropping the handle leaves the work running on its own.
        drop(cx.global::<Self>().runtime.spawn(work));
    }
}

/// Cancels the work on the runtime when the task waiting for it is dropped, so that work nobody
/// waits for anymore, such as a sign-in listening for the browser, stops holding what it holds.
struct AbortOnDrop<T>(JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        // Aborting work that already ended does nothing.
        self.0.abort();
    }
}
