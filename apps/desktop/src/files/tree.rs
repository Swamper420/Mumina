//! Pure logic of the folders in Files: the places one can be in, what is in each, the folder tree
//! of the side bar and the way back up.
//!
//! Every channel is a folder at the top. What was only posted in its chat is gathered in one more
//! folder, "Posted in chat", so it does not get mixed up with what people put there on purpose.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use mumina_client_core::{FilesPlace, FolderId, SharedFileView, SharedFilesView, SharedFolderView};

pub const CHAT_FOLDER: &str = "Posted in chat";

/// Somewhere one can be in Files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    All,
    /// Our own uploads.
    Mine,
    /// What was opened or downloaded in this session.
    Opened,
    Channel(u16),
    /// What was only posted in a channel's chat.
    Chat(u16),
    Folder(FolderId),
}

impl Place {
    /// How the UI names it. Never looks like a media id, so both can be selected in one list.
    pub fn key(self) -> String {
        match self {
            Self::All => "all".into(),
            Self::Mine => "mine".into(),
            Self::Opened => "opened".into(),
            Self::Channel(id) => format!("c{id}"),
            Self::Chat(id) => format!("p{id}"),
            Self::Folder(id) => format!("f{id}"),
        }
    }

    pub fn parse(key: &str) -> Option<Self> {
        Some(match key {
            "all" => Self::All,
            "mine" => Self::Mine,
            "opened" => Self::Opened,
            _ => match key.split_at_checked(1)? {
                ("c", id) => Self::Channel(id.parse().ok()?),
                ("p", id) => Self::Chat(id.parse().ok()?),
                ("f", id) => Self::Folder(id.parse().ok()?),
                _ => return None,
            },
        })
    }

    /// The place a listed file is in.
    pub fn of(file: &SharedFileView) -> Self {
        match file.folder_id {
            Some(id) => Self::Folder(id),
            None if file.in_library => Self::Channel(file.channel_id),
            None => Self::Chat(file.channel_id),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub files: usize,
    pub bytes: u64,
    pub folders: usize,
}

/// One row of the folder tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    pub place: Place,
    pub depth: usize,
    pub name: String,
    pub files: usize,
    pub expandable: bool,
    pub expanded: bool,
}

/// The folders of one library state, with what each holds.
pub struct Tree<'a> {
    pub channels: &'a [(u16, String)],
    folders: HashMap<FolderId, &'a SharedFolderView>,
    children: HashMap<Place, Vec<Place>>,
    /// Everything at or below a place.
    totals: HashMap<Place, Totals>,
}

impl<'a> Tree<'a> {
    pub fn new(
        channels: &'a [(u16, String)],
        view: Option<&'a SharedFilesView>,
        show: impl Fn(&SharedFileView) -> bool,
    ) -> Self {
        let mut tree = Self {
            channels,
            folders: HashMap::new(),
            children: HashMap::new(),
            totals: HashMap::new(),
        };
        let Some(view) = view else { return tree };
        tree.folders = view.folders.iter().map(|f| (f.folder_id, f)).collect();
        let mut folders: Vec<_> = view.folders.iter().collect();
        folders.sort_by(|a, b| by_name(&a.name, &b.name).then(a.folder_id.cmp(&b.folder_id)));
        for folder in folders {
            let place = Place::Folder(folder.folder_id);
            let parent = tree.parent(place);
            tree.children.entry(parent).or_default().push(place);
            tree.count(parent, |t| t.folders += 1);
        }
        for file in view.files.iter().filter(|f| show(f)) {
            tree.count(Place::of(file), |t| {
                t.files += 1;
                t.bytes += file.byte_len;
            });
        }
        for (id, _) in channels {
            let chat = Place::Chat(*id);
            if tree.totals(chat).files > 0 {
                let siblings = tree.children.entry(Place::Channel(*id)).or_default();
                siblings.push(chat);
            }
        }
        let tops = channels.iter().map(|(id, _)| Place::Channel(*id));
        tree.children.insert(Place::All, tops.collect());
        tree
    }

    fn count(&mut self, from: Place, add: impl Fn(&mut Totals)) {
        for place in self.path(from) {
            add(self.totals.entry(place).or_default());
        }
    }

    pub fn parent(&self, place: Place) -> Place {
        match place {
            Place::Folder(id) => match self.folders.get(&id) {
                Some(f) => match f.parent_id.filter(|p| self.folders.contains_key(p)) {
                    Some(parent) => Place::Folder(parent),
                    None => Place::Channel(f.channel_id),
                },
                None => Place::All,
            },
            Place::Chat(id) => Place::Channel(id),
            Place::All | Place::Mine | Place::Opened | Place::Channel(_) => Place::All,
        }
    }

    /// From the top down to `place`, both included.
    pub fn path(&self, place: Place) -> Vec<Place> {
        let mut path = vec![place];
        let mut at = place;
        while !matches!(at, Place::All | Place::Mine | Place::Opened) && path.len() < 64 {
            at = self.parent(at);
            path.push(at);
        }
        path.reverse();
        path
    }

