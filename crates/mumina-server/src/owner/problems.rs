//! Recent warnings and errors of the server, for the problem list of a SuperUser, who may not
//! have a shell to read the log with.

use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::{Mutex, MutexGuard, PoisonError};

use mumina_protocol::{Problem, Severity};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

const MAX_PROBLEMS: usize = 50;
const MAX_TEXT_CHARS: usize = 400;
/// Older ones are left to the log.
const KEEP_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// The log is one per process, so this is too. Oldest first.
static RECENT: Mutex<VecDeque<Problem>> = Mutex::new(VecDeque::new());

fn recent() -> MutexGuard<'static, VecDeque<Problem>> {
    RECENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> u64 {
    u64::try_from(crate::store::unix_now_ms()).unwrap_or(0)
}

/// Collects what this server logs as a warning or an error.
pub struct ProblemLayer;

impl<S: Subscriber> Layer<S> for ProblemLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let meta = event.metadata();
        let severity = match *meta.level() {
            Level::ERROR => Severity::Error,
            Level::WARN => Severity::Warning,
            _ => return,
        };
        // Libraries warn about things nobody can do anything about.
        if !meta.target().starts_with("mumina") {
            return;
        }
        let mut text = Text::default();
        event.record(&mut text);
        add(&mut recent(), severity, text.finish(), now_ms());
    }
}

/// The message, then the fields as `name: value`.
#[derive(Default)]
struct Text {
    message: String,
    fields: String,
}

impl Visit for Text {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.fields, ", {}: {value:?}", field.name());
        }
    }
}

impl Text {
    fn finish(self) -> String {
        let text = match self.fields.strip_prefix(", ") {
            Some(fields) => format!("{} ({fields})", self.message),
            None => self.message,
        };
        text.chars().take(MAX_TEXT_CHARS).collect()
    }
}

fn add(list: &mut VecDeque<Problem>, severity: Severity, text: String, now: u64) {
    let seen = list
        .iter()
        .position(|p| p.text == text && p.severity == severity)
        .and_then(|i| list.remove(i));
    let count = seen.map_or(0, |p| p.count).saturating_add(1);
    if list.len() == MAX_PROBLEMS {
        list.pop_front();
    }
    list.push_back(Problem {
        severity,
        text,
        at_ms: Some(now),
        count,
    });
}

/// Errors first, and the newest first among equals.
pub(crate) fn recent_problems() -> Vec<Problem> {
    let oldest = now_ms().saturating_sub(KEEP_MS);
    let mut out: Vec<Problem> = recent()
        .iter()
        .rev()
        .filter(|p| p.at_ms >= Some(oldest))
        .cloned()
        .collect();
    out.sort_by_key(|p| p.severity);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn repeated_problems_are_counted_and_the_list_is_short() {
        let mut list = VecDeque::new();
        for i in 0..60u64 {
            add(&mut list, Severity::Warning, format!("{}", i % 55), i);
        }
        assert_eq!(list.len(), MAX_PROBLEMS);
        let last = list.back().unwrap();
        assert_eq!(
            (last.text.as_str(), last.count),
            ("4", 1),
            "it had been dropped"
        );
        add(&mut list, Severity::Warning, "4".into(), 99);
        let last = list.back().unwrap();
        assert_eq!((last.count, last.at_ms), (2, Some(99)));
        assert_eq!(list.len(), MAX_PROBLEMS);
    }

    #[test]
    fn warnings_of_the_server_are_collected_with_their_fields() {
        let subscriber = tracing_subscriber::registry().with(ProblemLayer);
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(error = %"disk gone", "problem layer test");
            tracing::info!("problem layer info");
            tracing::warn!(target: "quinn", "problem layer library");
        });
        let texts: Vec<_> = recent_problems().into_iter().map(|p| p.text).collect();
        assert!(texts.contains(&"problem layer test (error: disk gone)".to_string()));
        assert!(
            !texts
                .iter()
                .any(|t| t.contains("info") || t.contains("library"))
        );
    }
}
