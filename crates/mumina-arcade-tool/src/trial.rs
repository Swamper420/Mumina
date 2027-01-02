//! Runs a game's halves against each other in this process. Every frame of the game happens,
//! at its time or, on a slow computer, later.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use clap::Args;
use mumina_arcade::abi::{
    ClientCall, ClientEvent, ClientStart, MAX_KEYS, Player, PlayerId, Reply, Screen, ServerCall,
    ServerEvent, To,
};
use mumina_arcade::package::Package;
use mumina_arcade::{Rooms, decode, encode};
use mumina_arcade_gpu::Gpu;
use mumina_arcade_host::{Host, Limits, Module, Picture, Sandbox};

use crate::script::Step;

#[derive(Args)]
pub struct Options {
    pub game: PathBuf,
    /// Players to join
    #[arg(long, default_value_t = 1)]
    players: u32,
    /// Seconds in the game
    #[arg(long, default_value_t = 5.)]
    seconds: f64,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 720)]
    height: u32,
    /// Save the first player's last picture as a PNG
    #[arg(long)]
    picture: Option<PathBuf>,
    /// Write the first player's frames as raw RGBA bytes (e.g. to a FIFO for ffmpeg)
    #[arg(long)]
    raw_video: Option<PathBuf>,
    /// Time in seconds at which `--raw-video` starts recording
    #[arg(long, default_value_t = 0.)]
    from: f64,
    /// What the first player does and when: 1.5:Enter presses a key, 2:+ArrowUp holds it,
    /// 4:-ArrowUp lets go, "3:tap 100,200" clicks and "3:touch 100,200" leaves a finger there
    #[arg(long = "do", value_name = "SECONDS:ACTION")]
    steps: Vec<Step>,
    /// Pretend there is no graphics card
    #[arg(long)]
    no_gpu: bool,
    /// Pretend to be a phone
    #[arg(long)]
    touch: bool,
}

/// What a half did while it handled an event.
#[derive(Default)]
struct Outbox {
    server: Vec<ServerCall>,
    client: Vec<ClientCall>,
    picture: Option<(u32, u32, Vec<u8>)>,
}

type Shared<T> = Arc<Mutex<T>>;

struct FakeHost {
    who: String,
    out: Shared<Outbox>,
    saved: BTreeMap<String, serde_bytes::ByteBuf>,
    gpu: Option<Shared<Gpu>>,
}

fn with<T, R>(shared: &Shared<T>, f: impl FnOnce(&mut T) -> R) -> R {
    f(&mut shared.lock().unwrap_or_else(PoisonError::into_inner))
}

impl FakeHost {
    fn keys(&self, prefix: &str, after: Option<&str>) -> Reply {
        let keys = self.saved.keys();
        let keys = keys.filter(|k| k.starts_with(prefix) && after.is_none_or(|a| k.as_str() > a));
        Reply::Keys(keys.take(MAX_KEYS).cloned().collect())
    }
}

impl Host for FakeHost {
    fn call(&mut self, call: &[u8]) -> Reply {
        if self.who == "server" {
            match decode::<ServerCall>(call) {
                Some(ServerCall::Get { key }) => Reply::Value(self.saved.get(&key).cloned()),
                Some(ServerCall::Put { key, value }) => {
                    self.saved.insert(key, value);
                    Reply::Done
                }
                Some(ServerCall::Delete { key }) => {
                    self.saved.remove(&key);
                    Reply::Done
                }
                Some(ServerCall::Keys { prefix, after }) => self.keys(&prefix, after.as_deref()),
                Some(other) => {
                    with(&self.out, |out| out.server.push(other));
                    Reply::Done
                }
                None => Reply::Error("unknown call".into()),
            }
        } else {
            match decode::<ClientCall>(call) {
                Some(ClientCall::Get { key }) => Reply::Value(self.saved.get(&key).cloned()),
                Some(ClientCall::Put { key, value }) => {
                    self.saved.insert(key, value);
                    Reply::Done
                }
                Some(ClientCall::Delete { key }) => {
                    self.saved.remove(&key);
                    Reply::Done
                }
                Some(ClientCall::Keys { prefix, after }) => self.keys(&prefix, after.as_deref()),
                Some(other) => {
                    with(&self.out, |out| out.client.push(other));
                    Reply::Done
                }
                None => Reply::Error("unknown call".into()),
            }
        }
    }

    fn present(&mut self, picture: Picture<'_>) {
        let picture = (picture.width, picture.height, picture.rgba.to_vec());
        with(&self.out, |out| out.picture = Some(picture));
    }

