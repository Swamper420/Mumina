//! A made-up library for UI tests: folders, files and pictures, without a server or sockets.

use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::{ClientController, SharedFilesStatus, SharedFilesView, SharedFolderView};

use super::{FilesUi, create, detach, tree};
use slint::ComponentHandle as _;

use crate::app::{FilesPresenter, MainPresenter};
use crate::{AppWindow, FilesWindow};

pub struct Browser {
    pub main: Rc<MainPresenter>,
    app: Rc<FilesPresenter>,
    ui: Rc<FilesUi>,
    rt: tokio::runtime::Runtime,
    dir: std::path::PathBuf,
}

const SONGS: [&str; 6] = [
    "Harbor Lights.flac",
    "Glass Rivers.mp3",
    "Velvet Static.ogg",
    "Northern Hour.flac",
    "Paper Lanterns (Live at the Old Observatory, Extended Anniversary Version).flac",
    "Echo.wav",
];

fn folder(id: i64, channel: u16, parent: Option<i64>, name: &str) -> SharedFolderView {
    SharedFolderView {
        name: name.into(),
        can_manage: id != 5,
        creator_nickname: if id == 5 { "Bob" } else { "Alice" }.into(),
        created_at_unix_ms: 1_790_000_000_000 + id * 3_600_000,
        ..tree::tests::folder(id, channel, parent)
    }
}

/// Three channels with folders in folders, and files of every kind.
pub fn library() -> SharedFilesView {
    let folders = vec![
        folder(1, 1, None, "Trip 2026"),
        folder(2, 1, Some(1), "Day 1"),
        folder(3, 1, Some(1), "Day 2"),
        folder(4, 1, Some(1), "Day 10"),
        folder(5, 1, None, "Bob's drafts"),
        folder(6, 2, None, "Albums"),
        folder(7, 2, Some(6), "Harbor Sessions"),
        folder(
            8,
            2,
            Some(7),
            "Outtakes that never made it onto the finished record",
        ),
        folder(9, 1, None, "Empty"),
    ];
    let mut files = Vec::new();
    let mut add = |name: String, mime: &str, channel: u16, folder: Option<i64>| {
        let n = files.len();
        let mut file = tree::tests::file(&name, channel, folder);
        file.media_id = format!("{:032x}", 0xabc0_0000 + n);
        file.mime_type = mime.into();
        file.byte_len = 40_000 + (n as u64 * 7_919_311) % 90_000_000;
        file.created_at_unix_ms = 1_795_000_000_000 - n as i64 * 5_400_000;
        file.uploader_nickname = ["Alice", "Bob", "Maya"][n % 3].into();
        file.own = n % 3 == 0;
        file.can_manage = file.own;
        if mime.starts_with("image/") {
            file.details.dimensions = Some((4032, 3024));
        }
        if mime.starts_with("video/") || mime.starts_with("audio/") {
            file.details.duration_ms = Some(95_000 + n as u64 * 7_000);
        }
        files.push(file);
    };
    for n in 0..60 {
        let day = [Some(2), Some(3), Some(4), Some(1), None][n % 5];
        match n % 6 {
            5 => add(format!("Clip {n}.mp4"), "video/mp4", 1, day),
            _ => add(format!("IMG_{:04}.jpg", 2040 + n), "image/jpeg", 1, day),
        }
    }
    for (n, song) in SONGS.into_iter().enumerate() {
        add(
            song.into(),
            "audio/flac",
            2,
            [Some(7), Some(6), None][n % 3],
        );
    }
    for (name, mime) in [
        ("Packing list.txt", "text/plain"),
        ("Tickets.pdf", "application/pdf"),
        ("Backup.7z", "application/x-7z-compressed"),
        ("mumina.bin", "application/octet-stream"),
    ] {
        add(name.into(), mime, 1, None);
    }
    for (n, file) in files.iter_mut().enumerate().filter(|(n, _)| n % 7 == 4) {
        file.message_id = Some(n as i64);
        file.message_channel_id = Some(file.channel_id);
        if file.folder_id.is_none() {
            file.in_library = false;
        }
    }
    SharedFilesView {
        status: SharedFilesStatus::Ready,
        files,
        folders,
    }
}

