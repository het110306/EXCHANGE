//! Loopback-only adapter. Core matching and journals remain synchronous.
mod agents;
mod protocol;
mod session;
mod venue;
mod worker;
mod stream;

use std::{env, io, sync::Arc};
use axum::{
    Extension, Json, Router, body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, Request, State, rejection::{BytesRejection, QueryRejection}},
    http::{StatusCode, HeaderMap, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use exchange::{accounts::Trader, multi::{Instrument, MultiSession, SYMBOLS}};
use protocol::Intent;
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{Failure, Queue};

#[derive(Clone)]
struct App {
    queue: Queue,
    pairs: Option<[Arc<tokio::sync::Mutex<Option<agents::crisis::Pair>>>;2]>,
    tokens: Arc<[String; 2]>,
}

impl App {
    fn authenticate(&self, token: &str) -> Option<Trader> {
        self.tokens.iter().position(|v| v == token).and_then(|i| Trader::new(i as u64 + 1))
    }
}

struct Problem(StatusCode, &'static str);
type Reply = Result<Json<Value>, Problem>;

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error":{"code":self.1}}))).into_response()
    }
}

impl From<Failure> for Problem {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Busy => Self(StatusCode::TOO_MANY_REQUESTS, "QueueFull"),
            Failure::Stopped => Self(StatusCode::SERVICE_UNAVAILABLE, "SequencerStopped"),
            Failure::Conflict => Self(StatusCode::CONFLICT, "RequestIdConflict"),
        }
    }
}

fn bad(code: &'static str) -> Problem {
    Problem(StatusCode::BAD_REQUEST, code)
}

// A derived struct can also deserialize from a positional JSON array. Require
// an object explicitly, and deserialize once so duplicate fields remain errors.
fn decode<T: serde::de::DeserializeOwned>(headers: &HeaderMap,
    input: Result<Bytes, BytesRejection>) -> Result<T, Problem>
{
    let mime = headers.get(header::CONTENT_TYPE).and_then(|h| h.to_str().ok())
        .and_then(|s| s.split(';').next()).unwrap_or("").trim();
    if !mime.eq_ignore_ascii_case("application/json") {
        return Err(Problem(StatusCode::UNSUPPORTED_MEDIA_TYPE, "ExpectedJson"));
    }
    let bytes = input.map_err(|e| match e.status() {
        StatusCode::PAYLOAD_TOO_LARGE => Problem(e.status(), "BodyTooLarge"),
        _ => bad("InvalidBody"),
    })?;
    if !bytes.trim_ascii_start().starts_with(b"{") { return Err(bad("InvalidBody")); }
    serde_json::from_slice(&bytes).map_err(|_| bad("InvalidBody"))
}

async fn authorize(State(app): State<App>, mut req: Request, next: Next) -> Result<Response, Problem> {
    let owner = req.headers().get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok()).and_then(|h| h.strip_prefix("Bearer "))
        .and_then(|token| app.authenticate(token))
        .ok_or(Problem(StatusCode::UNAUTHORIZED, "Unauthorized"))?;
    req.extensions_mut().insert(owner);
    let mut response = next.run(req).await;
    response.headers_mut().insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    Ok(response)
}

async fn submit(app: App, owner: Trader, intent: Intent) -> Result<Response, Problem> {
    let entry = session::Request { owner, intent }.validate().map_err(bad)?;
    let result = app.queue.run(move |w| w.submit(entry)).await??;
    let status = if result.get("error").is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    Ok((status, Json(result)).into_response())
}

async fn order(State(app): State<App>, Extension(owner): Extension<Trader>,
               headers: HeaderMap, body: Result<Bytes, BytesRejection>) -> Result<Response, Problem> {
    submit(app, owner, Intent::Order(decode(&headers, body)?)).await
}

async fn cancel(State(app): State<App>, Extension(owner): Extension<Trader>,
                headers: HeaderMap, body: Result<Bytes, BytesRejection>) -> Result<Response, Problem> {
    submit(app, owner, Intent::Cancel(decode(&headers, body)?)).await
}

async fn read(app: App, view: impl FnOnce(&MultiSession) -> Value + Send + 'static) -> Reply {
    Ok(Json(app.queue.run(move |w| {
        let engine = &w.session.engine;
        let mut response = view(engine);
        response["sequence"] = json!(engine.sequence().to_string());
        Ok(response)
    }).await?))
}

async fn instruments(State(app): State<App>) -> Reply {
    read(app, |_| json!({"instruments":SYMBOLS.map(|s| json!({
        "symbol":s.symbol(), "tick_paise":s.tick().to_string(), "lot_size":"1", "synthetic":true
    }))})).await
}

async fn account(State(app): State<App>, Extension(owner): Extension<Trader>) -> Reply {
    read(app, move |e| json!({"account":protocol::account(e, owner)})).await
}

async fn portfolio(State(app): State<App>, Extension(owner): Extension<Trader>) -> Reply {
    read(app, move |e| json!({"portfolio":protocol::portfolio(e, owner)})).await
}

async fn snapshot(State(app): State<App>, Extension(owner): Extension<Trader>) -> Reply {
    read(app, move |e| protocol::snapshot(e, owner)).await
}