    pub fn exists(&self, place: Place) -> bool {
        match place {
            Place::All | Place::Mine | Place::Opened => true,
            Place::Channel(id) => self.channels.iter().any(|(c, _)| *c == id),
            Place::Chat(id) => self.exists(Place::Channel(id)),
            Place::Folder(id) => self.folders.contains_key(&id),
        }
    }

    pub fn folder(&self, place: Place) -> Option<&'a SharedFolderView> {
        match place {
            Place::Folder(id) => self.folders.get(&id).copied(),
            _ => None,
        }
    }

    pub fn name(&self, place: Place) -> String {
        match place {
            Place::All => "All files".into(),
            Place::Mine => "My uploads".into(),
            Place::Opened => "Opened recently".into(),
            Place::Channel(id) => self
                .channels
                .iter()
                .find(|(c, _)| *c == id)
                .map_or_else(|| format!("channel {id}"), |(_, n)| format!("#{n}")),
            Place::Chat(_) => CHAT_FOLDER.into(),
            Place::Folder(_) => self
                .folder(place)
                .map(|f| f.name.clone())
                .unwrap_or_default(),
        }
    }

    /// "#Music / Albums / Live".
    pub fn path_text(&self, place: Place) -> String {
        let names: Vec<_> = self
            .path(place)
            .into_iter()
            .filter(|p| *p != Place::All)
            .map(|p| self.name(p))
            .collect();
        names.join(" / ")
    }

    pub fn children(&self, place: Place) -> &[Place] {
        self.children.get(&place).map_or(&[], Vec::as_slice)
    }

    pub fn totals(&self, place: Place) -> Totals {
        self.totals.get(&place).copied().unwrap_or_default()
    }

    /// Whether `place` is `top` or somewhere below it.
    pub fn is_in(&self, place: Place, top: Place) -> bool {
        self.path(place).contains(&top)
    }

    /// Every place below `top`, in tree order.
    pub fn below(&self, top: Place) -> Vec<Place> {
        let mut all = Vec::new();
        let mut open: Vec<Place> = self.children(top).iter().rev().copied().collect();
        while let Some(place) = open.pop() {
            all.push(place);
            open.extend(self.children(place).iter().rev());
        }
        all
    }

    /// Where uploads and moves to `place` go, if it can take any.
    pub fn target(&self, place: Place) -> Option<FilesPlace> {
        match place {
            Place::Channel(id) if self.exists(place) => Some(FilesPlace::channel(id)),
            Place::Folder(id) => self.folder(place).map(|f| FilesPlace {
                channel_id: f.channel_id,
                folder_id: Some(id),
            }),
            _ => None,
        }
    }

    /// The tree as far as it is folded out, with the places that `shown` lets through.
    pub fn rows(&self, expanded: &HashSet<Place>, shown: &dyn Fn(Place) -> bool) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        self.push_rows(Place::All, 0, expanded, shown, &mut rows);
        rows
    }

    fn push_rows(
        &self,
        top: Place,
        depth: usize,
        expanded: &HashSet<Place>,
        shown: &dyn Fn(Place) -> bool,
        rows: &mut Vec<TreeRow>,
    ) {
        for place in self.children(top).iter().filter(|p| shown(**p)) {
            let expandable = self.children(*place).iter().any(|p| shown(*p));
            let open = expandable && expanded.contains(place);
            rows.push(TreeRow {
                place: *place,
                depth,
                name: self.name(*place),
                files: self.totals(*place).files,
                expandable,
                expanded: open,
            });
            if open {
                self.push_rows(*place, depth + 1, expanded, shown, rows);
            }
        }
    }

    /// Folder names from `top` (included) down to the place of `file`, for downloading `top`.
    pub fn download_names(&self, file: &SharedFileView, top: Place) -> Vec<String> {
        self.path(Place::of(file))
            .into_iter()
            .skip_while(|p| *p != top)
            .map(|p| self.name(p).trim_start_matches('#').to_owned())
            .collect()
    }
}

