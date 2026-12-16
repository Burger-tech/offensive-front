mod geography;
mod game;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{HeaderMap, StatusCode, Uri},
    response::IntoResponse,
    routing::get,
    Router,
};
use game::{Game, N};
use include_dir::{include_dir, Dir};
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::mpsc::{channel, Sender};
static SITE: Dir = include_dir!("$CARGO_MANIFEST_DIR/dist");
async fn file(uri: Uri) -> impl IntoResponse {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    if matches!(path, "offensive-front.exe" | "offensive-front-linux") {
        if let Some(dir) = std::env::var_os("FRONT_DOWNLOADS") {
            if let Ok(data) = std::fs::read(std::path::PathBuf::from(dir).join(path)) {
                return (
                    [
                        ("content-type", "application/octet-stream"),
                        ("content-disposition", "attachment"),
                    ],
                    data,
                )
                    .into_response();
            }
        }
    }
    if let Some(f) = SITE.get_file(path) {
        let mime = match path.rsplit('.').next().unwrap_or("") {
            "js" => "text/javascript",
            "css" => "text/css",
            "woff" => "font/woff",
            "woff2" => "font/woff2",
            _ => "text/html; charset=utf-8",
        };
        (
            [("content-type", mime), ("cache-control", "no-cache")],
            f.contents(),
        )
            .into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}
fn invite() -> Option<String> {
    let addr = std::env::args().nth(1).unwrap_or("0.0.0.0:5173".into());
    let addr: std::net::SocketAddr = addr.parse().ok()?;
    if !addr.ip().is_unspecified() {
        return Some(format!("http://{addr}/?lan=1"));
    }
    let route = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    route.connect("192.0.2.1:9").ok()?;
    Some(format!(
        "http://{}:{}/?lan=1",
        route.local_addr().ok()?.ip(),
        addr.port()
    ))
}
struct Seat {
    name: String,
    token: String,
    tx: Option<Sender<Message>>,
    left: Instant,
}
struct Room {
    game: Game,
    seats: Vec<Option<Seat>>,
    host: usize,
    started: bool,
    paused: bool,
    speed: usize,
    reset: bool,
}
type Shared = Arc<Mutex<Room>>;
fn text(v: Value) -> Message {
    Message::Text(v.to_string().into())
}
fn error(s: &str) -> Message {
    text(json!({"error":s}))
}
impl Room {
    fn new() -> Self {
        Self {
            game: Game::new(),
            seats: (0..=N).map(|_| None).collect(),
            host: 0,
            started: false,
            paused: false,
            speed: 1,
            reset: false,
        }
    }
    fn connected(&self, i: usize) -> bool {
        self.seats[i].as_ref().is_some_and(|s| s.tx.is_some())
    }
    fn join(&mut self, v: &Value, tx: Sender<Message>) -> Option<usize> {
        let token = v["token"].as_str().unwrap_or("");
        let returning = (1..=N).find(|&i| {
            self.seats[i]
                .as_ref()
                .is_some_and(|s| s.token == token && s.tx.is_none())
        });
        let id = returning.or_else(|| {
            (1..=N).find(|&i| self.seats[i].is_none() && self.game.realms[i].area > 0)
        })?;
        let name: String = v["name"]
            .as_str()
            .unwrap_or("")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || " _-".contains(*c))
            .take(14)
            .collect();
        let token = format!("{:032x}", rand::random::<u128>());
        if self.host == 0 {
            self.host = id
        }
        tx.try_send(text(
            json!({"id":id,"token":token,"snapshot":self.game.snapshot(),"invite":invite()}),
        ))
        .ok()?;
        self.seats[id] = Some(Seat {
            name: if name.trim().is_empty() {
                format!("Player {id}")
            } else {
                name
            },
            token,
            tx: Some(tx),
            left: Instant::now(),
        });
        self.broadcast();
        Some(id)
    }
    fn broadcast(&mut self) {
        let players: Vec<_> = self
            .seats
            .iter()
            .enumerate()
            .filter_map(|(id, seat)| {
                seat.as_ref()
                    .map(|s| json!({"id":id,"name":s.name,"online":s.tx.is_some()}))
            })
            .collect();
        let msg = text(
            json!({"players":players,"host":self.host,"started":self.started,"paused":self.paused,"speed":self.speed,"steps":self.game.steps,"winner":self.game.winner,"realms":&self.game.realms[1..],"tiles":self.game.delta,"reset":self.reset}),
        );
        self.game.delta.clear();
        self.reset = false;
        for s in self.seats.iter_mut().flatten() {
            if let Some(tx) = &s.tx {
                if tx.try_send(msg.clone()).is_err() {
                    s.tx = None;
                    s.left = Instant::now()
                }
            }
        }
    }
    fn command(&mut self, id: usize, v: Value) {
        if !self.connected(id) {
            return;
        }
        let key = v["key"].as_str().unwrap_or("");
        match key {
            "start"
                if self.host == id
                    && !self.started
                    && (1..=N).filter(|&i| self.connected(i)).count() >= 2 =>
            {
                self.started = true
            }
            "pause" if self.host == id && self.started => self.paused = !self.paused,
            "speed" if self.host == id => {
                self.speed = if self.speed == 4 { 1 } else { self.speed * 2 }
            }
            "reset" if self.host == id => {
                self.game = Game::new();
                self.started = false;
                self.speed = 1;
                self.paused = false;
                self.reset = true;
            }
            _ => {
                let arg = |k: &str| v[k].as_u64().unwrap_or(u64::MAX) as usize;
                if !self.started
                    || self.game.winner > 0
                    || !self.game.command(id, key, arg("a"), arg("b"))
                {
                    if let Some(tx) = self.seats[id].as_ref().and_then(|s| s.tx.as_ref()) {
                        let _ = tx.try_send(error(
                            "Order unavailable. Check your border, troops and supplies.",
                        ));
                    }
                    return;
                }
            }
        }

        if self.paused || !self.started || key == "pause" || key == "start" {
            self.broadcast()
        }
    }
    fn update(&mut self) {
        let mut changed = false;
        for s in &mut self.seats {
            if s.as_ref()
                .is_some_and(|s| s.tx.is_none() && s.left.elapsed() > Duration::from_secs(30))
            {
                *s = None;
                changed = true
            }
        }
        if !self.connected(self.host) {
            let next = (1..=N).find(|&i| self.connected(i)).unwrap_or(0);
            changed |= self.host != next;
            self.host = next;
        }
        if self.host == 0 {
            if self.started && self.seats.iter().all(Option::is_none) {
                *self = Self::new()
            }
            return;
        }
        if self.started && !self.paused && self.game.winner == 0 {
            let human: Vec<_> = self.seats.iter().map(Option::is_some).collect();
            for _ in 0..self.speed {
                self.game.tick(&human);
                if self.game.winner != 0 {
                    break;
                }
            }
            changed = true
        }
        if changed {
            self.broadcast()
        }
    }
}
async fn session(mut ws: WebSocket, room: Shared) {
    let Ok(Some(Ok(Message::Text(hello)))) =
        tokio::time::timeout(Duration::from_secs(15), ws.recv()).await
    else {
        return;
    };
    let Ok(v) = serde_json::from_str::<Value>(&hello) else {
        return;
    };
    let (tx, mut rx) = channel(64);
    let seat = room.lock().unwrap().join(&v, tx.clone());
    let Some(id) = seat else {
        let _ = ws
            .send(error("No open realms. Try again after the next match."))
            .await;
        return;
    };
    let mut last = Instant::now();
    let mut heartbeat = tokio::time::interval(Duration::from_secs(10));
    loop {
        tokio::select! {
               msg=rx.recv()=>{let Some(m)=msg else{break};if !matches!(tokio::time::timeout(Duration::from_secs(5),ws.send(m)).await,Ok(Ok(()))){break}},
               msg=ws.recv()=>match msg{
               Some(Ok(Message::Text(t)))=>{last=Instant::now();if let Ok(v)=serde_json::from_str::<Value>(&t){
               if v["key"]!="ping"{let mut r=room.lock().unwrap();if !r.seats[id].as_ref().and_then(|s|s.tx.as_ref()).is_some_and(|x|x.same_channel(&tx)){break}r.command(id,v)}
               }},
               Some(Ok(Message::Pong(_)))=>last=Instant::now(),
               Some(Ok(Message::Ping(_)))=>{},
               _=>break
               },
               _=heartbeat.tick()=>{
        let active=room.lock().unwrap().seats[id].as_ref().and_then(|s|s.tx.as_ref()).is_some_and(|x|x.same_channel(&tx));
        if !active||!matches!(tokio::time::timeout(Duration::from_secs(5),ws.send(Message::Ping(vec![].into()))).await,Ok(Ok(()))){break}
        }
               }
        if last.elapsed() > Duration::from_secs(75) {
            break;
        }
    }
    let mut r = room.lock().unwrap();
    if let Some(s) = &mut r.seats[id] {
        if s.tx.as_ref().is_some_and(|x| x.same_channel(&tx)) {
            s.tx = None;
            s.left = Instant::now();
            r.update();
            r.broadcast();
        }
    }
}
async fn upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(room): State<Shared>,
) -> impl IntoResponse {
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !headers
        .get("origin")
        .is_some_and(|v| v == format!("http://{host}").as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(1024)
        .on_upgrade(move |socket| session(socket, room))
}
#[tokio::main]
async fn main() {
    let addr = std::env::args().nth(1).unwrap_or("0.0.0.0:5173".into());
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Cannot bind game address");
    let room = Arc::new(Mutex::new(Room::new()));
    let shared = room.clone();
    tokio::spawn(async move {
        let mut clock = tokio::time::interval(Duration::from_millis(50));
        clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            clock.tick().await;
            shared.lock().unwrap().update()
        }
    });
    println!("Offensive Front running on {addr}. Keep this window open. Ctrl+C to stop.");
    if let Some(url) = invite() {
        println!("Join the LAN match at {url}")
    }
    let app = Router::new()
        .route("/ws", get(upgrade))
        .fallback(file)
        .with_state(room);
    axum::serve(listener, app).await.unwrap();
}
