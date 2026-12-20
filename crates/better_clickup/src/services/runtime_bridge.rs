//! The bridge between gpui and tokio.
//!
//! gpui's executor is not a tokio runtime, and reqwest needs one. One runtime is created at
//! startup and kept in a gpui global; [`RuntimeBridge::load`] is the way to reach it.

use std::panic::resume_unwind;

use anyhow::Context as _;
use gpui_kit::{App, Context, Global, Task};
use tokio::runtime::{Builder, Handle, Runtime};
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

    /// A runtime that never runs the work handed to it, for tests: no request a test sends ever
    /// gets an answer, so the test replays ClickUp's answers itself, whatever the timing.
    #[cfg(test)]
    pub fn silent() -> anyhow::Result<Self> {
        // Nothing drives a current-thread runtime but `block_on`, which nothing calls: work
        // spawned on it waits until the runtime is dropped.
        let runtime = Builder::new_current_thread()
            .build()
            .context("cannot start the silent tokio runtime")?;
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

/// Cancels the work on the runtime when the task waiting for it is dropped, so that work nobody
/// waits for anymore, such as a sign-in listening for the browser, stops holding what it holds.
struct AbortOnDrop<T>(JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        // Aborting work that already ended does nothing.
        self.0.abort();
    }
}
