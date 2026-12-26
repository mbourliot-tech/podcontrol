//! Page web et connexion par mot de passe.

use crate::alerts::Alerts;
use crate::fleet::{Edit, Fleet, now};
use crate::network::{self, Network, Peer};
use crate::{hex, random_hex, replace_file};
use argon2::Argon2;
use axum::extract::{ConnectInfo, Extension, Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

const SESSION: u64 = 12 * 3600;
pub const MIN_PASSWORD: usize = 10;
/// Signe de vie envoyé aux pages quand il n'y a rien d'autre à dire.
const ALIVE: Duration = Duration::from_secs(5);

pub struct App {
    pub fleet: Arc<Fleet>,
    data: PathBuf,
    pub port: u16,
    pub network: Network,
    pub alerts: Arc<Alerts>,
    /// « sel:empreinte » du mot de passe, vide avant le premier réglage.
    password: Mutex<String>,
    setup: String,
    /// Nom du cookie, différent à chaque lancement : deux superviseurs ouverts sur 127.0.0.1 le partageraient.
    cookie: String,
    /// Sessions ouvertes et leur heure de fin.
    sessions: Mutex<HashMap<String, u64>>,
    /// Un seul essai de mot de passe à la fois, ici et depuis le réseau : le réseau ne peut pas bloquer ce PC.
    trying: [tokio::sync::Mutex<()>; 2],
}

/// Vrai si la demande vient du réseau local, faux si elle vient de cette machine.
#[derive(Clone, Copy)]
struct Remote(bool);

type Shared = State<Arc<App>>;
type Failure = (StatusCode, Json<Value>);

fn failure(status: StatusCode, code: &str, detail: &str) -> Failure {
    (status, Json(json!({"error": code, "detail": detail})))
}

impl App {
    pub fn new(fleet: Arc<Fleet>, data: PathBuf, port: u16) -> Arc<Self> {
        let password = std::fs::read_to_string(data.join("password")).unwrap_or_default().trim().to_string();
        Arc::new(App {
            fleet,
            network: Network::new(data.clone(), port),
            alerts: Arc::new(Alerts::new(data.clone())),
            data,
            port,
            password: Mutex::new(password),
            setup: random_hex(8),
            cookie: format!("podcontrol_{}", random_hex(4)),
            sessions: Mutex::default(),
            trying: Default::default(),
        })
    }

    /// Code demandé pour choisir le mot de passe, tant qu'il n'y en a pas : il prouve que la personne
    /// voit la fenêtre du programme.
    pub fn setup_code(&self) -> Option<&str> {
        self.password.lock().unwrap().is_empty().then_some(&self.setup)
    }

    /// Adresse de la page, avec le code tant que le mot de passe n'est pas choisi.
    pub fn page(&self) -> String {
        let code = self.setup_code().map(|c| format!("#setup={c}")).unwrap_or_default();
        format!("http://127.0.0.1:{}/{code}", self.port)
    }

    /// Session donnée par le navigateur.
    fn token<'a>(&self, headers: &'a HeaderMap) -> Option<&'a str> {
        let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
        cookies.split(';').find_map(|c| c.trim().strip_prefix(&*self.cookie)?.strip_prefix('='))
    }

    fn is_open(&self, token: &str) -> bool {
        self.sessions.lock().unwrap().get(token).is_some_and(|end| *end > now())
    }

    async fn check(&self, password: &str) -> Result<(), Failure> {
        let stored = self.password.lock().unwrap().clone();
        let (salt, expected) = stored.split_once(':').unwrap_or_default();
        if expected.is_empty() || digest(password.into(), salt.into()).await != expected {
            // Au plus un essai raté par seconde, tous essais confondus.
            tokio::time::sleep(Duration::from_secs(1)).await;
            return Err(failure(StatusCode::FORBIDDEN, "password", ""));
        }
        Ok(())
    }

    async fn set_password(&self, password: &str) -> Result<(), Failure> {
        let stored = store_password(&self.data, password).await;
        *self.password.lock().unwrap() = stored.map_err(|e| failure(StatusCode::INTERNAL_SERVER_ERROR, "failed", &e))?;
        Ok(())
    }

    fn open_session(&self, remote: bool) -> Response {
        let token = random_hex(32);
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|_, end| *end > now());
        sessions.insert(token.clone(), now() + SESSION);
        let cookie = format!("{}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={SESSION}{}", self.cookie, if remote { "; Secure" } else { "" });
        ([(header::SET_COOKIE, cookie)], Json(json!({}))).into_response()
    }
}

