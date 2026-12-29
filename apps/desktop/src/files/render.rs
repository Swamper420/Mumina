//! Draw what the library holds: the open folder, the side bar, the details and the bottom strip.
use mumina_client_core::{SharedFileView, SharedFilesStatus};
use slint::{Model, ModelRc, SharedString, VecModel};

use super::tree::{Place, Tree};
use super::view::{self, Spot, amount};
use super::{FilesUi, Local, player};
use crate::chat::{format_bytes, format_time};
use crate::ui_util::{format_clock, sync_model};
use crate::{FileCrumb, FileSubject, FileTile, FileTreeRow, FileType};

const NOTHING_TO_DO: i32 = 0;
const UPLOAD: i32 = 1;
const CLEAR_SEARCH: i32 = 2;

/// Files of bots (song covers, mostly) are left out unless asked for.
pub(super) fn shows(file: &SharedFileView, bots: bool) -> bool {
    bots || !file.uploader_is_bot || file.own
}

fn int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

pub(super) fn tree_row(row: super::tree::TreeRow) -> FileTreeRow {
    FileTreeRow {
        key: row.place.key().into(),
        // Channels say what they are with their icon.
        name: row.name.trim_start_matches('#').into(),
        kind: place_kind(row.place),
        depth: int(row.depth),
        files: int(row.files),
        expandable: row.expandable,
        expanded: row.expanded,
    }
}

fn place_kind(place: Place) -> i32 {
    match place {
        Place::Channel(_) => 1,
        Place::Chat(_) => 2,
        _ => 0,
    }
}

fn folder_tile(tree: &Tree<'_>, l: &Local, place: Place, flat: bool) -> FileTile {
    let totals = tree.totals(place);
    let made = tree.folder(place);
    let location = tree.path_text(tree.parent(place));
    let holds = amount(totals.folders, totals.files, totals.bytes);
    FileTile {
        id: place.key().into(),
        place_kind: place_kind(place),
        name: tree.name(place).trim_start_matches('#').into(),
        detail: if flat && !location.is_empty() {
            format!("{holds} · {location}")
        } else {
            holds
        }
        .into(),
        type_label: match place {
            Place::Channel(_) => "Channel",
            _ => "Folder",
        }
        .into(),
        size: if totals.files > 0 {
            format_bytes(totals.bytes)
        } else {
            String::new()
        }
        .into(),
        uploader: made
            .map(|f| f.creator_nickname.clone())
            .unwrap_or_default()
            .into(),
        location: location.into(),
        date: made
            .map(|f| format_time(f.created_at_unix_ms))
            .unwrap_or_default()
            .into(),
        selected: l.selected.contains(&place.key()),
        ..FileTile::default()
    }
}

fn file_tile(tree: &Tree<'_>, l: &Local, f: &SharedFileView, flat: bool) -> FileTile {
    let kind = view::kind_of(&f.mime_type, &f.filename);
    let thumb = l.thumbs.get(&f.media_id);
    let size = format_bytes(f.byte_len);
    let location = tree.path_text(Place::of(f));
    let beside = if flat {
        &location
    } else {
        &f.uploader_nickname
    };
    FileTile {
        id: f.media_id.clone().into(),
        kind,
        place_kind: 0,
        name: f.filename.clone().into(),
        detail: format!("{size} · {beside}").into(),
        type_label: view::type_label(kind, &f.filename).into(),
        size: size.into(),
        uploader: if f.uploader_is_bot {
            format!("{} (bot)", f.uploader_nickname)
        } else {
            f.uploader_nickname.clone()
        }
        .into(),
        location: location.into(),
        date: format_time(f.created_at_unix_ms).into(),
        modified: f
            .details
            .modified_ms
            .map(format_time)
            .unwrap_or_default()
            .into(),
        resolution: f
            .details
            .dimensions
            .map(|(w, h)| format!("{w}×{h}"))
            .unwrap_or_default()
            .into(),
        duration: f
            .details
            .duration_ms
            .map(format_clock)
            .unwrap_or_default()
            .into(),
        has_thumb: thumb.is_some(),
        thumb: thumb.unwrap_or_default(),
        in_chat: f.message_id.is_some(),
        selected: l.selected.contains(&f.media_id),
    }
}

