//! Importing an artist's releases one after another, each on its own or into one discography.

use std::collections::VecDeque;

use mumina_protocol::{MAX_PLAYLIST_NAME, MusicRelease, clip_chars};

use super::*;

struct ImportRun {
    generation: u64,
    bot: u16,
    artist_name: String,
    combine_playlist_id: Option<i64>,
    combine_name: Option<String>,
    remaining: VecDeque<MusicRelease>,
    total: usize,
    done: usize,
    imported: usize,
    skipped: usize,
    failed: usize,
    last_error: Option<String>,
}

impl MusicWin {
    pub(super) fn artist_cancel_import(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        if !self.state().get_artist_importing() {
            return;
        }
        let _ = self.next_gen(GEN_ARTIST);
        let ms = self.state();
        ms.set_artist_importing(false);
        ms.set_artist_import_text("".into());
        self.load_playlists(app);
        self.show_status("Artist import cancelled.", false);
    }

    pub(super) fn artist_import(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let (artist_name, selected): (String, VecDeque<MusicRelease>) = {
            let l = self.local.borrow();
            let list = l
                .import
                .releases
                .iter()
                .zip(l.import.checked.iter())
                .filter(|(_, c)| **c)
                .map(|(r, _)| r.clone())
                .collect();
            let name = match &l.import.missing_of {
                Some(name) => name.clone(),
                None => cards::clean_artist(&l.import.channel_name).to_string(),
            };
            (name, list)
        };
        if selected.is_empty() {
            return;
        }
        let ms = self.state();
        let combine = ms.get_artist_combine() && !ms.get_artist_new();
        let combine_name = ms.get_artist_combine_name().trim().to_string();
        if combine && combine_name.is_empty() {
            ms.set_artist_error("Enter a name for the combined list.".into());
            return;
        }
        let generation = self.next_gen(GEN_ARTIST);
        let total = selected.len();
        ms.set_artist_error("".into());
        ms.set_artist_importing(true);
        ms.set_artist_import_progress(0.0);
        let run = ImportRun {
            generation,
            bot,
            artist_name,
            combine_playlist_id: None,
            combine_name: combine.then_some(combine_name.clone()),
            remaining: selected,
            total,
            done: 0,
            imported: 0,
            skipped: 0,
            failed: 0,
            last_error: None,
        };
        if combine {
            ms.set_artist_import_text(format!("Creating \"{combine_name}\"…").into());
            self.start_combined_import(app, run, combine_name);
        } else {
            self.import_next_release(app, run);
        }
    }

