//! All viewers of the main window, on the UI thread: which stream each tile shows, what the
//! window draws of it, and what was really shown.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::thread::JoinHandle;

use mumina_client_core::VideoSinkHub;
use slint::{GraphicsAPI, Image, Model, RenderingState, SharedString, VecModel, Window};
use tokio::sync::Notify;

use super::pull::{Newest, Puller};
use crate::ShareTile;
use crate::ui_util::sync_model;
use crate::video_gl::{Feed, FeedKey, Support, VideoGl};

type DisplayFrame = Rc<dyn Fn(Image)>;
struct MediaViewer {
    display: DisplayFrame,
    newest: Arc<Newest>,
    on_gpu: bool,
}

struct Viewer {
    feed: Arc<Feed>,
    newest: Arc<Newest>,
    thread: Option<JoinHandle<()>>,
    frame: Option<Image>,
    /// `frame` is a texture of the window's OpenGL context.
    on_gpu: bool,
    problem: SharedString,
    /// Number of the picture that the tile has, and of the last one that was reported.
    shown: u64,
    reported: u64,
}

pub struct Viewers {
    hub: Arc<VideoSinkHub>,
    rt: tokio::runtime::Handle,
    gl: RefCell<VideoGl>,
    media: RefCell<HashMap<u32, MediaViewer>>,
    viewers: RefCell<HashMap<u16, Viewer>>,
    tiles: Rc<VecModel<ShareTile>>,
    /// A viewer's thread has something new.
    news: Arc<Notify>,
    /// The window tells when it has drawn.
    notified: Cell<bool>,
}

impl Viewers {
    pub fn new(hub: Arc<VideoSinkHub>, rt: tokio::runtime::Handle) -> Rc<Self> {
        Rc::new(Self {
            hub,
            rt,
            gl: RefCell::default(),
            media: RefCell::default(),
            viewers: RefCell::default(),
            tiles: Rc::default(),
            news: Arc::default(),
            notified: Cell::new(false),
        })
    }

    pub fn add_media(
        &self,
        id: u32,
        display: DisplayFrame,
    ) -> (Arc<Feed>, Arc<Support>, Arc<Newest>) {
        let news = self.news.clone();
        let feed = Arc::new(Feed::new(move || news.notify_one()));
        let newest = Arc::<Newest>::default();
        self.media.borrow_mut().insert(
            id,
            MediaViewer {
                display,
                newest: newest.clone(),
                on_gpu: false,
            },
        );
        let mut gl = self.gl.borrow_mut();
        gl.add(FeedKey::Media(id), feed.clone());
        (feed, gl.support(), newest)
    }

    pub fn remove_media(&self, id: u32) {
        self.media.borrow_mut().remove(&id);
        self.gl.borrow_mut().remove(FeedKey::Media(id));
        self.news.notify_one();
    }

    pub fn route(&self) -> crate::video_gl::Route {
        self.gl.borrow().support().best()
    }

    /// The rows for `Store.shares`.
    pub fn tiles(&self) -> Rc<VecModel<ShareTile>> {
        Rc::clone(&self.tiles)
    }

    /// Draw with the OpenGL context of `window`, if it has one.
    pub fn attach(self: &Rc<Self>, window: &Window) {
        let this = Rc::clone(self);
        let notifier = move |state, api: &GraphicsAPI<'_>| this.on_rendering(state, api);
        match window.set_rendering_notifier(notifier) {
            Ok(()) => self.notified.set(true),
            Err(why) => tracing::info!("video is converted by the CPU: {why}"),
        }
    }

    /// Show new pictures as they come. `redraw` makes the window draw soon.
    pub fn listen(self: &Rc<Self>, redraw: impl Fn() + 'static) {
        let news = Arc::clone(&self.news);
        let this = Rc::downgrade(self);
        let listening = slint::spawn_local(async move {
            loop {
                news.notified().await;
                let Some(this) = this.upgrade() else { break };
                if this.collect() {
                    redraw();
                }
            }
        });
        if let Err(why) = listening {
            tracing::error!("cannot show video: {why}");
        }
    }

    /// Take over what the threads finished. `true` when the window has to draw for the rest.
    pub fn collect(&self) -> bool {
        let mut fresh = Vec::new();
        for (&id, viewer) in self.viewers.borrow_mut().iter_mut() {
            if let Some((shown, pixels)) = viewer.newest.take() {
                let frame = Image::from_rgba8(pixels);
                viewer.frame = Some(frame.clone());
                viewer.on_gpu = false;
                viewer.shown = shown.counter;
                fresh.push((id, Some(frame)));
            }
        }
        for viewer in self.media.borrow_mut().values_mut() {
            if let Some((_, pixels)) = viewer.newest.take() {
                viewer.on_gpu = false;
                (viewer.display)(Image::from_rgba8(pixels));
            }
        }
        self.show(fresh);
        if !self.notified.get() {
            self.report();
        }
        self.gl.borrow().has_work()
    }

    fn on_rendering(&self, state: RenderingState, api: &GraphicsAPI<'_>) {
        match state {
            RenderingState::RenderingSetup => {
                if let GraphicsAPI::NativeOpenGL { get_proc_address } = api {
                    self.gl.borrow_mut().setup(get_proc_address);
                }
            }
            RenderingState::BeforeRendering => self.draw(),
            RenderingState::AfterRendering => self.report(),
            RenderingState::RenderingTeardown => {
                self.gl.borrow_mut().teardown();
                self.forget_textures();
            }
            _ => {}
        }
    }

