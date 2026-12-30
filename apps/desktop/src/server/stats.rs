//! The statistics page: one chart per question, one bar per day.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use mumina_protocol::{DayUsage, Statistics, StorageShare};

use super::amount::{self, show};
use super::text::{count, fact};
use crate::{DayBar, DayChart, FactRow};

pub const PERIODS: [(&str, u16); 3] = [("7 days", 7), ("30 days", 30), ("90 days", 90)];

/// Minutes from UTC, for days that begin at our midnight.
pub fn utc_offset_mins() -> i32 {
    TimeZone::system().to_offset(Timestamp::now()).seconds() / 60
}

/// The end of the scale: 1, 2 or 5 of something, and not less than the largest day.
fn round_up(most: f64, base: f64) -> f64 {
    let mut unit = 1.0;
    while most > unit * base {
        unit *= base;
    }
    let mut step = unit;
    loop {
        for n in [1.0, 2.0, 5.0] {
            if step * n >= most {
                return step * n;
            }
        }
        step *= 10.0;
    }
}

fn hours(minutes: u64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, _) if h >= 10 => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Every how many days one is named below the chart.
fn label_every(days: usize) -> usize {
    match days {
        0..=7 => 1,
        8..=31 => 7,
        _ => 14,
    }
}

struct Plan<'a> {
    title: &'a str,
    summary: String,
    legend: (&'a str, &'a str),
    top: f64,
    top_text: String,
}

fn chart(
    plan: Plan<'_>,
    days: &[DayUsage],
    value: impl Fn(&DayUsage) -> (f64, f64),
    tip: impl Fn(&DayUsage) -> String,
) -> DayChart {
    let every = label_every(days.len());
    let bars: Vec<DayBar> = days
        .iter()
        .enumerate()
        .map(|(i, day)| {
            // A few hours in, so that a change of the clocks does not name the day before.
            let at = i64::try_from(day.start_ms).unwrap_or(0) + 4 * 3_600_000;
            let date = Timestamp::from_millisecond(at)
                .unwrap_or_default()
                .to_zoned_datetime(TimeZone::system());
            let (a, b) = value(day);
            // Counted from today, so that the last day always has its name.
            let label = if (days.len() - 1 - i).is_multiple_of(every) {
                let form = if every == 1 { "%a" } else { "%-d %b" };
                date.strftime(form).to_string()
            } else {
                String::new()
            };
            DayBar {
                a: (a / plan.top) as f32,
                b: (b / plan.top) as f32,
                label: label.into(),
                tip: format!("{}: {}", date.strftime("%a %-d %b"), tip(day)).into(),
            }
        })
        .collect();
    DayChart {
        title: plan.title.into(),
        summary: plan.summary.into(),
        top: plan.top_text.into(),
        legend_a: plan.legend.0.into(),
        legend_b: plan.legend.1.into(),
        days: slint::ModelRc::new(slint::VecModel::from(bars)),
    }
}

/// `most` and what to write at it.
fn counted(most: u64) -> (f64, String) {
    if most == 0 {
        return (1.0, String::new());
    }
    let top = round_up(most as f64, 10.0);
    (top, format!("{top}"))
}

fn traffic(days: &[DayUsage]) -> DayChart {
    let (sent, received) = days.iter().fold((0u64, 0u64), |(s, r), d| {
        (s.saturating_add(d.bytes_out), r.saturating_add(d.bytes_in))
    });
    let most = days
        .iter()
        .map(|d| d.bytes_out.saturating_add(d.bytes_in))
        .max()
        .unwrap_or(0);
    let top = round_up(most.max(amount::KB) as f64, 1024.0);
    chart(
        Plan {
            title: "Traffic",
            summary: format!("{} sent, {} received", show(sent), show(received)),
            legend: ("Sent", "Received"),
            top,
            top_text: if most == 0 {
                String::new()
            } else {
                show(top as u64)
            },
        },
        days,
        |d| (d.bytes_out as f64, d.bytes_in as f64),
        |d| format!("{} sent, {} received", show(d.bytes_out), show(d.bytes_in)),
    )
}

fn people(days: &[DayUsage]) -> DayChart {
    let most = days.iter().map(|d| d.peak_people).max().unwrap_or(0);
    let (top, top_text) = counted(most.into());
    chart(
        Plan {
            title: "Most People at Once",
            summary: format!("{most} at most"),
            legend: ("", ""),
            top,
            top_text,
        },
        days,
        |d| (f64::from(d.peak_people), 0.0),
        |d| count(d.peak_people.into(), "person", "people"),
    )
}