/// What an empty list says, and what one can do about it.
fn empty(tree: &Tree<'_>, spot: &Spot) -> (&'static str, String, i32) {
    if !spot.query.trim().is_empty() || spot.category != 0 {
        let place = match spot.place {
            Place::All => "shared here".to_string(),
            place => format!("in “{}”", tree.name(place)),
        };
        return (
            "No matches",
            format!("Nothing {place} matches."),
            CLEAR_SEARCH,
        );
    }
    match spot.place {
        Place::All => (
            "Nothing has been shared yet",
            "Drop files here, or attach them in chat.".into(),
            UPLOAD,
        ),
        Place::Mine => (
            "You have not uploaded anything yet",
            "Drop files here, or attach them in chat.".into(),
            UPLOAD,
        ),
        Place::Opened => (
            "Nothing opened yet",
            "Files you open or download are listed here until Mumina closes.".into(),
            NOTHING_TO_DO,
        ),
        Place::Chat(_) => (
            "Nothing here",
            "Files that are only attached to messages are listed here.".into(),
            NOTHING_TO_DO,
        ),
        Place::Channel(_) | Place::Folder(_) => (
            "This folder is empty",
            "Drop files here to share them.".into(),
            UPLOAD,
        ),
    }
}

impl FilesUi {
    fn render_status(&self) -> bool {
        let fs = self.state();
        let l = self.local.borrow();
        let (status, text) = if !l.connected {
            (4, "Connect to a server to see its files.".to_string())
        } else if let Some(err) = &l.load_error {
            (3, format!("Could not load the files: {err}"))
        } else {
            match l.view.as_ref().map(|v| &v.status) {
                None | Some(SharedFilesStatus::Loading) => (0, "Loading files…".to_string()),
                Some(SharedFilesStatus::Ready) => (1, String::new()),
                Some(SharedFilesStatus::Failed(reason)) => {
                    (3, format!("The file list stopped updating: {reason}"))
                }
            }
        };
        fs.set_status(status);
        fs.set_status_text(text.into());
        status == 1
    }

    pub(super) fn spot(&self) -> Spot {
        let fs = self.state();
        Spot {
            place: self.place(),
            category: fs.get_category(),
            query: fs.get_query().to_string(),
        }
    }

    pub(super) fn show_upload_target(&self) {
        let target = self.upload_target(self.place());
        let name = target.map(|(_, name)| name).unwrap_or_default();
        self.state().set_upload_target(name.into());
    }

    pub(super) fn render(&self) {
        let ready = self.render_status();
        let fs = self.state();
        if ready {
            // The open folder may be gone: go to the nearest one that is left.
            let place = self.place();
            let next = self.with_tree(|tree, l| {
                let mut way = l.path.iter().rev().copied();
                (!tree.exists(place)).then(|| way.find(|p| tree.exists(*p)).unwrap_or_default())
            });
            if let Some(next) = next {
                fs.set_place(next.key().into());
            }
            let spot = self.spot();
            self.local.borrow_mut().history.visit(spot);
            self.list();
        } else {
            self.items.set_vec(Vec::new());
            fs.set_folder_count(0);
            fs.set_summary(SharedString::new());
            self.local.borrow_mut().shown.clear();
        }
        self.render_tree();
        self.show_upload_target();
        self.reconcile();
        if fs.get_move_open() {
            self.render_move();
        }
        player::refresh_nav(self);
    }

    /// Fill in the open folder.
    fn list(&self) {
        let fs = self.state();
        let spot = self.spot();
        let sort = usize::try_from(fs.get_sort_index()).unwrap_or(0);
        let bots = fs.get_show_bots();
        let tiles = self.with_tree(|tree, l| {
            let files = l.view.iter().flat_map(|v| &v.files);
            let files = files.filter(|f| shows(f, bots));
            let list = view::listing(tree, files, &spot, sort, &l.opened);
            let bytes = list.files.iter().map(|f| f.byte_len).sum();
            let mut summary = amount(list.folders.len(), list.files.len(), bytes);
            if list.folders.iter().any(|p| matches!(p, Place::Channel(_))) {
                summary = summary.replacen("folder", "channel", 1);
            }
            fs.set_summary(summary.into());
            fs.set_flat(list.flat);
            fs.set_folder_count(int(list.folders.len()));
            // The first page always has its channels.
            let bare =
                list.files.is_empty() && (list.folders.is_empty() || spot.place == Place::All);
            let (title, text, action) = if bare {
                empty(tree, &spot)
            } else {
                Default::default()
            };
            fs.set_empty_title(title.into());
            fs.set_empty_text(text.into());
            fs.set_empty_action(action);
            fs.set_place_name(tree.name(spot.place).into());
            let crumbs = tree.path(spot.place).into_iter().map(|p| FileCrumb {
                key: p.key().into(),
                name: tree.name(p).into(),
            });
            fs.set_crumbs(ModelRc::new(VecModel::from_iter(crumbs)));
            let types = view::CATEGORIES.iter().zip(list.types).skip(1);
            let types = types.map(|((id, label), n)| FileType {
                id: *id,
                label: (*label).into(),
                count: int(n),
            });
            fs.set_types(ModelRc::new(VecModel::from_iter(types)));
            let folders = list.folders.iter();
            let folders = folders.map(|p| folder_tile(tree, l, *p, list.flat));
            let files = list.files.iter();
            let files = files.map(|f| file_tile(tree, l, f, list.flat));
            folders.chain(files).collect::<Vec<_>>()
        });
        {
            let mut l = self.local.borrow_mut();
            l.shown = tiles.iter().map(|t| t.id.to_string()).collect();
        }
        sync_model(&self.items, tiles);
        let changed = {
            let l = &mut *self.local.borrow_mut();
            let listed = l.select_next.take_if(|id| l.shown.contains(id));
            listed.map(|id| {
                let mut changed: Vec<_> = l.selected.drain().collect();
                l.selected.insert(id.clone());
                l.anchor.clone_from(&id);
                changed.push(id);
                changed
            })
        };
        if let Some(changed) = changed {
            for id in changed {
                self.mark(&id);
            }
            fs.set_reveal(fs.get_reveal().wrapping_add(1));
        }
    }

