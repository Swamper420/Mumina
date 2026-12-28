//! The tombstone dialog: shown while the core's `CoopView::obituary` is set (my previous
//! chicken died because I stayed away for `NEGLECT_SECS`), closed with `Coop::dismiss_obituary`.

use std::rc::Rc;

use mumina_chicken::wire::Obituary;

use super::state;
use crate::app::ArcadeMenu;

pub fn install(app: &Rc<ArcadeMenu>) {
    let weak = Rc::downgrade(app);
    state(app).on_dismiss_obituary(move || {
        if let Some(app) = weak.upgrade() {
            let coop = app.model.coop.local.borrow().coop.clone();
            if let Some(coop) = coop {
                coop.dismiss_obituary();
            }
            apply(&app);
        }
    });
}

/// Mirror the current obituary (if any) into `CoopState`.
pub fn apply(app: &Rc<ArcadeMenu>) {
    let obituary = {
        let l = app.model.coop.local.borrow();
        l.coop.as_ref().and_then(|c| c.view().obituary.clone())
    };
    let st = state(app);
    st.set_obituary_open(obituary.is_some());
    if let Some(obituary) = obituary {
        let (title, text) = describe(&obituary);
        st.set_obituary_title(title.into());
        st.set_obituary_text(text.into());
    }
}

/// The dialog's title and body.
fn describe(o: &Obituary) -> (String, String) {
    let level = o
        .level
        .map_or_else(|| "Still an egg".to_owned(), |l| format!("Level {l}"));
    let days = if o.days_away == 1 { "day" } else { "days" };
    let text = format!(
        "{level}, {}\u{2013}{} record. You were away {} {days}, so your chicken died of \
         neglect. A new egg is waiting for you.",
        o.wins, o.losses, o.days_away
    );
    (format!("R.I.P. {}", o.name), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obituaries_read_naturally() {
        let mut o = Obituary {
            name: "Nugget".into(),
            level: Some(7),
            wins: 5,
            losses: 2,
            days_away: 15,
        };
        let (title, text) = describe(&o);
        assert_eq!(title, "R.I.P. Nugget");
        assert_eq!(
            text,
            "Level 7, 5\u{2013}2 record. You were away 15 days, so your chicken died of \
             neglect. A new egg is waiting for you."
        );
        o.level = None;
        assert!(
            describe(&o)
                .1
                .starts_with("Still an egg, 5\u{2013}2 record.")
        );
    }
}
