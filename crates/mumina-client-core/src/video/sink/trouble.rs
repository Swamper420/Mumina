//! Tells a viewer why a share plays badly here, once it is more than a hiccup.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::share::ViewerProblem;

/// This many incidents ...
const INCIDENTS: usize = 3;
/// ... within this time are a problem.
const WITHIN: Duration = Duration::from_secs(12);
/// Without another incident for this long it is over.
const CALM: Duration = Duration::from_secs(15);

#[derive(Default)]
struct Incidents(VecDeque<Instant>);

impl Incidents {
    fn add(&mut self, now: Instant) -> bool {
        self.0.push_back(now);
        while self
            .0
            .front()
            .is_some_and(|&at| now.saturating_duration_since(at) > WITHIN)
        {
            self.0.pop_front();
        }
        self.0.len() >= INCIDENTS
    }
}

#[derive(Default)]
pub(super) struct Trouble {
    decoder: Incidents,
    download: Incidents,
    problem: Option<(ViewerProblem, Instant)>,
}

impl Trouble {
    /// The decoder was so far behind that it had to leave pictures out.
    pub fn on_decoder_behind(&mut self, now: Instant) {
        if self.decoder.add(now) {
            self.set(ViewerProblem::DecodeTooSlow, now);
        }
    }

    /// The server left pictures out for us, or they came much too late.
    pub fn on_download_behind(&mut self, now: Instant) {
        // A slow decoder also makes the download look slow.
        let decoder = matches!(self.problem, Some((ViewerProblem::DecodeTooSlow, _)));
        if self.download.add(now) && !decoder {
            self.set(ViewerProblem::SlowDownload, now);
        }
    }

    pub fn on_unsupported(&mut self, detail: String, now: Instant) {
        self.problem = Some((ViewerProblem::Unsupported { detail }, now));
    }

    /// The stream has another format, so what was wrong with the old one may be over.
    pub fn on_new_format(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, problem: ViewerProblem, now: Instant) {
        if !self.is_unsupported() {
            self.problem = Some((problem, now));
        }
    }

    pub fn is_unsupported(&self) -> bool {
        matches!(self.problem, Some((ViewerProblem::Unsupported { .. }, _)))
    }

    pub fn problem(&mut self, now: Instant) -> Option<&ViewerProblem> {
        if !self.is_unsupported()
            && self
                .problem
                .as_ref()
                .is_some_and(|&(_, since)| now.saturating_duration_since(since) > CALM)
        {
            self.problem = None;
        }
        self.problem.as_ref().map(|(problem, _)| problem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hiccup_is_no_problem_but_repeated_ones_are_until_it_is_calm() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let mut trouble = Trouble::default();
        for secs in [0, 10, 20, 30] {
            trouble.on_download_behind(at(secs));
            assert_eq!(trouble.problem(at(secs)), None);
        }
        for secs in [40, 43, 46] {
            trouble.on_download_behind(at(secs));
        }
        assert_eq!(trouble.problem(at(47)), Some(&ViewerProblem::SlowDownload));
        assert!(trouble.problem(at(60)).is_some());
        assert_eq!(trouble.problem(at(62)), None);
    }

    #[test]
    fn the_decoder_explains_a_slow_download_not_the_other_way() {
        let now = Instant::now();
        let mut trouble = Trouble::default();
        for _ in 0..INCIDENTS {
            trouble.on_decoder_behind(now);
            trouble.on_download_behind(now);
        }
        assert_eq!(trouble.problem(now), Some(&ViewerProblem::DecodeTooSlow));
        trouble.on_new_format();
        assert_eq!(trouble.problem(now), None);
    }

    #[test]
    fn unsupported_stays_until_the_format_changes() {
        let now = Instant::now();
        let mut trouble = Trouble::default();
        trouble.on_unsupported("level".into(), now);
        for _ in 0..INCIDENTS {
            trouble.on_decoder_behind(now);
        }
        let later = now + CALM * 10;
        assert!(trouble.is_unsupported() && trouble.problem(later).is_some());
    }
}
