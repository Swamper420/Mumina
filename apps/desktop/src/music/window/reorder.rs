//! Moving songs within the queue or a playlist. They move on screen at once; what the bot
//! reports next is what counts.

use super::*;
use std::collections::HashSet;

impl MusicWin {
    /// A song is picked up: it, or everything picked when it is one of those.
    pub(super) fn drag_begin(&self, list: i32, id: i32) {
        let ids = self.acted_on(list, id);
        self.local.borrow_mut().dragged = ids;
    }

    pub(super) fn drag_drop(self: &Rc<Self>, app: &Rc<MusicPresenter>, list: i32, before: i32) {
        let ids = std::mem::take(&mut self.local.borrow_mut().dragged);
        let Ok(before) = usize::try_from(before) else {
            return;
        };
        match list {
            LIST_QUEUE => self.move_queued(app, &ids, before),
            LIST_ITEMS => self.move_items(app, &ids, before),
            _ => {}
        }
    }

    /// Give up a drag whose songs left the queue meanwhile.
    pub(super) fn check_drag(&self) {
        let ms = self.state();
        if !ms.get_drag_active() || ms.get_drag_list() != LIST_QUEUE {
            return;
        }
        let mut l = self.local.borrow_mut();
        let dragged = std::mem::take(&mut l.dragged);
        l.dragged = l.queue.present(&dragged);
        let left = l.dragged.len();
        drop(l);
        ms.set_drag_count(i32::try_from(left).unwrap_or(i32::MAX));
        if left == 0 {
            ms.set_drag_active(false);
        }
    }

    pub(super) fn move_queued(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        ids: &[i32],
        before: usize,
    ) {
        let request = {
            let mut l = self.local.borrow_mut();
            let entries = l.queue.entries(ids);
            l.queue.move_to(&entries, before)
        };
        let Some(request) = request else {
            return;
        };
        self.show_queue(app);
        let refused = |ui: &Rc<Self>, app: &Rc<MusicPresenter>, done: bool| {
            if !done {
                ui.local.borrow_mut().queue.undo_move();
                render(app);
            }
        };
        self.try_act(app, request, Box::new(refused));
    }

    fn move_items(self: &Rc<Self>, app: &Rc<MusicPresenter>, ids: &[i32], before: usize) {
        let request = {
            let mut l = self.local.borrow_mut();
            let Some((playlist_id, ..)) = l.items_of else {
                return;
            };
            let Some((item_ids, before)) = move_block(&mut l.items, ids, before) else {
                return;
            };
            MusicRequest::MovePlaylistItems {
                playlist_id,
                item_ids,
                before,
            }
        };
        self.show_items(app);
        // Read again either way: refused, or moved together with someone else's changes.
        self.try_act(
            app,
            request,
            Box::new(|ui, app, _| {
                if let Some((_, _, changed)) = &mut ui.local.borrow_mut().items_of {
                    *changed = 0;
                }
                ui.load_playlists(app);
            }),
        );
    }
}

/// Move the songs `ids` in front of the one at `before`: their item ids, and the item they are
/// now in front of. `None` when nothing changes.
fn move_block(
    items: &mut Vec<MusicPlaylistItem>,
    ids: &[i32],
    before: usize,
) -> Option<(Vec<i64>, Option<i64>)> {
    let picked: HashSet<i32> = ids.iter().copied().collect();
    let moves = |item: &MusicPlaylistItem| picked.contains(&rows::to_int(item.id));
    let before = before.min(items.len());
    let next = items[before..].iter().find(|i| !moves(i)).map(|i| i.id);
    let old: Vec<i64> = items.iter().map(|i| i.id).collect();
    let (block, mut rest): (Vec<_>, Vec<_>) = items.iter().cloned().partition(moves);
    let moved: Vec<i64> = block.iter().map(|i| i.id).collect();
    let at = next
        .and_then(|id| rest.iter().position(|i| i.id == id))
        .unwrap_or(rest.len());
    rest.splice(at..at, block);
    if moved.is_empty() || rest.iter().map(|i| i.id).eq(old) {
        return None;
    }
    *items = rest;
    Some((moved, next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_songs_move_as_a_block() {
        let list = || -> Vec<MusicPlaylistItem> {
            (0..6)
                .map(|id| MusicPlaylistItem {
                    id,
                    track: MusicTrack::default(),
                })
                .collect()
        };
        let run = |ids: &[i32], before| {
            let mut items = list();
            let sent = move_block(&mut items, ids, before);
            (sent, items.iter().map(|i| i.id).collect::<Vec<_>>())
        };
        assert_eq!(
            run(&[4, 1], 3),
            (Some((vec![1, 4], Some(3))), vec![0, 2, 1, 4, 3, 5])
        );
        // Dropped on one of the moving songs: in front of the next one that stays.
        assert_eq!(run(&[0, 3], 3).0, Some((vec![0, 3], Some(4))));
        assert_eq!(
            run(&[0], 6),
            (Some((vec![0], None)), vec![1, 2, 3, 4, 5, 0])
        );
        assert_eq!(run(&[2], 3).0, None);
        assert_eq!(run(&[2], 2).0, None);
        assert_eq!(run(&[9], 2).0, None);
    }
}
