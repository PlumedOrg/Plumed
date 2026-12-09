//! The real relay client and pairing code against a local relay that lies:
//! wrong protocol, tampered page, tampered, replayed, reordered or swapped
//! packets, garbage, truncated or stalled answers. A relay sees every packet
//! but holds no key: at worst it delays or drops audio, it never changes it.

use super::client::{ClientError, RelayClient, Room};
use super::incoming::test_audio::{opus_tone, start};
use super::protocol::test_phone::Phone;
use super::protocol::{Event, Outgoing, Pairing, Via};
use crate::utils::test_server::{ok_answer, one_shot};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use plumed_relay_protocol::page::{page_path, PAGE, PAGE_VERSION};
use plumed_relay_protocol::{
    codec, decode, desktop_inbox_path, encode, op, phone_inbox_path, Frame, PROTOCOL_VERSION,
    ROOMS_PATH, VERSION_PATH,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Inboxes = HashMap<String, Vec<Frame>>;
/// Decides what a poll of `path` returns, taking frames out of the inboxes.
type Deliver = Box<dyn FnMut(&str, &mut Inboxes) -> Vec<Frame> + Send>;

fn honest(path: &str, inboxes: &mut Inboxes) -> Vec<Frame> {
    inboxes.remove(path).unwrap_or_default()
}

pub(super) struct Relay {
    inboxes: Inboxes,
    rooms: u32,
    /// Answer to `/api/version`, `None` for a 404.
    version: Option<String>,
    /// A phone page file served with other content.
    pub(super) page: Option<(&'static str, Vec<u8>)>,
    /// Room creations still to answer with a 502, like a proxy whose
    /// connection to the relay was reset.
    pub(super) failing_rooms: u32,
    deliver: Deliver,
}

pub(super) type Shared = Arc<Mutex<Relay>>;

async fn handle(State(relay): State<Shared>, method: Method, uri: Uri, body: Bytes) -> Response {
    let mut relay = relay.lock().unwrap();
    let path = uri.path();
    if method == Method::GET && path == VERSION_PATH {
        return match &relay.version {
            Some(v) => v.clone().into_response(),
            None => StatusCode::NOT_FOUND.into_response(),
        };
    }
    if method == Method::POST && path == ROOMS_PATH {
        if relay.failing_rooms > 0 {
            relay.failing_rooms -= 1;
            return StatusCode::BAD_GATEWAY.into_response();
        }
        relay.rooms += 1;
        let n = relay.rooms;
        return format!(r#"{{"room":"room{n}","desktop":"desk{n}","phone":"phone{n}"}}"#)
            .into_response();
    }
    if let Some(asset) = PAGE
        .iter()
        .find(|a| page_path(PAGE_VERSION, a.path) == path)
    {
        let body = match &relay.page {
            Some((p, body)) if *p == asset.path => body.clone(),
            _ => asset.body.to_vec(),
        };
        return ([(header::CONTENT_TYPE, asset.content_type)], body).into_response();
    }
    match method {
        Method::POST => {
            let frames = decode(&body).unwrap();
            relay
                .inboxes
                .entry(path.to_string())
                .or_default()
                .extend(frames);
            StatusCode::OK.into_response()
        }
        // Long poll answered at once: the tests poll again
        Method::GET => {
            let Relay {
                inboxes, deliver, ..
            } = &mut *relay;
            let frames = deliver(path, inboxes);
            match frames.is_empty() {
                true => StatusCode::NO_CONTENT.into_response(),
                false => encode(&frames).into_response(),
            }
        }
        _ => StatusCode::OK.into_response(),
    }
}

/// Starts a relay speaking our protocol and delivering honestly.
pub(super) async fn relay() -> (RelayClient, Shared) {
    let shared = Arc::new(Mutex::new(Relay {
        inboxes: Inboxes::new(),
        rooms: 0,
        version: Some(version_answer(PROTOCOL_VERSION, &[PAGE_VERSION])),
        page: None,
        failing_rooms: 0,
        deliver: Box::new(honest),
    }));
    let app = axum::Router::new()
        .fallback(handle)
        .with_state(shared.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (client(&format!("http://{addr}")), shared)
}

fn client(origin: &str) -> RelayClient {
    RelayClient::new(origin.to_string()).unwrap()
}

fn version_answer(protocol: &str, pages: &[u32]) -> String {
    serde_json::json!({ "protocol": protocol, "pages": pages }).to_string()
}

/// One desktop and the phone it paired, through the relay: the QR code's
/// lobby, then the private room the desktop hands over in `BOUND`.
struct Session {
    lobby: Room,
    private: Room,
    pairing: Pairing,
    phone: Phone,
    /// Every packet the phone sent, by sequence number (it resends from there).
    sent: Vec<Frame>,
}

impl Session {
    async fn pair(client: &RelayClient) -> Self {
        let lobby = client.create_room().await.unwrap();
        let private = client.create_room().await.unwrap();
        let pairing = Pairing::new().unwrap();
        let phone = Phone::scan(&pairing);
        let mut session = Session {
            lobby,
            private,
            pairing,
            phone,
            sent: Vec::new(),
        };
        let lobby = session.lobby.clone();
        session
            .phone_posts(client, &lobby, &[session.phone.hello()])
            .await;
        let frames = client.poll(&session.lobby).await.unwrap();
        let step = session.pairing.on_frame(frames[0].clone()).unwrap();
        let Some(Event::Fingerprint(code)) = step.event else {
            panic!("no fingerprint");
        };
        let bound = format!("{}.{}", session.private.id, session.private.phone_secret);
        let step = session.pairing.confirm(&code, Some(&bound)).unwrap();
        session.desktop_posts(client, step.send).await;
        assert_eq!(
            session.phone_reads(client, &lobby).await,
            [(1, op::BOUND, bound.into_bytes())]
        );
        session
    }

    async fn phone_posts(&self, client: &RelayClient, room: &Room, frames: &[Frame]) {
        let path = desktop_inbox_path(&room.id);
        client
            .send_to(&path, &room.phone_secret, frames)
            .await
            .unwrap();
    }

    async fn desktop_posts(&self, client: &RelayClient, send: Vec<Outgoing>) {
        for out in send {
            let room = match out.via {
                Via::Lobby => &self.lobby,
                Via::Private => &self.private,
            };
            client.send(room, &out.inbox, &[out.frame]).await.unwrap();
        }
    }

    /// The phone records `ops` (START payload, AUDIO payloads, END).
    async fn record(&mut self, client: &RelayClient, ops: &[(u8, Vec<u8>)]) {
        let frames: Vec<Frame> = ops
            .iter()
            .map(|(code, payload)| self.phone.op(*code, payload))
            .collect();
        self.sent.extend(frames.iter().cloned());
        self.phone_posts(client, &self.private, &frames).await;
    }

    /// The desktop polls its private room once and handles what came: its
    /// events, its answers posted back to the phone.
    async fn desktop_reads(&mut self, client: &RelayClient) -> Vec<Event> {
        let mut events = Vec::new();
        for frame in client.poll(&self.private).await.unwrap() {
            let step = self.pairing.on_frame(frame).unwrap();
            events.extend(step.event);
            self.desktop_posts(client, step.send).await;
        }
        events
    }

    /// What the phone got in `room`: (seq, op, payload) of each packet it
    /// could open.
    async fn phone_reads(&self, client: &RelayClient, room: &Room) -> Vec<(u64, u8, Vec<u8>)> {
        let path = phone_inbox_path(&room.id, &self.phone.inbox);
        let frames = client.poll_from(&path, &room.phone_secret).await.unwrap();
        frames
            .into_iter()
            .filter_map(|frame| {
                self.phone.open_full(&Outgoing {
                    via: Via::Private,
                    inbox: self.phone.inbox.clone(),
                    frame,
                })
            })
            .collect()
    }

    /// Like the phone page: an ACK naming the last packet received in order
    /// makes it send every later one again.
    async fn phone_resends(&self, client: &RelayClient) {
        for (_, code, payload) in self.phone_reads(client, &self.private).await {
            if code == op::ACK {
                let last = u64::from_be_bytes(payload.try_into().unwrap()) as usize;
                self.phone_posts(client, &self.private, &self.sent[last..])
                    .await;
            }
        }
    }
}

/// START at 16 kHz in PCM, two AUDIO packets, END: pcm [1, 2, 3].
fn pcm_recording() -> Vec<(u8, Vec<u8>)> {
    vec![
        (op::START, start(16000, codec::PCM)),
        (op::AUDIO, vec![1, 0, 2, 0]),
        (op::AUDIO, vec![3, 0]),
        (op::END, vec![]),
    ]
}

fn pcm_event() -> Event {
    Event::Recording {
        pcm: vec![1, 2, 3],
        sample_rate: 16000,
    }
}

#[tokio::test]
async fn an_honest_relay_carries_pcm_and_opus() {
    let (client, _) = relay().await;
    client.check_version().await.unwrap();
    client.check_page().await.unwrap();
    let mut s = Session::pair(&client).await;
    s.record(&client, &pcm_recording()).await;
    assert_eq!(s.desktop_reads(&client).await, [pcm_event()]);

    let (_, payloads) = opus_tone(16000);
    let mut ops = vec![(op::START, start(16000, codec::OPUS))];
    ops.extend(payloads.into_iter().map(|p| (op::AUDIO, p)));
    ops.push((op::END, vec![]));
    s.record(&client, &ops).await;
    let events = s.desktop_reads(&client).await;
    let [Event::Recording { pcm, sample_rate }] = events.as_slice() else {
        panic!("expected one recording, got {events:?}");
    };
    assert_eq!((*sample_rate, pcm.len()), (16000, 16000));
}

#[tokio::test]
async fn a_relay_on_another_protocol_or_page_is_refused() {
    let (client, relay) = relay().await;
    let cases = [
        (Some(version_answer("4.0.0", &[PAGE_VERSION])), "4.0.0"),
        (
            Some(version_answer(&"9".repeat(64), &[PAGE_VERSION])),
            "truncated",
        ),
        (None, "404"),
        (
            Some(version_answer(PROTOCOL_VERSION, &[PAGE_VERSION + 1])),
            "newer page",
        ),
        (Some(version_answer(PROTOCOL_VERSION, &[])), "no page"),
        (Some("not json".to_string()), "garbage"),
    ];
    for (answer, case) in cases {
        relay.lock().unwrap().version = answer;
        let result = client.check_version().await;
        let ok = match (case, &result) {
            ("4.0.0", Err(ClientError::ProtocolMismatch(Some(v)))) => v == "4.0.0",
            ("truncated", Err(ClientError::ProtocolMismatch(Some(v)))) => v.len() == 32,
            ("404", Err(ClientError::ProtocolMismatch(None))) => true,
            ("newer page", Err(ClientError::PageMissing { app_outdated })) => *app_outdated,
            ("no page", Err(ClientError::PageMissing { app_outdated })) => !app_outdated,
            ("garbage", Err(ClientError::Invalid(_))) => true,
            _ => false,
        };
        assert!(ok, "{case}: {result:?}");
    }
}

#[tokio::test]
async fn any_change_to_the_phone_page_stops_phonemic() {
    let (client, relay) = relay().await;
    for asset in PAGE {
        let mut flipped = asset.body.to_vec();
        let middle = flipped.len() / 2;
        flipped[middle] ^= 1;
        // One flipped bit, or one byte added (an injected script would be more)
        for tampered in [flipped, [asset.body, b" "].concat()] {
            relay.lock().unwrap().page = Some((asset.path, tampered));
            assert!(
                matches!(client.check_page().await, Err(ClientError::PageTampered)),
                "{}",
                asset.path
            );
        }
    }
    relay.lock().unwrap().page = None;
    client.check_page().await.unwrap();
}

#[tokio::test]
async fn a_tampered_packet_is_dropped_and_the_resent_one_is_intact() {
    let (client, relay) = relay().await;
    let mut s = Session::pair(&client).await;
    let desktop = desktop_inbox_path(&s.private.id);
    // Flips one bit of the first AUDIO packet (sent second), once
    let mut done = false;
    relay.lock().unwrap().deliver = Box::new(move |path, inboxes| {
        let mut frames = honest(path, inboxes);
        if path == desktop && !done && frames.len() > 1 {
            if let Frame::Binary(packet) = &mut frames[1] {
                let i = packet.len() / 2;
                packet[i] ^= 1;
                done = true;
            }
        }
        frames
    });
    s.record(&client, &pcm_recording()).await;
    assert_eq!(s.desktop_reads(&client).await, []);
    s.phone_resends(&client).await;
    assert_eq!(s.desktop_reads(&client).await, [pcm_event()]);
}

#[tokio::test]
async fn replayed_packets_count_once() {
    let (client, relay) = relay().await;
    let mut s = Session::pair(&client).await;
    let desktop = desktop_inbox_path(&s.private.id);
    // Delivers every packet twice, and every past packet again on each poll
    let mut past: Vec<Frame> = Vec::new();
    relay.lock().unwrap().deliver = Box::new(move |path, inboxes| {
        let frames = honest(path, inboxes);
        if path != desktop {
            return frames;
        }
        let doubled: Vec<Frame> = frames.iter().flat_map(|f| [f.clone(), f.clone()]).collect();
        let mut out = past.clone();
        out.extend(doubled);
        past.extend(frames);
        out
    });
    s.record(&client, &pcm_recording()).await;
    assert_eq!(s.desktop_reads(&client).await, [pcm_event()]);
    // The next poll replays the whole recording: nothing new
    s.phone_posts(&client, &s.private, &[]).await;
    assert_eq!(s.desktop_reads(&client).await, []);
}

#[tokio::test]
async fn reordered_packets_wait_for_the_resend() {
    let (client, relay) = relay().await;
    let mut s = Session::pair(&client).await;
    let desktop = desktop_inbox_path(&s.private.id);
    let mut done = false;
    relay.lock().unwrap().deliver = Box::new(move |path, inboxes| {
        let mut frames = honest(path, inboxes);
        if path == desktop && !done && frames.len() > 1 {
            frames.reverse();
            done = true;
        }
        frames
    });
    s.record(&client, &pcm_recording()).await;
    assert_eq!(s.desktop_reads(&client).await, []);
    s.phone_resends(&client).await;
    assert_eq!(s.desktop_reads(&client).await, [pcm_event()]);
}

#[tokio::test]
async fn a_relay_swapping_two_sessions_gets_nothing_through() {
    let (client, relay) = relay().await;
    let mut a = Session::pair(&client).await;
    let mut b = Session::pair(&client).await;
    let (inbox_a, inbox_b) = (
        desktop_inbox_path(&a.private.id),
        desktop_inbox_path(&b.private.id),
    );
    let swap = Arc::new(Mutex::new(true));
    let swapping = swap.clone();
    relay.lock().unwrap().deliver = Box::new(move |path, inboxes| {
        let other = match path {
            p if p == inbox_a => &inbox_b,
            p if p == inbox_b => &inbox_a,
            _ => path,
        };
        match *swapping.lock().unwrap() {
            true => honest(other, inboxes),
            false => honest(path, inboxes),
        }
    });
    a.record(&client, &pcm_recording()).await;
    b.record(&client, &pcm_recording()).await;
    // Each desktop gets the other phone's packets: not under its key, ignored
    assert_eq!(a.desktop_reads(&client).await, []);
    assert_eq!(b.desktop_reads(&client).await, []);
    assert!(a.phone_reads(&client, &a.private).await.is_empty());
    *swap.lock().unwrap() = false;
    // The swapped recording is lost (a START may jump over a gap), never
    // altered: the next one comes through intact
    let next = vec![
        (op::START, start(16000, codec::PCM)),
        (op::AUDIO, vec![4, 0]),
        (op::END, vec![]),
    ];
    a.record(&client, &next).await;
    let expected = Event::Recording {
        pcm: vec![4],
        sample_rate: 16000,
    };
    assert_eq!(a.desktop_reads(&client).await, [expected]);
}

#[tokio::test]
async fn garbage_truncated_or_stalled_answers_are_errors() {
    let poll =
        |client: RelayClient| async move { client.poll_from("/api/rooms/r/desktop", "s").await };
    // Not frames
    let addr = one_shot(ok_answer(5, b"\xff\xff\xff\xff\xff"), Duration::ZERO).await;
    let result = poll(client(&format!("http://{addr}"))).await;
    assert!(matches!(result, Err(ClientError::Invalid(_))), "{result:?}");
    // Announces more than it sends, then closes
    let addr = one_shot(ok_answer(1000, &[0; 10]), Duration::ZERO).await;
    let result = poll(client(&format!("http://{addr}"))).await;
    assert!(matches!(result, Err(ClientError::Network(_))), "{result:?}");
    // Slow loris: the headers, then nothing
    let addr = one_shot(ok_answer(1000, &[0; 10]), Duration::from_secs(30)).await;
    let slow = RelayClient::with_timeout(format!("http://{addr}"), Duration::from_millis(300));
    let started = Instant::now();
    let result = poll(slow.unwrap()).await;
    assert!(matches!(result, Err(ClientError::Network(_))), "{result:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
}
