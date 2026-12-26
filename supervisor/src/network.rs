//! Accès à la page depuis le réseau local, en HTTPS. Coupé tant que l'utilisateur ne l'a pas ouvert.

use crate::replace_file;
use crate::web::{App, router};
use axum::extract::connect_info::Connected;
use axum::serve::IncomingStream;
use serde_json::{Value, json};
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::{env, fs, io};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
// Déconseillé seulement parce qu'il ne résiste pas à de futurs ordinateurs quantiques. L'autre choix, aws-lc, est
// difficile à compiler sous Windows.
#[allow(deprecated)]
use tokio_rustls::rustls::crypto::ring::default_provider;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio_rustls::server::TlsStream;

pub struct Network {
    data: PathBuf,
    /// Le port de la page locale, plus un.
    pub port: u16,
    task: Mutex<Option<JoinHandle<()>>>,
    /// Dernier échec d'ouverture.
    error: Mutex<String>,
}

impl Network {
    pub fn new(data: PathBuf, port: u16) -> Self {
        Network { data, port: port.saturating_add(1), task: Mutex::default(), error: Mutex::default() }
    }

    /// Présent quand l'accès est ouvert : il l'est encore après un redémarrage.
    pub fn choice(&self) -> PathBuf {
        self.data.join("network")
    }

    pub fn is_open(&self) -> bool {
        self.task.lock().unwrap().is_some()
    }

    /// Seulement une adresse IP ou le nom de cette machine : un site extérieur ne peut pas se faire passer pour elle.
    pub fn is_host(&self, host: &str) -> bool {
        let Some((name, port)) = host.split_once(':') else { return false };
        let mine = host_name();
        port == self.port.to_string()
            && (name.parse::<Ipv4Addr>().is_ok() || name.eq_ignore_ascii_case(&mine) || name.eq_ignore_ascii_case(&format!("{mine}.local")))
    }

    pub fn state(&self) -> Value {
        let names = [my_address().map(|a| a.to_string()), Some(host_name()).filter(|n| !n.is_empty())];
        let addresses: Vec<String> = names.into_iter().flatten().map(|n| format!("https://{n}:{}/", self.port)).collect();
        let fingerprint = fs::read(self.data.join("tls.crt")).ok().and_then(|pem| CertificateDer::from_pem_slice(&pem).ok()).map(|c| fingerprint(&c));
        json!({"on": self.is_open(), "error": *self.error.lock().unwrap(), "addresses": addresses, "fingerprint": fingerprint})
    }

    fn close(&self) {
        if let Some(task) = self.task.lock().unwrap().take() {
            task.abort();
        }
    }
}

/// Au démarrage : rouvre l'accès s'il l'était.
pub async fn resume(app: &Arc<App>) {
    if app.network.choice().exists() {
        open(app).await;
    }
}

/// Ouvre ou coupe l'accès, et retient ce choix.
pub async fn set(app: &Arc<App>, on: bool) -> io::Result<()> {
    let choice = app.network.choice();
    if on {
        if !app.network.is_open() {
            open(app).await;
        }
        if app.network.is_open() {
            fs::write(choice, "")?;
        }
        return Ok(());
    }
    app.network.close();
    if choice.exists() { fs::remove_file(choice) } else { Ok(()) }
}

async fn open(app: &Arc<App>) {
    let result = start(app).await;
    *app.network.error.lock().unwrap() = result.err().unwrap_or_default();
}

async fn start(app: &Arc<App>) -> Result<(), String> {
    let network = &app.network;
    let (certificate, key) = identity(&network.data)?;
    #[allow(deprecated)]
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .and_then(|c| c.with_no_client_auth().with_single_cert(vec![certificate], key))
        .map_err(|e| e.to_string())?;
    let tcp = TcpListener::bind(("0.0.0.0", network.port)).await.map_err(|e| format!("port {}: {e}", network.port))?;
    let address = tcp.local_addr().map_err(|e| e.to_string())?;
    let (ready, connections) = mpsc::channel(32);
    let serve = axum::serve(Secure { connections, address }, router(app.clone(), true).into_make_service_with_connect_info::<Peer>());
    let task = tokio::spawn(async move {
        tokio::select! {
            _ = accept(tcp, TlsAcceptor::from(Arc::new(config)), ready) => {}
            _ = serve.into_future() => {}
        }
    });
    if let Some(old) = network.task.lock().unwrap().replace(task) {
        old.abort();
    }
    Ok(())
}

