//! The Tokio runtime the network and LiveKit run on; views await what it
//! returns from GPUI's own executor.

use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::Runtime;

pub fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        // reqwest brings rustls's aws-lc-rs and LiveKit's websocket brings
        // ring; with both, rustls can't choose, and the first wss:// meeting
        // panics. One is chosen here, before any connection; Err only means
        // one was already chosen.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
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

#[cfg(test)]
mod tests {
    #[test]
    fn secure_connections_have_a_crypto_provider() {
        super::runtime();
        let config = rustls::ClientConfig::builder()
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth();
        assert!(!config.crypto_provider().cipher_suites.is_empty());
    }
}
