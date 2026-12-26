//! Each request has its own mutually authenticated TLS 1.3 connection.
//! Trust roots validate chains. Exact leaf certificates assign application roles.
use super::{
    Result,
    socket::{Socket, TIMEOUT},
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, pem::PemObject};
use rustls::server::WebPkiClientVerifier;
use rustls::{
    ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned,
};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::sync::Arc;
use voxy_scene::{ReplicationKey, certificate_fingerprint, derive_session_id};

const PROTOCOL: &[u8] = b"voxy-game/1";
const AUTH_KEY_FILE: &str = "auth.key";

type Certificate = CertificateDer<'static>;

fn certificates(path: &Path) -> Result<Vec<Certificate>> {
    let certs: Vec<_> = Certificate::pem_file_iter(path)?.collect::<std::result::Result<_, _>>()?;
    if certs.is_empty() || certs.len() > 32 {
        return Err(format!("expected 1..32 certificates in {}", path.display()).into());
    }
    Ok(certs)
}

fn roots(dir: &Path) -> Result<RootCertStore> {
    let mut store = RootCertStore::empty();
    for cert in certificates(&dir.join("ca.pem"))? {
        store.add(cert)?;
    }
    Ok(store)
}

fn key(path: &Path) -> Result<PrivateKeyDer<'static>> {
    Ok(PrivateKeyDer::from_pem_file(path)?)
}

/// Loads the optional shared replication key from a session directory.
/// A missing `auth.key` keeps legacy unauthenticated snapshot replies.
pub(super) fn optional_auth_key(dir: &Path) -> Result<Option<ReplicationKey>> {
    let path = dir.join(AUTH_KEY_FILE);
    ReplicationKey::read_optional_file(&path)
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

pub(super) struct Server {
    config: Arc<ServerConfig>,
    controller: Option<Certificate>,
    spectators: Vec<Certificate>,
    auth_key: Option<ReplicationKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Controller,
    Spectator,
}

impl Server {
    pub(super) fn load(dir: &Path) -> Result<Self> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let verifier = WebPkiClientVerifier::builder_with_provider(
            Arc::new(roots(dir)?),
            Arc::clone(&provider),
        )
        .build()?;
        let mut config = ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .with_client_cert_verifier(verifier)
            .with_single_cert(
                certificates(&dir.join("server.pem"))?,
                key(&dir.join("server.key"))?,
            )?;
        config.alpn_protocols = vec![PROTOCOL.to_vec()];
        config.send_tls13_tickets = 0;
        let operator = dir.join("controller.pem");
        let controller = if operator.try_exists()? {
            let mut list = certificates(&operator)?;
            if list.len() != 1 {
                return Err("controller.pem must contain exactly one leaf certificate".into());
            }
            list.pop()
        } else {
            None
        };
        let viewers = dir.join("spectators.pem");
        let spectators = if viewers.try_exists()? {
            certificates(&viewers)?
        } else {
            Vec::new()
        };
        if controller.is_none() && spectators.is_empty() {
            return Err("no authorized controller or spectators in the server directory".into());
        }
        if controller.as_ref().is_some_and(|c| spectators.contains(c)) {
            return Err("a controller cannot also be a spectator".into());
        }
        let auth_key = optional_auth_key(dir)?;
        Ok(Self {
            config: Arc::new(config),
            controller,
            spectators,
            auth_key,
        })
    }

    pub(super) fn has_controller(&self) -> bool {
        self.controller.is_some()
    }

    pub(super) fn auth_key(&self) -> Option<ReplicationKey> {
        self.auth_key.clone()
    }

    pub(super) fn accept(
        &self,
        mut socket: Socket,
    ) -> Result<(StreamOwned<ServerConnection, Socket>, Role, u64, [u8; 32])> {
        let mut conn = ServerConnection::new(Arc::clone(&self.config))?;
        while conn.is_handshaking() {
            conn.complete_io(&mut socket)?;
        }
        if conn.alpn_protocol() != Some(PROTOCOL) {
            return Err("missing Voxy session protocol".into());
        }
        let client = conn
            .peer_certificates()
            .and_then(|chain| chain.first())
            .ok_or("missing client identity")?;
        let role = if Some(client) == self.controller.as_ref() {
            Role::Controller
        } else if self.spectators.contains(client) {
            Role::Spectator
        } else {
            return Err("unregistered client identity".into());
        };
        let identity_session = derive_session_id(client.as_ref());
        let certificate_fingerprint = certificate_fingerprint(client.as_ref());
        Ok((
            StreamOwned::new(conn, socket),
            role,
            identity_session,
            certificate_fingerprint,
        ))
    }
}

pub(super) struct Client {
    config: Arc<ClientConfig>,
    server: ServerName<'static>,
    address: SocketAddr,
    identity_session: u64,
}

impl Client {
    pub(super) fn load(dir: &Path, server: &str, address: SocketAddr) -> Result<Self> {
        let mut config = ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .with_root_certificates(roots(dir)?)
        .with_client_auth_cert(
            certificates(&dir.join("client.pem"))?,
            key(&dir.join("client.key"))?,
        )?;
        config.alpn_protocols = vec![PROTOCOL.to_vec()];
        let leaf = certificates(&dir.join("client.pem"))?
            .into_iter()
            .next()
            .ok_or("missing client certificate")?;
        Ok(Self {
            config: Arc::new(config),
            server: ServerName::try_from(server.to_owned())?,
            address,
            identity_session: derive_session_id(leaf.as_ref()),
        })
    }

    pub(super) const fn identity_session_id(&self) -> u64 {
        self.identity_session
    }

    pub(super) fn connect(&self) -> Result<StreamOwned<ClientConnection, Socket>> {
        let mut socket = Socket::new(TcpStream::connect_timeout(&self.address, TIMEOUT)?);
        let mut conn = ClientConnection::new(Arc::clone(&self.config), self.server.clone())?;
        while conn.is_handshaking() {
            conn.complete_io(&mut socket)?;
        }
        if conn.alpn_protocol() != Some(PROTOCOL) {
            return Err("missing Voxy session protocol".into());
        }
        Ok(StreamOwned::new(conn, socket))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "voxy-tls-auth-{}-{unique}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn directory_auth_key_is_optional_and_strict() {
        let dir = temp_dir("key");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(optional_auth_key(&dir).unwrap().is_none());

        let key_path = dir.join(AUTH_KEY_FILE);
        std::fs::write(&key_path, format!("{}\n", "ab".repeat(32))).unwrap();
        let loaded = optional_auth_key(&dir).unwrap().unwrap();
        assert_eq!(
            format!("{loaded:?}"),
            "ReplicationKey([redacted])",
            "loaded key must stay redacted"
        );
        let expected = ReplicationKey::from_bytes([0xab; 32]);
        let mut server = voxy_scene::ReplicationServer::new(1, 1024);
        server
            .publish(
                voxy_scene::TickSnapshot::from_document(
                    1,
                    voxy_scene::SceneDocument {
                        version: 1,
                        objects: Vec::new(),
                    },
                )
                .unwrap(),
            )
            .unwrap();
        let reply = server
            .reply_authenticated(voxy_scene::SnapshotBaseline::Full, 1, &loaded)
            .unwrap();
        let mut client = voxy_scene::ReplicationClient::new();
        client.accept_authenticated(reply, &expected).unwrap();

        std::fs::write(&key_path, "zz".repeat(32)).unwrap();
        let error = optional_auth_key(&dir).unwrap_err().to_string();
        assert!(error.contains("invalid replication key"));

        std::fs::write(&key_path, vec![b'a'; 4096]).unwrap();
        assert!(optional_auth_key(&dir).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
