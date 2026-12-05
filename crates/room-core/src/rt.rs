//! The Tokio runtime the network and LiveKit run on; views await what it
//! returns from GPUI's own executor.

use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::Runtime;

pub fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .thread_name("room-io")
            .enable_all()
            .build()
            .expect("the I/O runtime starts")
    })
}

/// Runs `fut` on the runtime; the returned future resolves on any executor.
pub fn io<F>(fut: F) -> impl Future<Output = F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    let handle = runtime().spawn(fut);
    async move { handle.await.expect("an I/O task panicked") }
}

/// Runs `fut` on the runtime and forgets it.
pub fn spawn<F>(fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    runtime().spawn(fut);
}
