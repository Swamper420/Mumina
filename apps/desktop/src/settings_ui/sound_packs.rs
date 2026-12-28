//! Settings > Sounds: choosing, importing and sharing sound packs.
use std::path::PathBuf;
use std::rc::Rc;

use mumina_client_core::{ClientError, SOUND_GROUPS, SoundOrigin, SoundPack};
use slint::{ComponentHandle, SharedString};

use super::settings_error;
use super::sounds::{close, dialog_error, is_open, load, on, open_dialog, run, state};
use crate::app::SettingsPresenter;
use crate::{SettingsState, SoundDialog};

pub(super) fn install(app: &Rc<SettingsPresenter>) {
    on!(app, on_pick_pack, |app| {
        app.spawn(
            crate::dialogs::pick_file("Import a sound pack"),
            |app, p| {
                if let Some(path) = p {
                    offer_pack(app, path);
                }
            },
        );
    });
    on!(app, on_select_pack, |app, i| {
        let id = usize::try_from(i - 1)
            .ok()
            .and_then(|i| app.model.borrow().sounds.packs.get(i).cloned());
        run(
            &app,
            move |ctrl| async move { ctrl.select_sound_pack(id).await },
        );
    });
    on!(app, on_remove_pack, |app| {
        let i = state(&app).get_pack_index() - 1;
        let id = usize::try_from(i)
            .ok()
            .and_then(|i| app.model.borrow().sounds.packs.get(i).cloned());
        close(&app);
        if let Some(id) = id {
            run(
                &app,
                move |ctrl| async move { ctrl.remove_sound_pack(id).await },
            );
        }
    });
    on!(app, on_open_export, |app| open_export(&app));
    on!(app, on_export, |app| export(&app));
    on!(app, on_attach_export, |app| {
        let path = app.model.borrow_mut().sounds.exported.take();
        close(&app);
        app.ui.global::<SettingsState>().invoke_close_settings();
        if let Some(path) = path {
            app.attach_pack(path);
        }
    });
    on!(app, on_show_export, |app| {
        let path = app.model.borrow().sounds.exported.clone();
        if let Some(dir) = path.as_deref().and_then(std::path::Path::parent)
            && let Err(e) = crate::ui_util::open_path_in_os(dir)
        {
            app.error(format!("Couldn't open the folder: {e}"));
        }
    });
    on!(app, on_install, |app| install_pack(&app));
}

fn open_export(app: &Rc<SettingsPresenter>) {
    open_dialog(app, SoundDialog::Export);
    let st = state(app);
    if st.get_pack_name().is_empty() {
        st.set_pack_name("My sounds".into());
    }
    // Shown for the user to change or clear; nothing else puts a name into the file.
    st.set_author(app.ui.global::<SettingsState>().get_draft().nickname);
}

fn export(app: &Rc<SettingsPresenter>) {
    let st = state(app);
    if st.get_busy() {
        return;
    }
    st.set_busy(true);
    st.set_dialog_error(SharedString::new());
    let (name, author) = (st.get_pack_name().to_string(), st.get_author().to_string());
    let number = app.model.borrow().sounds.dialog;
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.export_sounds(name, author).await },
        move |app, res| {
            let st = state(app);
            st.set_busy(false);
            match res {
                Ok(path) if is_open(app, number) => {
                    open_dialog(app, SoundDialog::Exported);
                    st.set_exported_path(path.display().to_string().into());
                    st.set_can_attach(app.store().get_connected());
                    app.model.borrow_mut().sounds.exported = Some(path);
                }
                Ok(path) => app.notice(format!("Saved your sounds as {}", path.display())),
                Err(e) if is_open(app, number) => dialog_error(app, &e.to_string()),
                Err(e) => settings_error(app, e.to_string()),
            }
        },
    );
}

/// Read a sound pack and ask whether to use it, in the settings.
pub(crate) fn offer_pack(app: &Rc<SettingsPresenter>, path: PathBuf) {
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let pack = ctrl.open_sound_pack(path).await?;
            let own = ctrl.sounds().await;
            let own = own.sounds.iter().any(|s| s.origin == SoundOrigin::Own);
            Ok::<_, ClientError>((pack, own))
        },
        |app, res| match res {
            Ok((pack, own)) => {
                if !app.ui.global::<SettingsState>().get_open() {
                    super::open(app, "sounds");
                }
                open_dialog(app, SoundDialog::Import);
                let st = state(app);
                st.set_import_name(pack.name.clone().into());
                st.set_import_author(pack.author.clone().into());
                st.set_import_text(import_text(&pack).into());
                st.set_import_sounds(import_sounds(&pack).into());
                st.set_import_asks(own);
                st.set_import_choice(0);
                app.model.borrow_mut().sounds.pack = Some(pack);
            }
            Err(e) => settings_error(app, e.to_string()),
        },
    );
}

fn import_text(pack: &SoundPack) -> String {
    let n = pack.cues();
    let mut text = format!("{n} sound{}.", if n == 1 { "" } else { "s" });
    match pack.skipped {
        0 => {}
        1 => text.push_str(" One more doesn't work in this version of Mumina and is left out."),
        n => text.push_str(&format!(
            " {n} more don't work in this version of Mumina and are left out."
        )),
    }
    text
}

/// What the pack has sounds for, in the order of the settings.
fn import_sounds(pack: &SoundPack) -> String {
    const SHOWN: usize = 8;
    let labels: Vec<&str> = SOUND_GROUPS
        .iter()
        .flat_map(|g| g.cues)
        .filter(|cue| pack.clips.iter().any(|c| c.cue == **cue))
        .map(|cue| cue.label())
        .collect();
    let mut text = labels[..labels.len().min(SHOWN)].join(", ");
    if labels.len() > SHOWN {
        text.push_str(&format!(" and {} more", labels.len() - SHOWN));
    }
    text
}

fn install_pack(app: &Rc<SettingsPresenter>) {
    let st = state(app);
    let replace = st.get_import_asks() && st.get_import_choice() == 1;
    let Some(pack) = app.model.borrow_mut().sounds.pack.take() else {
        return;
    };
    close(app);
    st.set_busy(true);
    let ctrl = app.ctrl();
    let name = pack.name.clone();
    app.spawn(
        async move { ctrl.install_sound_pack(pack, replace).await },
        move |app, res| {
            state(app).set_busy(false);
            match res {
                Ok(saved) => {
                    let kept = saved.moved_to.map_or(String::new(), |pack| {
                        format!(" Your own sounds are in the pack \"{pack}\".")
                    });
                    app.notice(format!("Now using the sounds of \"{name}\".{kept}"));
                }
                Err(e) => settings_error(app, e.to_string()),
            }
            load(app);
        },
    );
}