/// Names as people read them: any case, and "Disc 2" before "Disc 10".
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.as_str(), b.as_str());
    loop {
        let (Some(c), Some(d)) = (x.chars().next(), y.chars().next()) else {
            return x.len().cmp(&y.len());
        };
        let order = if c.is_ascii_digit() && d.is_ascii_digit() {
            let (m, n) = (take_number(&mut x), take_number(&mut y));
            m.len().cmp(&n.len()).then_with(|| m.cmp(n))
        } else {
            x = &x[c.len_utf8()..];
            y = &y[d.len_utf8()..];
            c.cmp(&d)
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

/// The number at the start of `text`, without leading zeros.
fn take_number<'a>(text: &mut &'a str) -> &'a str {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, rest) = text.split_at(end);
    *text = rest;
    number.trim_start_matches('0')
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use mumina_client_core::SharedFilesStatus;

    pub fn folder(id: FolderId, channel_id: u16, parent: Option<FolderId>) -> SharedFolderView {
        SharedFolderView {
            folder_id: id,
            channel_id,
            parent_id: parent,
            name: format!("Folder {id}"),
            creator_nickname: "Alice".into(),
            can_manage: true,
            created_at_unix_ms: 0,
        }
    }

    pub fn file(name: &str, channel_id: u16, folder_id: Option<FolderId>) -> SharedFileView {
        SharedFileView {
            details: Default::default(),
            media_id: format!("{name:0>32}"),
            filename: name.into(),
            mime_type: "text/plain".into(),
            byte_len: 10,
            channel_id,
            folder_id,
            uploader_nickname: "Alice".into(),
            uploader_fingerprint: String::new(),
            uploader_is_bot: false,
            own: false,
            can_manage: false,
            created_at_unix_ms: 0,
            in_library: true,
            message_id: None,
            message_channel_id: None,
        }
    }

    pub fn library() -> (Vec<(u16, String)>, SharedFilesView) {
        let mut posted = file("posted", 1, None);
        posted.in_library = false;
        posted.message_id = Some(4);
        let view = SharedFilesView {
            status: SharedFilesStatus::Ready,
            files: vec![
                file("top", 1, None),
                file("deep", 1, Some(10)),
                file("side", 1, Some(2)),
                posted,
                file("other", 2, None),
            ],
            folders: vec![
                folder(10, 1, Some(3)),
                folder(3, 1, None),
                folder(2, 1, None),
            ],
        };
        (vec![(1, "Lobby".into()), (2, "Music".into())], view)
    }

    #[test]
    fn keys_round_trip_and_are_no_media_ids() {
        for place in [
            Place::All,
            Place::Mine,
            Place::Opened,
            Place::Channel(3),
            Place::Chat(3),
            Place::Folder(12),
        ] {
            assert_eq!(Place::parse(&place.key()), Some(place));
        }
        for id in [
            "",
            "f",
            "é1",
            &"f1".repeat(16),
            &format!("f{}", "1".repeat(31)),
        ] {
            assert_eq!(Place::parse(id), None, "{id}");
        }
    }

    #[test]
    fn folders_hold_what_is_below_them() {
        let (channels, view) = library();
        let tree = Tree::new(&channels, Some(&view), |_| true);
        let lobby = Place::Channel(1);
        assert_eq!(
            tree.children(lobby),
            [Place::Folder(2), Place::Folder(3), Place::Chat(1)]
        );
        let totals = tree.totals(lobby);
        assert_eq!((totals.files, totals.folders, totals.bytes), (4, 3, 40));
        assert_eq!(tree.totals(Place::Folder(3)).files, 1);
        assert_eq!(tree.totals(Place::All).files, 5);
        assert!(tree.children(Place::Channel(2)).is_empty());
        assert_eq!(
            tree.path_text(Place::Folder(10)),
            "#Lobby / Folder 3 / Folder 10"
        );
        assert!(tree.is_in(Place::Folder(10), Place::Folder(3)));
        assert!(!tree.is_in(Place::Folder(3), Place::Folder(10)));
        assert_eq!(tree.below(lobby).len(), 4);
        assert_eq!(
            tree.download_names(&view.files[1], Place::Folder(3)),
            ["Folder 3", "Folder 10"]
        );
        assert_eq!(tree.download_names(&view.files[0], lobby), ["Lobby"]);
        assert_eq!(tree.target(Place::Chat(1)), None);
        assert_eq!(tree.target(Place::Folder(99)), None);
        assert_eq!(
            tree.target(Place::Folder(10)).map(|p| p.folder_id),
            Some(Some(10))
        );
    }

    #[test]
    fn the_tree_folds() {
        let (channels, view) = library();
        let tree = Tree::new(&channels, Some(&view), |_| true);
        assert_eq!(tree.rows(&HashSet::new(), &|_| true).len(), 2);
        let open = HashSet::from([Place::Channel(1), Place::Folder(3)]);
        let rows = tree.rows(&open, &|_| true);
        let seen: Vec<_> = rows.iter().map(|r| (r.place, r.depth)).collect();
        assert_eq!(
            seen,
            [
                (Place::Channel(1), 0),
                (Place::Folder(2), 1),
                (Place::Folder(3), 1),
                (Place::Folder(10), 2),
                (Place::Chat(1), 1),
                (Place::Channel(2), 0),
            ]
        );
        // Files are never moved into the chat folder.
        assert_eq!(tree.rows(&open, &|p| !matches!(p, Place::Chat(_))).len(), 5);
    }

    #[test]
    fn numbers_in_names_count() {
        let mut names = ["Disc 10", "disc 2", "Disc 1", "Disc", "Disc 02b", "a"];
        names.sort_by(|a, b| by_name(a, b));
        assert_eq!(
            names,
            ["a", "Disc", "Disc 1", "disc 2", "Disc 02b", "Disc 10"]
        );
    }
}