/// Écrit l'empreinte du mot de passe et la renvoie.
pub async fn store_password(data: &std::path::Path, password: &str) -> Result<String, String> {
    let salt = random_hex(16);
    let digest = digest(password.into(), salt.clone()).await;
    if digest.is_empty() {
        return Err("argon2".into());
    }
    let stored = format!("{salt}:{digest}");
    replace_file(data.join("password"), &stored).map_err(|e| e.to_string())?;
    Ok(stored)
}

async fn digest(password: String, salt: String) -> String {
    let work = move || {
        let mut out = [0u8; 32];
        Argon2::default().hash_password_into(password.as_bytes(), salt.as_bytes(), &mut out).map(|_| hex(&out))
    };
    // Une erreur donne une empreinte vide, jamais égale à une vraie.
    tokio::task::spawn_blocking(work).await.ok().and_then(Result::ok).unwrap_or_default()
}

pub fn router(app: Arc<App>, remote: bool) -> Router {
    Router::new()
        .route("/", get(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], include_str!("../page/index.html")) }))
        .route("/style.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], include_str!("../page/style.css")) }))
        .route("/app.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], include_str!("../page/app.js")) }))
        .route("/api/session", get(session))
        .route("/api/setup", post(setup))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/password", post(change_password))
        .route("/api/network", get(|State(app): Shared| async move { Json(app.network.state()) }).post(set_network))
        .route("/api/alerts", get(|State(app): Shared| async move { Json(app.alerts.state()) }).post(set_alerts))
        .route("/api/state", get(|State(app): Shared| async move { Json(app.fleet.state()) }))
        .route("/api/news", get(news))
        .route("/api/machines", post(add))
        .route("/api/machines/{id}", delete(remove))
        .route("/api/machines/{id}/trust", post(trust))
        .route("/api/machines/{id}/edit", post(edit))
        .route("/api/machines/{id}/identity", post(identity))
        .route("/api/machines/{id}/terminal", post(terminal))
        .route("/api/machines/{id}/reconnect", post(reconnect))
        .route("/api/machines/{id}/history", get(history))
        .route("/api/machines/{id}/logs/{*container}", get(logs))
        .route("/api/machines/{id}/action", post(action))
        .layer(middleware::from_fn_with_state((app.clone(), Remote(remote)), guard))
        .with_state(app)
}

/// Vérifie chaque demande : adresse locale, même origine, session ouverte.
async fn guard(State((app, remote)): State<(Arc<App>, Remote)>, mut request: Request, next: Next) -> Response {
    request.extensions_mut().insert(remote);
    let headers = request.headers();
    let text = |name| headers.get(name).and_then(|v| v.to_str().ok());
    // Un site extérieur peut faire pointer son nom vers 127.0.0.1 : seul le nom demandé le trahit.
    // Le port peut différer : un passage SSH en utilise parfois un autre.
    let host = text(header::HOST).unwrap_or_default();
    let known = if remote.0 { app.network.is_open() && app.network.is_host(host) } else { ["127.0.0.1", "localhost"].contains(&host.split(':').next().unwrap_or_default()) };
    let scheme = if remote.0 { "https://" } else { "http://" };
    let same_origin = text(header::ORIGIN).is_none_or(|o| o.strip_prefix(scheme) == Some(host));
    let path = request.uri().path();
    let public = !path.starts_with("/api/") || ["/api/session", "/api/setup", "/api/login"].contains(&path);

    // Le premier mot de passe et l'accès au réseau ne se règlent que sur cette machine.
    let here_only = path == "/api/setup" || (path == "/api/network" && request.method() != Method::GET);

    let mut response = if !known || (request.method() != Method::GET && !same_origin) {
        StatusCode::FORBIDDEN.into_response()
    } else if remote.0 && here_only {
        failure(StatusCode::FORBIDDEN, "here-only", "").into_response()
    } else if !public && !app.token(headers).is_some_and(|t| app.is_open(t)) {
        failure(StatusCode::UNAUTHORIZED, "login", "").into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    for (name, value) in [
        ("content-security-policy", "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'none'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
    ] {
        headers.insert(name, value.parse().unwrap());
    }
    response
}

async fn session(State(app): Shared, Extension(remote): Extension<Remote>, headers: HeaderMap) -> Json<Value> {
    Json(json!({
        "setup": app.setup_code().is_some(),
        "open": app.token(&headers).is_some_and(|t| app.is_open(t)),
        "min_password": MIN_PASSWORD,
        "local": !remote.0,
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn setup(State(app): Shared, Json(body): Json<Value>) -> Result<Response, Failure> {
    let _one = app.trying[0].lock().await;
    let password = body["password"].as_str().unwrap_or_default();
    if app.setup_code().is_none() || body["code"].as_str().map(str::trim) != app.setup_code() {
        tokio::time::sleep(Duration::from_secs(1)).await;
        return Err(failure(StatusCode::FORBIDDEN, "code", ""));
    }
    if password.chars().count() < MIN_PASSWORD {
        return Err(failure(StatusCode::BAD_REQUEST, "short", ""));
    }
    app.set_password(password).await?;
    Ok(app.open_session(false))
}

/// Change le mot de passe et ferme toutes les autres sessions.
async fn change_password(State(app): Shared, Extension(remote): Extension<Remote>, Json(body): Json<Value>) -> Result<Response, Failure> {
    let _one = app.trying[usize::from(remote.0)].lock().await;
    let password = body["password"].as_str().unwrap_or_default();
    app.check(body["old"].as_str().unwrap_or_default()).await?;
    if password.chars().count() < MIN_PASSWORD {
        return Err(failure(StatusCode::BAD_REQUEST, "short", ""));
    }
    app.set_password(password).await?;
    app.sessions.lock().unwrap().clear();
    Ok(app.open_session(remote.0))
}

async fn login(State(app): Shared, Extension(remote): Extension<Remote>, Json(body): Json<Value>) -> Result<Response, Failure> {
    let _one = app.trying[usize::from(remote.0)].lock().await;
    app.check(body["password"].as_str().unwrap_or_default()).await?;
    Ok(app.open_session(remote.0))
}

async fn logout(State(app): Shared, headers: HeaderMap) -> Json<Value> {
    app.sessions.lock().unwrap().remove(app.token(&headers).unwrap_or_default());
    Json(json!({}))
}

async fn set_network(State(app): Shared, Json(body): Json<Value>) -> Result<Json<Value>, Failure> {
    let done = network::set(&app, body["on"] == true).await;
    done.map(|_| Json(app.network.state())).map_err(|e| failure(StatusCode::INTERNAL_SERVER_ERROR, "failed", &e.to_string()))
}

/// Enregistre l'adresse des alertes après un essai, la retire si elle est vide, ou refait un essai si elle manque.
async fn set_alerts(State(app): Shared, Json(body): Json<Value>) -> Result<Json<Value>, Failure> {
    let done = match body["url"].as_str().map(str::trim) {
        None => app.alerts.test().await,
        Some("") => app.alerts.clear(),
        Some(url) => app.alerts.set(url, body["fr"] == true).await,
    };
    done.map(|_| Json(app.alerts.state())).map_err(|e| failure(StatusCode::BAD_REQUEST, if e.is_empty() { "alert-address" } else { "alert-failed" }, &e))
}

/// Nouvelles en continu, jusqu'à la fin de la session.
async fn news(State(app): Shared, Extension(remote): Extension<Remote>, headers: HeaderMap) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let token = app.token(&headers).unwrap_or_default().to_string();
    let stream = BroadcastStream::new(app.fleet.news.subscribe())
        .take_while(move |_| app.is_open(&token) && (!remote.0 || app.network.is_open()))
        // Une page trop lente a manqué des messages : elle recharge tout.
        .map(|m| Ok(Event::default().data(m.as_deref().unwrap_or(r#"{"type":"reload"}"#))));
    Sse::new(stream).keep_alive(KeepAlive::new().interval(ALIVE).event(Event::default().event("alive").data("1")))
}

async fn add(State(app): Shared, Json(body): Json<Value>) -> Result<Json<Value>, Failure> {
    let text = |key: &str| body[key].as_str().unwrap_or_default();
    let port = body["port"].as_u64().and_then(|p| p.try_into().ok()).unwrap_or(0);
    let added = app.fleet.add(text("name"), text("address"), port, text("account"), text("group")).await;
    added.map(Json).map_err(|(code, detail)| failure(StatusCode::BAD_REQUEST, code, &detail))
}

async fn trust(State(app): Shared, Path(id): Path<String>, Json(body): Json<Value>) -> Result<Json<Value>, Failure> {
    let done = app.fleet.trust(&id, body["fingerprint"].as_str().unwrap_or_default()).await;
    done.map(|_| Json(json!({}))).map_err(|(code, detail)| failure(StatusCode::BAD_REQUEST, code, &detail))
}

async fn edit(State(app): Shared, Path(id): Path<String>, Json(body): Json<Edit>) -> Result<Json<Value>, Failure> {
    app.fleet.edit(&id, &body).map(Json).map_err(|(code, detail)| failure(StatusCode::BAD_REQUEST, code, &detail))
}

async fn identity(State(app): Shared, Path(id): Path<String>) -> Result<Json<Value>, Failure> {
    let renewed = app.fleet.renew(&id).await;
    renewed.map(Json).map_err(|(code, detail)| failure(StatusCode::BAD_REQUEST, code, &detail))
}

async fn terminal(State(app): Shared, Extension(remote): Extension<Remote>, peer: Option<Extension<ConnectInfo<Peer>>>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Failure> {
    // Depuis un autre appareil, le terminal s'ouvrirait sur le mauvais écran. Un passage SSH se voit à son port différent.
    let here = match peer {
        Some(Extension(ConnectInfo(peer))) => peer.is_here(),
        None => !remote.0 && headers.get(header::HOST).and_then(|h| h.to_str().ok()?.split(':').nth(1)) == Some(&app.port.to_string()),
    };
    let opened = tokio::task::spawn_blocking(move || app.fleet.terminal(&id, here)).await.unwrap_or_else(|e| Err(e.to_string()));
    opened.map(Json).map_err(|e| failure(StatusCode::BAD_REQUEST, "failed", &e))
}

async fn reconnect(State(app): Shared, Path(id): Path<String>) -> Result<Json<Value>, Failure> {
    let done = app.fleet.reconnect(&id);
    done.then(|| Json(json!({}))).ok_or_else(|| failure(StatusCode::NOT_FOUND, "failed", ""))
}

async fn history(State(app): Shared, Path(id): Path<String>) -> Result<Json<Value>, Failure> {
    app.fleet.averages(&id).map(Json).ok_or_else(|| failure(StatusCode::NOT_FOUND, "failed", ""))
}

async fn logs(State(app): Shared, Path((id, container)): Path<(String, String)>) -> Result<Json<Value>, Failure> {
    let logs = app.fleet.logs(&id, &container).await;
    logs.map(Json).map_err(|(code, detail)| failure(StatusCode::BAD_REQUEST, &code, &detail))
}

async fn action(State(app): Shared, Path(id): Path<String>, Json(body): Json<Value>) -> Result<Json<Value>, Failure> {
    let text = |key: &str| body[key].as_str().unwrap_or_default();
    let done = app.fleet.act(&id, text("action"), text("container")).await;
    done.map(|_| Json(json!({}))).map_err(|(code, detail)| failure(StatusCode::BAD_REQUEST, &code, &detail))
}

async fn remove(State(app): Shared, Path(id): Path<String>) -> Result<Json<Value>, Failure> {
    match app.fleet.remove(&id) {
        Ok(true) => Ok(Json(json!({}))),
        Ok(false) => Err(failure(StatusCode::NOT_FOUND, "failed", "")),
        Err(e) => Err(failure(StatusCode::INTERNAL_SERVER_ERROR, "failed", &e)),
    }
}