    fn draw(&self) {
        let drawn = self.gl.borrow_mut().render();
        let mut fresh = Vec::new();
        {
            let mut viewers = self.viewers.borrow_mut();
            for picture in drawn {
                let id = match picture.id {
                    FeedKey::Share(id) => id,
                    FeedKey::Media(id) => {
                        if let Some(viewer) = self.media.borrow_mut().get_mut(&id)
                            && (picture.texture.is_some() || !viewer.on_gpu)
                            && let Some(texture) = self.gl.borrow().texture(picture.id)
                        {
                            (viewer.display)(texture.image());
                            viewer.on_gpu = true;
                        }
                        continue;
                    }
                };
                let Some(viewer) = viewers.get_mut(&id) else {
                    continue;
                };
                viewer.shown = picture.shown.counter;
                if let Some(texture) = picture.texture {
                    let frame = texture.image();
                    viewer.frame = Some(frame.clone());
                    viewer.on_gpu = true;
                    fresh.push((id, Some(frame)));
                }
            }
        }
        self.show(fresh);
    }

    fn report(&self) {
        for (&id, viewer) in self.viewers.borrow_mut().iter_mut() {
            if viewer.reported != viewer.shown {
                viewer.reported = viewer.shown;
                self.hub.report_presented(id, viewer.shown);
            }
        }
    }

    /// The textures are gone with their context.
    fn forget_textures(&self) {
        for viewer in self.media.borrow_mut().values_mut() {
            if std::mem::take(&mut viewer.on_gpu) {
                (viewer.display)(Image::default());
            }
        }
        let mut gone = Vec::new();
        for (&id, viewer) in self.viewers.borrow_mut().iter_mut() {
            if std::mem::take(&mut viewer.on_gpu) {
                viewer.frame = None;
                gone.push((id, None));
            }
        }
        self.show(gone);
    }

    /// Put frames into their tiles.
    fn show(&self, frames: Vec<(u16, Option<Image>)>) {
        for (id, frame) in frames {
            self.edit_tile(id, |tile| {
                tile.has_frame = frame.is_some();
                tile.frame = frame.unwrap_or_default();
            });
        }
    }

    fn edit_tile(&self, id: u16, edit: impl FnOnce(&mut ShareTile)) {
        let at = self
            .tiles
            .iter()
            .position(|t| t.session_id == i32::from(id));
        if let Some(at) = at
            && let Some(mut tile) = self.tiles.row_data(at)
        {
            edit(&mut tile);
            self.tiles.set_row_data(at, tile);
        }
    }

    /// Watch exactly the streams of `rows`, which lack the picture and the problem.
    pub fn sync(&self, rows: Vec<ShareTile>) {
        let id = |row: &ShareTile| u16::try_from(row.session_id).unwrap_or_default();
        let gone: Vec<u16> = {
            let viewers = self.viewers.borrow();
            let watched = |sid: &u16| rows.iter().any(|row| id(row) == *sid);
            viewers.keys().copied().filter(|v| !watched(v)).collect()
        };
        for sid in gone {
            self.gl.borrow_mut().remove(FeedKey::Share(sid));
            self.viewers.borrow_mut().remove(&sid);
        }
        let mut viewers = self.viewers.borrow_mut();
        let rows = rows
            .into_iter()
            .map(|mut row| {
                let viewer = viewers
                    .entry(id(&row))
                    .or_insert_with(|| self.start(id(&row), row.local));
                row.has_frame = viewer.frame.is_some();
                row.frame = viewer.frame.clone().unwrap_or_default();
                row.problem = viewer.problem.clone();
                row
            })
            .collect();
        drop(viewers);
        sync_model(&self.tiles, rows);
    }

    fn start(&self, presenter: u16, preview: bool) -> Viewer {
        let news = Arc::clone(&self.news);
        let feed = Arc::new(Feed::new(move || news.notify_one()));
        let newest = Arc::<Newest>::default();
        let mut gl = self.gl.borrow_mut();
        gl.add(FeedKey::Share(presenter), Arc::clone(&feed));
        let thread = Puller {
            hub: Arc::clone(&self.hub),
            rt: self.rt.clone(),
            presenter,
            preview,
            feed: Arc::clone(&feed),
            support: gl.support(),
            newest: Arc::clone(&newest),
        }
        .spawn()
        .inspect_err(|why| tracing::error!("cannot show a screen share: {why}"))
        .ok();
        Viewer {
            feed,
            newest,
            thread,
            frame: None,
            on_gpu: false,
            problem: SharedString::new(),
            shown: 0,
            reported: 0,
        }
    }

    /// The tile of `presenter` has this many pixels on the screen.
    pub fn resized(&self, presenter: u16, size: (u32, u32)) {
        if let Some(viewer) = self.viewers.borrow().get(&presenter) {
            viewer.feed.set_tile(size);
        }
    }

    /// What to tell about a stream that does not play well. Empty when it does.
    pub fn set_problem(&self, presenter: u16, problem: &str) {
        {
            let mut viewers = self.viewers.borrow_mut();
            let Some(viewer) = viewers.get_mut(&presenter) else {
                return;
            };
            if viewer.problem == problem {
                return;
            }
            viewer.problem = problem.into();
        }
        self.edit_tile(presenter, |tile| tile.problem = problem.into());
    }

    /// End all viewers and wait for their threads.
    pub fn stop_all(&self) {
        let ended: Vec<(u16, Viewer)> = self.viewers.borrow_mut().drain().collect();
        for (id, _) in &ended {
            self.gl.borrow_mut().remove(FeedKey::Share(*id));
        }
        for (_, mut viewer) in ended {
            if let Some(thread) = viewer.thread.take() {
                let _ = thread.join();
            }
        }
    }
}