    fn start_combined_import(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        run: ImportRun,
        name: String,
    ) {
        let bot = run.bot;
        let generation = run.generation;
        let artist = Some(run.artist_name.clone());
        let wanted = name.to_lowercase();
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::CreatePlaylist {
                name,
                from_queue: false,
                kind: MusicPlaylistKind::Discography,
                artist,
            },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_ARTIST) != generation {
                    return;
                }
                match res {
                    Ok(BotPanelResponse::Done { .. }) => {
                        ui.find_combined_playlist_and_import(app, run, wanted);
                    }
                    Ok(BotPanelResponse::Failed { message }) => {
                        ui.state().set_artist_importing(false);
                        ui.state().set_artist_error(message.into());
                    }
                    Ok(_) => {
                        ui.state().set_artist_importing(false);
                        ui.state().set_artist_error(UNEXPECTED.into());
                    }
                    Err(e) => {
                        ui.state().set_artist_importing(false);
                        ui.state().set_artist_error(e.into());
                    }
                }
            },
        );
    }

    fn find_combined_playlist_and_import(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        mut run: ImportRun,
        wanted: String,
    ) {
        let bot = run.bot;
        let generation = run.generation;
        let w = Rc::downgrade(self);
        super::super::send(app, bot, MusicRequest::Playlists, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if ui.current_gen(GEN_ARTIST) != generation {
                return;
            }
            if let Ok(BotPanelResponse::Music(MusicResponse::Playlists(lists))) = res
                && let Some(p) = lists.iter().find(|p| p.name.to_lowercase() == wanted)
            {
                run.combine_playlist_id = Some(p.id);
                ui.import_next_release(app, run);
                return;
            }
            ui.state().set_artist_importing(false);
            ui.state()
                .set_artist_error("Could not find the newly created playlist.".into());
        });
    }

    fn import_next_release(self: &Rc<Self>, app: &Rc<MusicPresenter>, mut run: ImportRun) {
        let Some(release) = run.remaining.pop_front() else {
            self.finish_artist_import(app, run);
            return;
        };
        let step_num = run.done + 1;
        let progress = run.done as f32 / run.total.max(1) as f32;
        let ms = self.state();
        ms.set_artist_import_progress(progress);
        ms.set_artist_import_text(
            format!("Importing {step_num} of {}: {}…", run.total, release.title).into(),
        );

        let request = match run.combine_playlist_id {
            Some(playlist_id) => MusicRequest::AddToPlaylist {
                playlist_id,
                sources: vec![MusicSource::Link { url: release.url }],
                ask_duplicates: false,
            },
            None => MusicRequest::CreatePlaylistFromLink {
                name: album_name(&run.artist_name, &release.title),
                url: release.url,
                kind: MusicPlaylistKind::Album,
                artist: Some(run.artist_name.clone()),
                release: release.release,
            },
        };
        let bot = run.bot;
        let generation = run.generation;
        let w = Rc::downgrade(self);
        super::super::send(app, bot, request, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if ui.current_gen(GEN_ARTIST) != generation {
                return;
            }
            run.done += 1;
            match res {
                Ok(BotPanelResponse::Done { .. }) => run.imported += 1,
                Ok(BotPanelResponse::Failed { message })
                    if message.to_ascii_lowercase().contains("already exists") =>
                {
                    run.skipped += 1;
                }
                Ok(BotPanelResponse::Failed { message }) => {
                    run.failed += 1;
                    run.last_error = Some(message);
                }
                Ok(_) => run.failed += 1,
                Err(e) => {
                    run.failed += 1;
                    run.last_error = Some(e);
                }
            }
            ui.import_next_release(app, run);
        });
    }

    fn finish_artist_import(self: &Rc<Self>, app: &Rc<MusicPresenter>, run: ImportRun) {
        let ms = self.state();
        ms.set_artist_importing(false);
        ms.set_artist_import_progress(1.0);
        if run.imported == 0 && run.failed > 0 {
            let msg = run
                .last_error
                .unwrap_or_else(|| "Could not import any releases.".to_string());
            ms.set_artist_error(msg.into());
            return;
        }
        ms.set_artist_open(false);
        ms.invoke_go(MusicTab::Artists);
        self.open_artist(app, &run.artist_name);
        self.load_playlists(app);

        let summary = if let Some(name) = run.combine_name {
            if run.failed > 0 {
                format!(
                    "Imported {} of {} releases into \"{name}\" ({} failed).",
                    run.imported, run.total, run.failed
                )
            } else {
                format!(
                    "Imported {} release{} into \"{name}\".",
                    run.imported,
                    if run.imported == 1 { "" } else { "s" }
                )
            }
        } else {
            let mut parts = vec![format!(
                "Imported {} release{}",
                run.imported,
                if run.imported == 1 { "" } else { "s" }
            )];
            if run.skipped > 0 {
                parts.push(format!("{} already existed", run.skipped));
            }
            if run.failed > 0 {
                parts.push(format!("{} failed", run.failed));
            }
            format!("{}.", parts.join(", "))
        };
        self.show_status(&summary, false);
    }
}

/// `"Artist - Release"`, avoiding `"Artist - Artist - ..."` and clipping to the playlist limit.
pub(super) fn album_name(artist: &str, release_title: &str) -> String {
    let artist = artist.trim();
    let release = release_title.trim();
    let combined = if artist.is_empty()
        || release
            .to_ascii_lowercase()
            .starts_with(&artist.to_ascii_lowercase())
    {
        release.to_string()
    } else {
        format!("{artist} - {release}")
    };
    clip_chars(&combined, MAX_PLAYLIST_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn album_names_carry_the_artist_once() {
        let name = |release| album_name("Daft Punk", release);
        assert_eq!(name("Discovery"), "Daft Punk - Discovery");
        assert_eq!(name("Daft Punk - Alive 2007"), "Daft Punk - Alive 2007");
    }
}