/// Reçoit les connexions du réseau local. Les échanges de clés se font à part : un client lent ne bloque personne.
async fn accept(tcp: TcpListener, tls: TlsAcceptor, ready: mpsc::Sender<(TlsStream<TcpStream>, SocketAddr)>) {
    let places = Arc::new(Semaphore::new(50));
    loop {
        let (stream, from) = match tcp.accept().await {
            Ok(connection) => connection,
            Err(_) => {
                sleep(Duration::from_secs(1)).await;
                continue;
            }
        };
        // Même si la box laisse passer une adresse d'Internet, elle est refusée ici.
        if !is_local(from) {
            continue;
        }
        let Ok(place) = places.clone().try_acquire_owned() else { continue };
        let (tls, ready) = (tls.clone(), ready.clone());
        tokio::spawn(async move {
            if let Ok(Ok(stream)) = timeout(Duration::from_secs(10), tls.accept(stream)).await {
                let _ = ready.send((stream, from)).await;
            }
            drop(place);
        });
    }
}

fn is_local(from: SocketAddr) -> bool {
    matches!(from, SocketAddr::V4(a) if a.ip().is_private() || a.ip().is_link_local() || a.ip().is_loopback())
}

/// Connexions déjà chiffrées, données à axum.
struct Secure {
    connections: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    address: SocketAddr,
}

impl axum::serve::Listener for Secure {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.connections.recv().await {
            Some(connection) => connection,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        Ok(self.address)
    }
}

/// D'où vient une connexion du réseau.
#[derive(Clone, Copy)]
pub struct Peer(SocketAddr);

impl Peer {
    /// Vrai pour un navigateur ouvert sur cette machine, avec son adresse du réseau.
    pub fn is_here(self) -> bool {
        self.0.ip().is_loopback() || my_address().is_some_and(|a| self.0.ip() == a)
    }
}

impl Connected<IncomingStream<'_, Secure>> for Peer {
    fn connect_info(stream: IncomingStream<'_, Secure>) -> Self {
        Peer(*stream.remote_addr())
    }
}

/// Certificat de cette machine, créé la première fois. Son empreinte ne change plus ensuite.
fn identity(data: &Path) -> Result<(CertificateDer<'static>, PrivateKeyDer<'static>), String> {
    let (certificate, key) = (data.join("tls.crt"), data.join("tls.key"));
    if !certificate.exists() || !key.exists() {
        let (new_certificate, new_key) = create().map_err(|e| e.to_string())?;
        replace_file(key.clone(), &new_key).map_err(|e| e.to_string())?;
        replace_file(certificate.clone(), &new_certificate).map_err(|e| e.to_string())?;
    }
    let certificate = CertificateDer::from_pem_slice(&fs::read(certificate).map_err(|e| e.to_string())?);
    let key = PrivateKeyDer::from_pem_slice(&fs::read(key).map_err(|e| e.to_string())?);
    Ok((certificate.map_err(|e| format!("tls.crt: {e}"))?, key.map_err(|e| format!("tls.key: {e}"))?))
}

fn create() -> Result<(String, String), rcgen::Error> {
    let mine = host_name();
    let mut names = vec!["localhost".to_string()];
    if !mine.is_empty() {
        names.extend([mine.clone(), format!("{mine}.local")]);
    }
    names.extend(my_address().map(|a| a.to_string()));
    let mut params = rcgen::CertificateParams::new(names)?;
    params.distinguished_name = rcgen::DistinguishedName::new();
    params.distinguished_name.push(rcgen::DnType::CommonName, "podcontrol-supervisor");
    params.extended_key_usages = vec![rcgen::ExtendedKeyUsagePurpose::ServerAuth];
    params.not_before = rcgen::date_time_ymd(2026, 1, 1);
    params.not_after = rcgen::date_time_ymd(2046, 1, 1);
    let key = rcgen::KeyPair::generate()?;
    Ok((params.self_signed(&key)?.pem(), key.serialize_pem()))
}

/// Empreinte telle que les navigateurs l'affichent.
fn fingerprint(certificate: &CertificateDer) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, certificate);
    digest.as_ref().iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

fn host_name() -> String {
    let name = if cfg!(windows) { env::var("COMPUTERNAME").ok() } else { fs::read_to_string("/etc/hostname").ok() };
    name.unwrap_or_default().trim().to_lowercase()
}

/// Adresse de cette machine sur son réseau. Rien n'est envoyé : le système dit seulement par où il passerait.
fn my_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() => Some(*a.ip()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_local_network_and_real_names() {
        for (address, local) in [("192.168.1.20:5", true), ("10.0.0.3:5", true), ("172.20.0.1:5", true), ("127.0.0.1:5", true), ("172.32.0.1:5", false), ("8.8.8.8:5", false), ("[::1]:5", false)] {
            assert_eq!(is_local(address.parse().unwrap()), local, "{address}");
        }
        let network = Network::new(PathBuf::new(), 8095);
        assert!(network.is_host("192.168.1.20:8096"));
        for host in ["evil.example:8096", "192.168.1.20:8095", "192.168.1.20", "192.168.1.20.evil.example:8096", ""] {
            assert!(!network.is_host(host), "{host}");
        }
    }
}