    fn gpu(&mut self, commands: &[u8]) -> Result<(), String> {
        let gpu = self.gpu.as_ref().ok_or("there is no graphics card")?;
        with(gpu, |gpu| gpu.run(commands)).map_err(|e| e.to_string())
    }

    fn log(&mut self, line: &str) {
        println!("[{}] {line}", self.who);
    }
}

struct Half {
    sandbox: Sandbox,
    out: Shared<Outbox>,
    who: String,
    slowest: Duration,
    total: Duration,
    events: u32,
}

impl Half {
    fn new(
        module: &Module,
        limits: Limits,
        who: String,
        gpu: Option<Shared<Gpu>>,
    ) -> Result<Self, Box<dyn Error>> {
        let out = Shared::default();
        let host = FakeHost {
            who: who.clone(),
            out: Arc::clone(&out),
            saved: BTreeMap::new(),
            gpu,
        };
        let sandbox = Sandbox::new(module, limits, host).map_err(|e| format!("{who}: {e}"))?;
        Ok(Self {
            sandbox,
            out,
            who,
            slowest: Duration::ZERO,
            total: Duration::ZERO,
            events: 0,
        })
    }

    fn event<E: serde::Serialize>(&mut self, event: &E) -> Result<i32, Box<dyn Error>> {
        let event = encode(event);
        let began = Instant::now();
        let result = self.sandbox.event(&event);
        let took = began.elapsed();
        // The first event sets everything up.
        if self.events > 0 {
            self.slowest = self.slowest.max(took);
            self.total += took;
        }
        self.events += 1;
        result.map_err(|e| format!("{}: {e}", self.who).into())
    }

    fn report(&self) {
        let average = self.total / self.events.max(2).saturating_sub(1);
        println!(
            "{}: {} events, {average:.1?} each on average, {:.1?} at most",
            self.who, self.events, self.slowest
        );
    }
}

struct Client {
    half: Half,
    id: PlayerId,
    /// When it wants to draw, in ms.
    wake: Option<f64>,
    gpu: Option<Shared<Gpu>>,
    picture: Option<(u32, u32, Vec<u8>)>,
    frames: u32,
}

impl Client {
    fn event(&mut self, event: &ClientEvent, now: f64) -> Result<Vec<ClientCall>, Box<dyn Error>> {
        let wake = match self.half.event(event)? {
            wake if wake < 0 => None,
            wake => Some(now + f64::from(wake)),
        };
        self.wake = match (self.wake, wake) {
            (Some(a), Some(b)) if !matches!(event, ClientEvent::Frame { .. }) => Some(a.min(b)),
            (old, None) if !matches!(event, ClientEvent::Frame { .. }) => old,
            (_, new) => new,
        };
        let (calls, picture) = with(&self.half.out, |out| {
            (std::mem::take(&mut out.client), out.picture.take())
        });
        self.take(picture)?;
        Ok(calls)
    }

    fn take(&mut self, drawn: Option<(u32, u32, Vec<u8>)>) -> Result<(), Box<dyn Error>> {
        let shown = match &self.gpu {
            Some(gpu) => with(gpu, |gpu| gpu.take_picture(true))?,
            None => None,
        };
        let shown = shown.map(|s| (s.width, s.height, s.rgba)).or(drawn);
        if shown.is_some() {
            self.frames += 1;
            self.picture = shown;
        }
        Ok(())
    }
}

/// Carry out what the server half wants. Returns events for the clients.
fn server_calls(
    server: &Half,
    clients: &[Client],
    tick: &mut Option<f64>,
) -> Result<Vec<(usize, ClientEvent)>, Box<dyn Error>> {
    let mut mail = Vec::new();
    for call in with(&server.out, |out| std::mem::take(&mut out.server)) {
        match call {
            ServerCall::Send { to, data, .. } => {
                for (i, client) in clients.iter().enumerate() {
                    let hears = match to {
                        To::Everyone => true,
                        To::One(id) => id == client.id,
                        To::EveryoneBut(id) => id != client.id,
                    };
                    if hears {
                        mail.push((i, ClientEvent::Message(data.clone())));
                    }
                }
            }
            ServerCall::Tick { every_ms } => *tick = every_ms.map(|ms| f64::from(ms.max(8))),
            ServerCall::Kick { player, reason } => {
                return Err(format!("player {player} was sent away: {reason}").into());
            }
            ServerCall::Close { reason } => return Err(format!("the room closed: {reason}").into()),
            other => println!("server: {other:?}"),
        }
    }
    Ok(mail)
}

