//! A slow network for loopback tests: a UDP proxy in front of the server. The way up has a rate,
//! a queue, delay, jitter and loss that can change at any time. The way down has the delay only,
//! or a rate of its own.

use std::collections::VecDeque;
use std::collections::hash_map::{Entry, HashMap};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::task::JoinSet;

/// Bytes of IP and UDP headers that a real link carries for each packet.
const HEADERS: u64 = 28;

#[derive(Debug, Clone, Copy)]
pub struct Link {
    /// `None` is unlimited.
    pub bps: Option<u64>,
    /// Most time that packets may wait for the link. More are dropped.
    pub queue: Duration,
    pub delay: Duration,
    pub jitter: Duration,
    /// Lost packets in ten thousand.
    pub loss: u32,
}

impl Link {
    pub fn rate(bps: u64) -> Self {
        Self {
            bps: Some(bps),
            queue: Duration::from_millis(200),
            ..Self::fast()
        }
    }

    pub fn fast() -> Self {
        Self {
            bps: None,
            queue: Duration::ZERO,
            delay: Duration::from_millis(10),
            jitter: Duration::ZERO,
            loss: 0,
        }
    }
}

struct Way {
    link: Link,
    free_at: Instant,
    last_out: Instant,
    random: u64,
    /// What went through, for the budget checks.
    passed: VecDeque<(Instant, u64)>,
}

impl Way {
    fn new(link: Link) -> Self {
        let now = Instant::now();
        Self {
            link,
            free_at: now,
            last_out: now,
            random: 0x9E37_79B9_7F4A_7C15,
            passed: VecDeque::new(),
        }
    }

    fn random(&mut self, below: u64) -> u64 {
        // xorshift: the same run every time.
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        self.random % below.max(1)
    }

    /// When the packet arrives, unless it is lost.
    fn admit(&mut self, bytes: usize, now: Instant) -> Option<Instant> {
        let bytes = bytes as u64 + HEADERS;
        if self.random(10_000) < u64::from(self.link.loss) {
            return None;
        }
        let mut out = now;
        if let Some(bps) = self.link.bps {
            let start = self.free_at.max(now);
            if start - now > self.link.queue {
                return None;
            }
            self.free_at = start + Duration::from_nanos(bytes * 8_000_000_000 / bps);
            out = self.free_at;
        }
        self.passed.push_back((now, bytes));
        let jitter = self.random(self.link.jitter.as_micros() as u64 + 1);
        out += self.link.delay + Duration::from_micros(jitter);
        // Jitter does not reorder.
        self.last_out = self.last_out.max(out);
        Some(self.last_out)
    }
}

type Shared = Arc<Mutex<Way>>;
type Packet = (Instant, Vec<u8>);

/// Ends with its value.
pub struct Shaper {
    pub addr: SocketAddr,
    up: Shared,
    down: Shared,
    _tasks: JoinSet<()>,
}

impl Shaper {
    pub async fn start(server: SocketAddr, up: Link, down: Link) -> Self {
        let front = Arc::new(UdpSocket::bind("127.0.0.1:0").await.expect("proxy socket"));
        let addr = front.local_addr().expect("proxy address");
        let up = Arc::new(Mutex::new(Way::new(up)));
        let down = Arc::new(Mutex::new(Way::new(down)));
        let mut tasks = JoinSet::new();
        tasks.spawn(accept(front, server, Arc::clone(&up), Arc::clone(&down)));
        Self {
            addr,
            up,
            down,
            _tasks: tasks,
        }
    }

    pub fn set_up(&self, link: Link) {
        self.up.lock().unwrap().link = link;
    }

    pub fn set_down(&self, link: Link) {
        self.down.lock().unwrap().link = link;
    }

    /// The most bytes that went up within any second since `since`, as a rate.
    pub fn busiest_second_up(&self, since: Instant) -> u64 {
        let way = self.up.lock().unwrap();
        let passed: Vec<_> = way.passed.iter().filter(|(at, _)| *at >= since).collect();
        let (mut first, mut sum, mut most) = (0, 0, 0);
        for (at, bytes) in &passed {
            sum += bytes;
            while *at - passed[first].0 > Duration::from_secs(1) {
                sum -= passed[first].1;
                first += 1;
            }
            most = most.max(sum);
        }
        most * 8
    }
}

/// Each address of a client gets a socket of its own towards the server.
async fn accept(front: Arc<UdpSocket>, server: SocketAddr, up: Shared, down: Shared) {
    let mut flows: HashMap<SocketAddr, mpsc::UnboundedSender<Packet>> = HashMap::new();
    let mut tasks = JoinSet::new();
    let mut buf = vec![0u8; 2_048];
    loop {
        let Ok((len, client)) = front.recv_from(&mut buf).await else {
            continue;
        };
        if let Entry::Vacant(flow) = flows.entry(client) {
            let back = Arc::new(UdpSocket::bind("127.0.0.1:0").await.expect("proxy socket"));
            back.connect(server).await.expect("proxy route");
            let (to_server, rx) = mpsc::unbounded_channel();
            tasks.spawn(deliver(rx, Arc::clone(&back), None));
            let (to_client, rx) = mpsc::unbounded_channel();
            tasks.spawn(deliver(rx, Arc::clone(&front), Some(client)));
            let down = Arc::clone(&down);
            tasks.spawn(async move {
                let mut buf = vec![0u8; 2_048];
                loop {
                    let Ok(len) = back.recv(&mut buf).await else {
                        continue;
                    };
                    let at = down.lock().unwrap().admit(len, Instant::now());
                    if let Some(at) = at {
                        let _ = to_client.send((at, buf[..len].to_vec()));
                    }
                }
            });
            flow.insert(to_server);
        }
        let at = up.lock().unwrap().admit(len, Instant::now());
        if let Some(at) = at {
            let _ = flows[&client].send((at, buf[..len].to_vec()));
        }
    }
}

async fn deliver(
    mut packets: mpsc::UnboundedReceiver<Packet>,
    socket: Arc<UdpSocket>,
    to: Option<SocketAddr>,
) {
    while let Some((at, packet)) = packets.recv().await {
        if at > Instant::now() {
            tokio::time::sleep_until(at.into()).await;
        }
        let _ = match to {
            Some(to) => socket.send_to(&packet, to).await,
            None => socket.send(&packet).await,
        };
    }
}