fn voice(days: &[DayUsage]) -> DayChart {
    let total: u64 = days.iter().map(|d| u64::from(d.voice_minutes)).sum();
    let most = days.iter().map(|d| d.voice_minutes).max().unwrap_or(0);
    let (top, top_text) = if most <= 60 {
        let top = if most <= 30 { 30.0 } else { 60.0 };
        (top, hours(top as u64))
    } else {
        let h = round_up(f64::from(most) / 60.0, 10.0);
        (h * 60.0, format!("{h} h"))
    };
    chart(
        Plan {
            title: "Time in Voice",
            summary: format!("{} of everyone together", hours(total)),
            legend: ("", ""),
            top,
            top_text: if most == 0 { String::new() } else { top_text },
        },
        days,
        |d| (f64::from(d.voice_minutes), 0.0),
        |d| hours(d.voice_minutes.into()),
    )
}

fn messages(days: &[DayUsage]) -> DayChart {
    let total: u64 = days.iter().map(|d| u64::from(d.messages)).sum();
    let most = days.iter().map(|d| d.messages).max().unwrap_or(0);
    let (top, top_text) = counted(most.into());
    chart(
        Plan {
            title: "Messages",
            summary: count(total, "message", "messages"),
            legend: ("", ""),
            top,
            top_text,
        },
        days,
        |d| (f64::from(d.messages), 0.0),
        |d| count(d.messages.into(), "message", "messages"),
    )
}

pub fn charts(s: &Statistics) -> Vec<DayChart> {
    vec![
        people(&s.days),
        voice(&s.days),
        messages(&s.days),
        traffic(&s.days),
    ]
}

/// Bars against the largest one.
pub fn shares(rows: &[StorageShare]) -> Vec<FactRow> {
    let most = rows.iter().map(|r| r.bytes).max().unwrap_or(0).max(1);
    rows.iter()
        .map(|r| FactRow {
            level: (r.bytes as f64 / most as f64) as f32,
            ..fact(
                &r.name,
                format!(
                    "{} · {}",
                    show(r.bytes),
                    count(r.files.into(), "file", "files")
                ),
                "",
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::Model;

    #[test]
    fn scales_end_at_round_numbers() {
        assert_eq!(round_up(3.0, 10.0), 5.0);
        assert_eq!(round_up(10.0, 10.0), 10.0);
        assert_eq!(round_up(130.0, 10.0), 200.0);
        let gb = amount::GB as f64;
        assert_eq!(round_up(1.2 * gb, 1024.0), 2.0 * gb);
        assert_eq!(round_up(70.0 * gb, 1024.0), 100.0 * gb);
        assert_eq!(round_up(900.0 * gb, 1024.0), 1000.0 * gb);
    }

    #[test]
    fn every_day_has_a_bar_and_today_has_a_name() {
        let day = 86_400_000;
        let days: Vec<DayUsage> = (0..30)
            .map(|i| DayUsage {
                start_ms: 1_800_000_000_000 + i * day,
                bytes_out: i * amount::MB,
                bytes_in: amount::MB,
                messages: 7,
                voice_minutes: 90,
                peak_people: 3,
            })
            .collect();
        let all = charts(&Statistics {
            days,
            ..Statistics::default()
        });
        assert_eq!(all.len(), 4);
        for chart in &all {
            assert_eq!(chart.days.row_count(), 30);
            assert!(!chart.days.row_data(29).unwrap().label.is_empty());
            for bar in chart.days.iter() {
                assert!(bar.a + bar.b <= 1.0 && !bar.tip.is_empty());
            }
        }
        assert_eq!(all[0].top, "5");
        assert_eq!(all[1].top, "2 h");
        assert_eq!(all[1].summary, "45 h of everyone together");
        assert_eq!(all[3].top, "50 MB");
    }

    #[test]
    fn a_new_server_has_empty_charts() {
        for chart in charts(&Statistics {
            days: vec![DayUsage::default(); 7],
            ..Statistics::default()
        }) {
            assert_eq!(chart.top, "");
            assert!(chart.days.iter().all(|d| d.a == 0.0 && d.b == 0.0));
        }
        assert!(charts(&Statistics::default())[0].days.row_count() == 0);
    }

    #[test]
    fn shares_are_drawn_against_the_largest() {
        let row = |name: &str, bytes, files| StorageShare {
            name: name.into(),
            bytes,
            files,
        };
        let rows = shares(&[row("Terry", 4 * amount::GB, 12), row("Anna", amount::GB, 1)]);
        assert_eq!((rows[0].level, rows[1].level), (1.0, 0.25));
        assert_eq!(rows[1].value, "1 GB · 1 file");
    }
}