pub fn run(package: &Package, options: &Options) -> Result<(), Box<dyn Error>> {
    let began = Instant::now();
    let server = Module::compile(&package.server)?;
    let client = Module::compile(&package.client)?;
    println!("compiled in {:.1?}", began.elapsed());
    let room = (package.manifest.rooms == Rooms::Rooms).then(|| "Trial".to_owned());

    let mut server = Half::new(&server, Limits::SERVER, "server".into(), None)?;
    server.event(&ServerEvent::Start { room: room.clone() })?;
    let mut tick = None;
    let mut next_tick = 0.;
    let mut clients: Vec<Client> = Vec::new();
    let mut mail = Vec::new();
    for id in 1..=options.players {
        let me = Player {
            id,
            account: [u8::try_from(id).unwrap_or(0); 32],
            name: format!("Player {id}"),
            admin: id == 1,
        };
        let gpu = (!options.no_gpu).then(Gpu::open).flatten();
        let info = gpu.as_ref().map(|gpu| gpu.info().clone());
        if id == 1 {
            let name = info.as_ref().map(|info| info.name.as_str());
            println!("graphics card: {}", name.unwrap_or("none"));
        }
        let gpu = gpu.map(|gpu| Arc::new(Mutex::new(gpu)));
        let who = format!("player {id}");
        let mut client = Client {
            half: Half::new(&client, Limits::CLIENT, who, gpu.clone())?,
            id,
            wake: Some(0.),
            gpu,
            picture: None,
            frames: 0,
        };
        let start = ClientStart {
            me: me.clone(),
            room: room.clone(),
            activity: None,
            screen: Screen {
                width: options.width,
                height: options.height,
                scale: if options.touch { 2.5 } else { 1. },
                touch: options.touch,
            },
            gpu: info,
        };
        let calls = client.event(&ClientEvent::Start(start), 0.)?;
        clients.push(client);
        server.event(&ServerEvent::Join(me))?;
        mail.extend(server_calls(&server, &clients, &mut tick)?);
        deliver(&mut server, id, calls)?;
    }

    let mut video = match &options.raw_video {
        Some(path) => Some(BufWriter::new(File::create(path)?)),
        None => None,
    };
    let frames = (options.seconds * 60.).ceil() as u32;
    let began = Instant::now();
    for frame in 0..frames {
        let now = f64::from(frame) * 1000. / 60.;
        // Games look at the clock too.
        let ahead = Duration::from_secs_f64(now / 1000.).saturating_sub(began.elapsed());
        std::thread::sleep(ahead);
        if let Some(every) = tick
            && now >= next_tick
        {
            next_tick = now.max(next_tick + every);
            server.event(&ServerEvent::Tick { now_ms: now as u64 })?;
        }
        mail.extend(server_calls(&server, &clients, &mut tick)?);
        for (i, event) in std::mem::take(&mut mail) {
            let id = clients[i].id;
            let calls = clients[i].event(&event, now)?;
            deliver(&mut server, id, calls)?;
        }
        let due = |step: &&Step| (step.at * 60.).round() as u32 == frame;
        for (finger, step) in (1..).zip(&options.steps).filter(|(_, step)| due(step)) {
            // Without a touch screen it is the mouse.
            let finger = if options.touch { finger } else { 0 };
            for event in step.events(finger) {
                if let Some(client) = clients.first_mut() {
                    let calls = client.event(&event, now)?;
                    deliver(&mut server, client.id, calls)?;
                }
            }
        }
        for client in &mut clients {
            if client.wake.is_some_and(|wake| wake <= now) {
                let calls = client.event(&ClientEvent::Frame { now_ms: now }, now)?;
                deliver(&mut server, client.id, calls)?;
            }
        }
        if let Some(out) = video.as_mut()
            && now >= options.from * 1000.
            && let Some((w, h, rgba)) = clients.first().and_then(|c| c.picture.as_ref())
            && (*w, *h) == (options.width, options.height)
        {
            out.write_all(rgba)?;
        }
    }
    if let Some(mut out) = video {
        out.flush()?;
    }
    server.event(&ServerEvent::Stop)?;
    server.report();
    for client in &mut clients {
        client.event(&ClientEvent::Stop, 0.)?;
        client.half.report();
        println!("player {}: {} pictures", client.id, client.frames);
    }
    if let Some(path) = &options.picture {
        let (width, height, rgba) = clients
            .first_mut()
            .and_then(|c| c.picture.take())
            .ok_or("the first player never showed a picture")?;
        image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8)?;
        println!("the last picture is in {}", path.display());
    }
    Ok(())
}

fn deliver(
    server: &mut Half,
    from: PlayerId,
    calls: Vec<ClientCall>,
) -> Result<(), Box<dyn Error>> {
    for call in calls {
        match call {
            ClientCall::Send(data) => {
                server.event(&ServerEvent::Message { from, data })?;
            }
            other => println!("player {from}: {other:?}"),
        }
    }
    Ok(())
}
