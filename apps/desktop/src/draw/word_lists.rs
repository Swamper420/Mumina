//! Map the server's catalog and editor responses onto the game window.

use std::rc::Rc;

use mumina_draw::wire::{
    DrawGameRequest, DrawWordListDraft, DrawWordListRequest, DrawWordListResponse,
    DrawWordListSummary, DrawWordListVersion, MAX_DRAW_LIST_WORDS,
};
use mumina_games_ui::DrawState;
use slint::{ModelRc, SharedString, VecModel};

use super::{DrawUi, view};
use crate::app::ArcadeMenu;

#[derive(Default)]
pub(super) struct WordLists {
    catalog: Vec<DrawWordListSummary>,
    editing: Option<DrawWordListVersion>,
    generation: u64,
}

fn models(strings: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from_iter(
        strings.into_iter().map(SharedString::from),
    ))
}

fn label(list: &DrawWordListSummary) -> String {
    format!(
        "{} · {} ({} words)",
        list.name, list.language, list.word_count
    )
}

impl DrawUi {
    pub(super) fn configure(self: &Rc<Self>, app: &Rc<ArcadeMenu>) {
        let ds = self.state();
        let word_list_id = match usize::try_from(ds.get_word_list_index()) {
            Ok(index) if index > 0 => self
                .word_lists
                .borrow()
                .catalog
                .get(index - 1)
                .map(|list| list.version.id)
                .or_else(|| self.local.borrow().state.as_ref()?.settings.word_list_id),
            _ => None,
        };
        self.request(
            app,
            DrawGameRequest::Configure {
                settings: view::settings_from(&ds, word_list_id),
            },
        );
    }

    pub(super) fn has_word_list(&self, id: u32) -> bool {
        self.word_lists
            .borrow()
            .catalog
            .iter()
            .any(|list| list.version.id == id)
    }

    pub(super) fn render_word_list_selection(&self, selected: Option<u32>) {
        let ds = self.state();
        let lists = self.word_lists.borrow();
        let mut options = vec!["Built-in English".to_string()];
        options.extend(lists.catalog.iter().map(label));
        let index = match selected {
            None => 0,
            Some(id) => lists
                .catalog
                .iter()
                .position(|list| list.version.id == id)
                .map_or_else(
                    || {
                        options.push("Unavailable word list".into());
                        options.len() - 1
                    },
                    |i| i + 1,
                ),
        };
        ds.set_word_list_options(models(options));
        ds.set_word_list_index(i32::try_from(index).unwrap_or_default());
    }

    pub(super) fn reset_word_lists(&self) {
        let generation = self.word_lists.borrow().generation.wrapping_add(1);
        self.word_lists.replace(WordLists {
            generation,
            ..WordLists::default()
        });
        let ds = self.state();
        ds.set_word_lists_open(false);
        ds.set_word_lists_busy(false);
        ds.set_word_lists_ready(false);
        ds.set_word_lists_error(SharedString::new());
        ds.set_editable_lists(models([]));
        self.render_word_list_selection(None);
    }

    pub(super) fn refresh_word_lists(self: &Rc<Self>, app: &Rc<ArcadeMenu>) {
        self.word_list_request(app, DrawWordListRequest::List);
    }

    fn new_list(&self) {
        self.word_lists.borrow_mut().editing = None;
        let ds = self.state();
        ds.set_word_list_editor(true);
        ds.set_word_list_existing(false);
        ds.set_word_list_confirm_remove(false);
        ds.set_word_list_name(SharedString::new());
        ds.set_word_list_language(SharedString::new());
        ds.set_word_list_words(SharedString::new());
        ds.set_word_lists_error(SharedString::new());
    }

    /// Open the list editor prefilled with this game's saveable custom words.
    pub(super) fn save_words_as_list(&self) {
        let words = self
            .local
            .borrow()
            .state
            .as_ref()
            .map(|s| s.saveable_words.clone())
            .unwrap_or_default();
        if words.is_empty() {
            return;
        }
        self.new_list();
        let ds = self.state();
        ds.set_word_list_name("Custom words".into());
        ds.set_word_list_language("English".into());
        ds.set_word_list_words(words.join("\n").into());
        ds.set_word_lists_open(true);
    }