    /// The side bar: every channel and folder, and how much is in them.
    pub(super) fn render_tree(&self) {
        let (rows, all, mine, path) = self.with_tree(|tree, l| {
            let rows = tree.rows(&l.expanded, &|_| true);
            let files = l.view.iter().flat_map(|v| &v.files);
            (
                rows.into_iter().map(tree_row).collect(),
                tree.totals(Place::All).files,
                files.filter(|f| f.own).count(),
                tree.path(self.place()),
            )
        });
        self.local.borrow_mut().path = path;
        sync_model(&self.tree, rows);
        let fs = self.state();
        fs.set_all_count(int(all));
        fs.set_mine_count(int(mine));
    }

    /// What the menus and buttons can do with `ids`; without any it is about the open folder.
    pub(super) fn subject(&self, ids: &[String]) -> FileSubject {
        let current = self.state().get_place();
        self.with_tree(|tree, l| {
            let empty = Vec::new();
            let all = l.view.as_ref().map_or(&empty, |v| &v.files);
            let places: Vec<_> = ids.iter().filter_map(|id| Place::parse(id)).collect();
            let files: Vec<_> = all.iter().filter(|f| ids.contains(&f.media_id)).collect();
            let place = Place::parse(&current).unwrap_or_default();
            // The one chosen last stands for all of them.
            let last = l.anchor.as_str();
            let file = files.iter().find(|f| f.media_id == last).or(files.first());
            let item = match (file, places.last()) {
                (Some(file), _) => file_tile(tree, l, file, true),
                (None, Some(folder)) => folder_tile(tree, l, *folder, false),
                (None, None) => folder_tile(tree, l, place, false),
            };
            let only = places.len() + files.len() == 1;
            let managed = |p: &Place| tree.folder(*p).is_some_and(|f| f.can_manage);
            let any_folder = places.iter().any(managed);
            FileSubject {
                count: int(places.len() + files.len()),
                title: if places.len() + files.len() > 1 {
                    format!("{} selected", places.len() + files.len())
                } else if ids.is_empty() {
                    tree.name(place)
                } else {
                    item.name.to_string()
                }
                .into(),
                detail: if files.len() == 1 && only {
                    format!("{} · {}", item.type_label, item.size)
                } else if only || ids.is_empty() {
                    item.detail.to_string()
                } else {
                    let bytes = files.iter().map(|f| f.byte_len).sum();
                    amount(places.len(), files.len(), bytes)
                }
                .into(),
                can_open: only && (!places.is_empty() || (1..=3).contains(&item.kind)),
                can_download: !files.is_empty() || places.iter().any(|p| tree.totals(*p).files > 0),
                can_move: any_folder || files.iter().any(|f| f.can_manage),
                can_rename: only
                    && (any_folder || files.iter().any(|f| f.can_manage && f.in_library)),
                can_delete: any_folder || files.iter().any(|f| f.can_manage && f.in_library),
                can_post: only && !files.is_empty(),
                can_fill: only && places.iter().any(|p| tree.target(*p).is_some()),
                channel: file
                    .map(|f| tree.name(Place::Channel(f.channel_id)))
                    .unwrap_or_default()
                    .into(),
                shared: file.map_or("", |f| view::where_text(f)).into(),
                item,
            }
        })
    }

    /// Bring the selected state of one item on screen up to date.
    pub(super) fn mark(&self, id: &str) {
        let (at, selected) = {
            let l = self.local.borrow();
            let at = l.shown.iter().position(|s| s == id);
            (at, l.selected.contains(id))
        };
        if let Some(at) = at
            && let Some(mut tile) = self.items.row_data(at)
            && tile.selected != selected
        {
            tile.selected = selected;
            self.items.set_row_data(at, tile);
        }
    }
}