fn symbol(path: Result<Path<String>, axum::extract::rejection::PathRejection>) -> Result<Instrument, Problem> {
    let Path(name) = path.map_err(|_| bad("InvalidPath"))?;
    Instrument::lookup(&name).map_err(|_| Problem(StatusCode::NOT_FOUND, "UnknownInstrument"))
}

async fn book(State(app): State<App>,
              path: Result<Path<String>, axum::extract::rejection::PathRejection>) -> Reply {
    let s = symbol(path)?;
    read(app, move |e| json!({"book":protocol::book(e, s)})).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    offset: Option<usize>,
    limit: Option<usize>,
}

async fn trades(State(app): State<App>,
                path: Result<Path<String>, axum::extract::rejection::PathRejection>,
                query: Result<Query<Page>, QueryRejection>) -> Reply {
    let s = symbol(path)?;
    let Query(page) = query.map_err(|_| bad("InvalidPage"))?;
    let limit = page.limit.unwrap_or(100);
    if !(1..=500).contains(&limit) { return Err(bad("InvalidPage")); }
    let offset = page.offset.unwrap_or(0);
    read(app, move |e| {
        let history = e.history(s);
        let items: Vec<_> = history.iter().skip(offset).take(limit)
            .map(|t| protocol::trade(t.maker, t.taker, t.lots, t.ticks)).collect();
        json!({"symbol":s.symbol(), "offset":offset.to_string(),
               "total":history.len().to_string(), "trades":items})
    }).await
}

async fn health(State(app): State<App>) -> Reply {
    let queue = app.queue.clone();
    Ok(Json(app.queue.run(move |w| Ok(w.health(&queue))).await?))
}

async fn agents(State(app):State<App>) -> Reply {
    Ok(Json(app.queue.run(|w| Ok(w.lab.as_ref().map(|lab|lab.view(&w.session.engine))
        .unwrap_or_else(||json!({"mode":"Unavailable"})))).await?))
}

async fn control(State(app):State<App>, headers:HeaderMap, body:Result<Bytes,BytesRejection>)->Reply {
    let action:agents::Control=decode(&headers,body)?;
    let result=app.queue.run(move |w|w.control(action)).await?;
    result.map_err(|code|Problem(StatusCode::CONFLICT,code))?;
    Ok(Json(json!({"accepted":true})))
}

async fn experiment(State(app):State<App>, Extension(owner):Extension<Trader>,
    headers:HeaderMap, body:Result<Bytes,BytesRejection>)->Reply {
    let req=decode(&headers,body)?;
    let slots=app.pairs.ok_or(bad("LabRequired"))?;
    let mut slot=slots[owner.get() as usize-1].clone().try_lock_owned()
        .map_err(|_|Problem(StatusCode::TOO_MANY_REQUESTS,"Busy"))?;
    tokio::task::spawn_blocking(move || {
        agents::crisis::submit(&mut slot,req).map(Json).map_err(|code|Problem(StatusCode::CONFLICT,code))
    }).await.map_err(|_|Problem(StatusCode::INTERNAL_SERVER_ERROR,"LabStopped"))?
}

fn routes(app: App) -> Router {
    Router::new()
        .route("/v1/experiment",post(experiment))
        .route("/v1/agents",get(agents).post(control))
        .route("/v1/orders", post(order))
        .route("/v1/cancellations", post(cancel))
        .route("/v1/account", get(account))
        .route("/v1/portfolio", get(portfolio))
        .route("/v1/books/{symbol}", get(book))
        .route("/v1/trades/{symbol}", get(trades))
        .route("/v1/instruments", get(instruments))
        .route("/v1/snapshot", get(snapshot))
        .route("/v1/health", get(health))
        .route_layer(middleware::from_fn_with_state(app.clone(), authorize))
        .route("/v1/ws", get(stream::upgrade))
        .fallback(|| async { Problem(StatusCode::NOT_FOUND, "UnknownRoute") })
        .method_not_allowed_fallback(|| async { Problem(StatusCode::METHOD_NOT_ALLOWED, "MethodNotAllowed") })
        .layer(DefaultBodyLimit::max(8192))
        .with_state(app)
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let tokens = ["EXCHANGE_TOKEN_1", "EXCHANGE_TOKEN_2"].map(|k| env::var(k).unwrap_or_default());
    if tokens[0] == tokens[1] || tokens.iter().any(|s|
        !(16..=128).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_graphic())) {
        return Err(io::Error::other("set distinct EXCHANGE_TOKEN_1 and EXCHANGE_TOKEN_2 (16–128 visible ASCII characters)"));
    }
    let args: Vec<_> = env::args().skip(1).collect();
    let (mode, port) = match args.as_slice() {
        [args @ .., flag, port] if flag == "--port" =>
            (args, port.parse::<u16>().map_err(|_| io::Error::other("invalid port"))?),
        args => (args, 8080),
    };
    let (session, log) = match mode {
        [flag] => session::Session::open(flag, None)?,
        [flag, path] => session::Session::open(flag, Some(path.as_ref()))?,
        _ => return Err(io::Error::other("gateway (--lab | --memory | --durable FILE | --resume FILE) [--port N]")),
    };
    let pairs=(session.engine.traders().count()>2).then(Default::default);
    let queue = Queue::start(session, log)?;
    let app = App { queue, pairs, tokens: Arc::new(tokens) };
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
    println!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, routes(app)).await
}