    fn save_list(self: &Rc<Self>, app: &Rc<ArcadeMenu>) {
        let ds = self.state();
        let input = ds.get_word_list_words();
        let words: Vec<String> = input
            .split([',', '\n'])
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .take(MAX_DRAW_LIST_WORDS + 1)
            .map(str::to_owned)
            .collect();
        let version = self.word_lists.borrow().editing;
        self.word_list_request(
            app,
            DrawWordListRequest::Save {
                version,
                draft: DrawWordListDraft {
                    name: ds.get_word_list_name().to_string(),
                    language: ds.get_word_list_language().to_string(),
                    words,
                },
            },
        );
    }

    fn word_list_request(self: &Rc<Self>, app: &Rc<ArcadeMenu>, request: DrawWordListRequest) {
        let ds = self.state();
        if ds.get_word_lists_busy() {
            return;
        }
        ds.set_word_lists_busy(true);
        ds.set_word_lists_error(SharedString::new());
        let generation = self.word_lists.borrow().generation;
        let list_only = matches!(request, DrawWordListRequest::List);
        let games = app.games();
        let weak = Rc::downgrade(self);
        app.spawn(
            async move { games.draw_word_list_request(request).await },
            move |_, result| {
                let Some(ui) = weak.upgrade() else { return };
                if ui.word_lists.borrow().generation != generation {
                    return;
                }
                let ds = ui.state();
                ds.set_word_lists_busy(false);
                match result {
                    Ok(DrawWordListResponse::Catalog(catalog)) => {
                        ds.set_editable_lists(models(
                            catalog.iter().filter(|l| l.can_edit).map(label),
                        ));
                        ds.set_editable_list_index(0);
                        ds.set_word_lists_ready(true);
                        if !list_only {
                            ds.set_word_list_editor(false);
                        }
                        ui.word_lists.borrow_mut().catalog = catalog;
                        let selected = ui
                            .local
                            .borrow()
                            .state
                            .as_ref()
                            .and_then(|s| s.settings.word_list_id);
                        ui.render_word_list_selection(selected);
                    }
                    Ok(DrawWordListResponse::Draft { version, draft }) => {
                        ui.word_lists.borrow_mut().editing = Some(version);
                        ds.set_word_list_name(draft.name.into());
                        ds.set_word_list_language(draft.language.into());
                        ds.set_word_list_words(draft.words.join("\n").into());
                        ds.set_word_list_confirm_remove(false);
                        ds.set_word_list_existing(true);
                        ds.set_word_list_editor(true);
                    }
                    Ok(DrawWordListResponse::Error(message)) => {
                        ds.set_word_lists_error(message.into())
                    }
                    Err(error) => ds.set_word_lists_error(error.to_string().into()),
                }
            },
        );
    }
}

/// Connect the word-list callbacks of one window's copy of `DrawState`.
pub(super) fn wire(app: &Rc<ArcadeMenu>, ui: &Rc<DrawUi>, ds: &DrawState<'_>) {
    let weak = Rc::downgrade(ui);
    let app_weak = Rc::downgrade(app);
    ds.on_refresh_word_lists(move || {
        if let (Some(ui), Some(app)) = (weak.upgrade(), app_weak.upgrade()) {
            ui.refresh_word_lists(&app);
        }
    });
    let weak = Rc::downgrade(ui);
    ds.on_new_word_list(move || {
        if let Some(ui) = weak.upgrade() {
            ui.new_list();
        }
    });
    let weak = Rc::downgrade(ui);
    let app_weak = Rc::downgrade(app);
    ds.on_edit_word_list(move |index| {
        let (Some(ui), Some(app), Ok(index)) =
            (weak.upgrade(), app_weak.upgrade(), usize::try_from(index))
        else {
            return;
        };
        let id = ui
            .word_lists
            .borrow()
            .catalog
            .iter()
            .filter(|list| list.can_edit)
            .nth(index)
            .map(|list| list.version.id);
        if let Some(id) = id {
            ui.word_list_request(&app, DrawWordListRequest::Edit { id });
        }
    });
    let weak = Rc::downgrade(ui);
    let app_weak = Rc::downgrade(app);
    ds.on_save_word_list(move || {
        if let (Some(ui), Some(app)) = (weak.upgrade(), app_weak.upgrade()) {
            ui.save_list(&app);
        }
    });
    let weak = Rc::downgrade(ui);
    let app_weak = Rc::downgrade(app);
    ds.on_remove_word_list(move || {
        if let (Some(ui), Some(app)) = (weak.upgrade(), app_weak.upgrade()) {
            let version = ui.word_lists.borrow().editing;
            if let Some(version) = version {
                ui.word_list_request(&app, DrawWordListRequest::Remove { version });
            }
        }
    });
}
