//! Covers for what is on screen, and only for that: rows, cards and the pictures next to them.

use super::*;

impl MusicWin {
    /// Fill in every cover on screen the cache has and ask for the others. Runs again whenever a
    /// cover arrives, so requests that were dropped meanwhile are repeated until none is missing.
    pub(super) fn fill_covers(&self, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let cover = |key: &str, px: u16| {
            (!key.is_empty())
                .then(|| thumb(app, bot, key, px))
                .flatten()
        };
        let ms = self.state();
        let (rows, cards) = {
            let l = self.local.borrow();
            (l.on_screen, l.cards_on_screen)
        };
        // The newest request goes first: ask from the bottom up, the large pictures last.
        let fill_rows = |model: &VecModel<MusicRow>, (first, last): (usize, usize)| {
            for i in (first..last.min(model.row_count())).rev() {
                if let Some(mut row) = model.row_data(i)
                    && row.art
                    && !row.has_thumb
                    && let Some(image) = cover(&row.key, ROW_PX)
                {
                    row.thumb = image;
                    row.has_thumb = true;
                    model.set_row_data(i, row);
                }
            }
        };
        let fill_cards = |model: &VecModel<MusicCard>, (first, last): (usize, usize), px: u16| {
            for i in (first..last.min(model.row_count())).rev() {
                if let Some(mut card) = model.row_data(i)
                    && fill_card(&mut card, px, &cover)
                {
                    model.set_row_data(i, card);
                }
            }
        };
        fill_cards(&self.rail, (0, usize::MAX), ROW_PX);
        let (first, last) = cards[4];
        for i in (first..last.min(self.artist_releases.row_count())).rev() {
            if let Some(mut row) = self.artist_releases.row_data(i)
                && row.art
                && !row.has_thumb
                && let Some(image) = cover(&row.url, ROW_PX)
            {
                row.thumb = image;
                row.has_thumb = true;
                self.artist_releases.set_row_data(i, row);
            }
        }
        for i in (0..self.artist_channels.row_count()).rev() {
            if let Some(mut row) = self.artist_channels.row_data(i)
                && row.art
                && !row.has_thumb
                && let Some(image) = cover(&row.url, ROW_PX)
            {
                row.thumb = image;
                row.has_thumb = true;
                self.artist_channels.set_row_data(i, row);
            }
        }
        if ms.get_search_open() {
            match ms.get_search_group() {
                0 => {
                    fill_rows(&self.found_queue, (0, 3));
                    fill_rows(&self.found_songs, (0, 6));
                    for model in &self.found_cards {
                        fill_cards(model, (0, 12), ROW_PX);
                    }
                }
                group @ 1..=3 => {
                    fill_cards(&self.found_cards[group as usize - 1], cards[3], CARD_PX);
                }
                4 => fill_rows(&self.found_songs, rows[LIST_FOUND as usize]),
                online::MUSIC => {
                    fill_rows(&self.online_songs, (0, usize::MAX));
                    for model in self.online_cards.iter().rev() {
                        fill_cards(model, (0, usize::MAX), ROW_PX);
                    }
                }
                _ => fill_rows(&self.online_songs, rows[LIST_ONLINE as usize]),
            }
        } else {
            match ms.get_tab() {
                MusicTab::Queue => {}
                MusicTab::History => fill_rows(&self.history, rows[LIST_HISTORY as usize]),
                MusicTab::Songs => fill_rows(&self.library, rows[LIST_LIBRARY as usize]),
                _ if ms.get_playlist_id() >= 0 => {
                    fill_rows(&self.items, rows[LIST_ITEMS as usize]);
                    let mut card = ms.get_detail_card();
                    if fill_card(&mut card, ART_PX, &cover) {
                        ms.set_detail_card(card);
                    }
                }
                MusicTab::Playlists => fill_cards(&self.playlist_cards, cards[0], CARD_PX),
                MusicTab::Artists => {
                    if ms.get_artist_name().is_empty() && ms.get_artist_mode() == 0 {
                        fill_cards(&self.artist_cards, cards[1], CARD_PX);
                    } else {
                        fill_cards(&self.album_cards, cards[2], CARD_PX);
                        let mut card = ms.get_artist_card();
                        if fill_card(&mut card, ART_PX, &cover) {
                            ms.set_artist_card(card);
                        }
                    }
                }
            }
        }
        fill_rows(&self.queue, rows[LIST_QUEUE as usize]);
        // Phones show the next song on the now-playing page.
        if let Ok(next) = usize::try_from(ms.get_queue_current() + 1) {
            fill_rows(&self.queue, (next, next + 1));
        }
        if !ms.get_has_art()
            && let Some(key) = self.art_key(app)
            && let Some(image) = cover(&key, ART_PX)
        {
            ms.set_art(image);
            ms.set_has_art(true);
        }
    }

    /// Cover art key of the current song.
    fn art_key(&self, app: &MusicPresenter) -> Option<String> {
        let bot = self.bot()?;
        let local = app.model.local.borrow();
        local
            .panel(bot)
            .and_then(rows::music)
            .and_then(|m| m.current.as_ref())
            .filter(|t| t.has_thumbnail)
            .map(|t| t.key.clone())
    }

    /// Show `cards`, keeping the pictures of those that stay in place.
    pub(super) fn show_cards(model: &VecModel<MusicCard>, mut cards: Vec<MusicCard>) {
        for (card, old) in cards.iter_mut().zip(model.iter()) {
            keep_covers(card, &old);
        }
        sync(model, cards);
    }
}

/// The same card keeps the pictures it has.
pub(super) fn keep_covers(card: &mut MusicCard, old: &MusicCard) {
    let same = (
        &card.key_a,
        &card.key_b,
        &card.key_c,
        &card.key_d,
        card.covers,
    ) == (&old.key_a, &old.key_b, &old.key_c, &old.key_d, old.covers);
    if same {
        card.a = old.a.clone();
        card.b = old.b.clone();
        card.c = old.c.clone();
        card.d = old.d.clone();
        card.has_a = old.has_a;
        card.has_b = old.has_b;
        card.has_c = old.has_c;
        card.has_d = old.has_d;
    }
}

/// Fill what `cover` has of a card's pictures (`px`: size of a single one); true when it
/// changed.
fn fill_card(
    card: &mut MusicCard,
    px: u16,
    cover: &impl Fn(&str, u16) -> Option<slint::Image>,
) -> bool {
    let (px, tiles) = match card.covers {
        0 => return false,
        1 => (px, 1),
        _ => (ROW_PX, 4),
    };
    let mut changed = false;
    let slots = [
        (&card.key_a, &mut card.a, &mut card.has_a),
        (&card.key_b, &mut card.b, &mut card.has_b),
        (&card.key_c, &mut card.c, &mut card.has_c),
        (&card.key_d, &mut card.d, &mut card.has_d),
    ];
    for (key, image, has) in slots.into_iter().take(tiles).rev() {
        if !*has && let Some(got) = cover(key, px) {
            *image = got;
            *has = true;
            changed = true;
        }
    }
    changed
}
