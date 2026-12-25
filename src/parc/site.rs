//! The museum's own sites, over HTTPS.

use super::{Archive, Museum, Refused};
use std::io::Read;
use std::sync::Arc;
use std::time::Duration;
use ureq::tls::{Certificate, RootCerts, TlsConfig};
use ureq::Agent;

/// Keeps its connections: a volume has thousands of small files.
pub struct Site(Agent);

impl Site {
    pub fn new() -> Site {
        let authorities: Vec<_> = rustls_native_certs::load_native_certs().certs.iter().map(|c| Certificate::from_der(c).to_owned()).collect();
        #[expect(deprecated, reason = "the newer provider needs a C compiler for every platform; ring is still kept up")]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder().root_certs(RootCerts::new_with_certs(&authorities)).unversioned_rustls_crypto_provider(provider).build();
        let config = Agent::config_builder()
            .tls_config(tls)
            .https_only(true)
            .user_agent("parc-mirror")
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .build();
        Site(config.into())
    }
}

impl Default for Site {
    fn default() -> Site {
        Site::new()
    }
}

impl Museum for Site {
    fn get(&self, archive: Archive, path: &str) -> Result<Box<dyn Read>, Refused> {
        match self.0.get(format!("https://{}/{path}", archive.host())).call() {
            Ok(answer) => Ok(Box::new(answer.into_body().into_reader())),
            Err(ureq::Error::StatusCode(403 | 404 | 410)) => Err(Refused::Gone),
            Err(ureq::Error::StatusCode(code)) if code < 500 && code != 429 => Err(Refused::Never(format!("status {code}"))),
            Err(e) => Err(Refused::Later(e.to_string())),
        }
    }
}