impl Browser {
    /// The page in the main window, over `view`.
    pub fn new(view: SharedFilesView) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mumina-files-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let main = {
            let _in = rt.enter();
            let ctrl = Arc::new(ClientController::open_in_dir(&dir).unwrap());
            let filter = tracing_subscriber::EnvFilter::new("off");
            let log = tracing_subscriber::reload::Layer::new(filter).1;
            MainPresenter::new(AppWindow::new().unwrap(), rt.handle().clone(), ctrl, log)
        };
        let app = Rc::clone(&main.model.files);
        let ui = create(&app);
        {
            let mut l = ui.local.borrow_mut();
            l.connected = true;
            l.session = Some(1);
            l.channels = [(1, "Lobby"), (2, "Music"), (3, "Quiet corner")]
                .map(|(id, name)| (id, name.to_string()))
                .into();
            l.default_channel = Some(1);
            for (n, file) in view.files.iter().enumerate() {
                if file.details.dimensions.is_some() || file.mime_type.starts_with("video/") {
                    l.thumbs.done(&file.media_id, Some(picture(n)));
                }
            }
        }
        let browser = Self {
            main,
            app,
            ui,
            rt,
            dir,
        };
        browser.change(|v| *v = view);
        browser.ui.show(&browser.app);
        browser
    }

    /// Change the library as the server would.
    pub fn change(&self, change: impl FnOnce(&mut SharedFilesView)) {
        let mut l = self.ui.local.borrow_mut();
        change(l.view.get_or_insert_with(library));
        drop(l);
        self.ui.render();
    }

    /// Say why there are no files.
    pub fn fail(&self, reason: Option<&str>) {
        self.ui.local.borrow_mut().load_error = reason.map(Into::into);
        self.ui.render();
    }

    pub fn window(&self) -> FilesWindow {
        detach(&self.app, &self.ui);
        self.ui.host.window().unwrap().clone_strong()
    }

    pub fn selected(&self) -> Vec<String> {
        self.ui.selection()
    }

    /// Put transfers into the list without starting them.
    pub fn transfers(&self, n: usize) {
        super::transfers::pretend(&self.ui, n);
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        let _in = self.rt.enter();
        super::close(&self.app);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A landscape: a sky, a sun and hills, different for every `n`.
fn picture(n: usize) -> slint::Image {
    let part = |k: usize| ((n * 37 + k * 71) % 100) as f32 / 100.0;
    let colour = |hue: f32, value: f32| slint::Color::from_hsva(hue * 360.0, 0.55, value, 1.0);
    let (sky, sun) = (colour(part(1), 0.8), colour(part(2), 1.0));
    let hill = colour(part(3), 0.35);
    let (w, h) = (272u32, if n % 4 == 1 { 208u32 } else { 180 });
    let mut buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
    for (i, px) in buf.make_mut_slice().iter_mut().enumerate() {
        let x = (i as u32 % w) as f32 / w as f32;
        let y = (i as u32 / w) as f32 / h as f32;
        let ridge = 0.62 + 0.12 * ((x * 7.0 + part(4) * 6.0).sin());
        let c = if y > ridge {
            hill
        } else if ((x - 0.2 - part(5) * 0.6) * w as f32 / h as f32).hypot(y - 0.3) < 0.1 {
            sun
        } else {
            sky
        };
        let shade = 1.0 - y * 0.35;
        let dim = |v: u8| (f32::from(v) * shade) as u8;
        *px = slint::Rgba8Pixel::new(dim(c.red()), dim(c.green()), dim(c.blue()), 255);
    }
    slint::Image::from_rgba8(buf)
}
