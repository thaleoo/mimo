//! The games' history: best score, the day it was set, and plays, per game.
//! A plain text file next to the focus days, one line per game:
//! `pong 7 2026-12-11 23`. Easy to read, edit or delete.

use std::path::PathBuf;

use chrono::NaiveDate;

use crate::activities::{Hall, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    pub best: u32,
    /// The day the best score was set.
    pub date: NaiveDate,
    pub plays: u32,
}

#[derive(Debug, Default)]
pub struct Records {
    /// In file order: known games first, then lines for games this version
    /// doesn't know, kept as they were.
    entries: Vec<(String, Record)>,
    pub(crate) path: Option<PathBuf>,
}

impl Records {
    pub fn parse(text: &str) -> Records {
        let mut entries: Vec<(String, Record)> = Vec::new();
        for line in text.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let [key, best, date, plays] = fields[..] else {
                continue;
            };
            let (Ok(best), Ok(date), Ok(plays)) = (
                best.parse(),
                NaiveDate::parse_from_str(date, "%Y-%m-%d"),
                plays.parse(),
            ) else {
                continue;
            };
            if entries.iter().all(|(k, _)| k != key) {
                entries.push((key.to_string(), Record { best, date, plays }));
            }
        }
        let mut records = Records {
            entries,
            path: None,
        };
        records.sort();
        records
    }

    /// Known games in hall order, unknown keys after, in their old order.
    fn sort(&mut self) {
        let rank = |key: &str| {
            Hall::Games
                .kinds()
                .iter()
                .position(|k| k.key() == key)
                .unwrap_or(usize::MAX)
        };
        self.entries.sort_by_key(|(key, _)| rank(key));
    }

    pub fn to_text(&self) -> String {
        self.entries
            .iter()
            .map(|(key, r)| {
                format!(
                    "{key} {} {} {}\n",
                    r.best,
                    r.date.format("%Y-%m-%d"),
                    r.plays
                )
            })
            .collect()
    }

    fn path() -> Option<PathBuf> {
        Some(crate::paths::data()?.join("records"))
    }

    /// The history on disk; empty if there is none or it can't be read.
    #[cfg(not(test))]
    pub fn load() -> Records {
        let path = Records::path();
        let text = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        let mut records = Records::parse(text.as_deref().unwrap_or(""));
        records.path = path;
        records
    }

    /// Tests never touch the real history.
    #[cfg(test)]
    pub fn load() -> Records {
        let _ = Records::path;
        Records::default()
    }

    pub fn get(&self, kind: Kind) -> Option<&Record> {
        self.entries
            .iter()
            .find(|(key, _)| key == kind.key())
            .map(|(_, r)| r)
    }

    /// Counts a play. Returns whether `score` is a new best.
    pub fn add(&mut self, kind: Kind, score: u32, today: NaiveDate) -> bool {
        let key = kind.key();
        match self.entries.iter_mut().find(|(k, _)| k == key) {
            Some((_, r)) => {
                r.plays += 1;
                if score > r.best {
                    r.best = score;
                    r.date = today;
                    return true;
                }
                false
            }
            None => {
                let record = Record {
                    best: score,
                    date: today,
                    plays: 1,
                };
                self.entries.push((key.to_string(), record));
                self.sort();
                score > 0
            }
        }
    }

    /// Writes the history. Errors are ignored: MIMO carries on with what it
    /// has in memory.
    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, self.to_text());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activities::Kind;
    use chrono::NaiveDate;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 11).unwrap()
    }

    #[test]
    fn reads_what_it_writes() {
        let text = "simon 12 2026-11-02 4\npong 7 2026-12-11 23\n";
        assert_eq!(Records::parse(text).to_text(), text);
    }

    #[test]
    fn ignores_broken_lines() {
        let r = Records::parse("pong x 2026-12-11 3\nnada\nmole 5 2026-12-01 2\n");
        assert!(r.get(Kind::Pong).is_none());
        assert_eq!(r.get(Kind::Mole).unwrap().best, 5);
    }

    #[test]
    fn a_play_counts_and_a_better_score_is_a_record() {
        let mut r = Records::parse("");
        assert!(r.add(Kind::Pong, 3, day()));
        assert!(!r.add(Kind::Pong, 2, day()));
        assert!(r.add(Kind::Pong, 5, day()));
        let rec = r.get(Kind::Pong).unwrap();
        assert_eq!((rec.best, rec.plays), (5, 3));
    }

    #[test]
    fn a_score_of_zero_counts_but_is_no_record() {
        let mut r = Records::parse("");
        assert!(!r.add(Kind::Catch, 0, day()));
        assert_eq!(r.get(Kind::Catch).unwrap().plays, 1);
    }

    #[test]
    fn keeps_lines_for_games_it_does_not_know() {
        let text = "pong 7 2026-12-11 23\ntetrix 3 2026-01-01 1\n";
        assert_eq!(Records::parse(text).to_text(), text);
    }

    #[test]
    fn saving_without_a_path_or_to_a_bad_path_does_not_panic() {
        Records::parse("").save();
        let mut r = Records::parse("pong 1 2026-12-11 1\n");
        r.path = Some("/nonexistent/dir/records".into());
        r.save();
    }

    #[test]
    fn games_have_stable_keys() {
        let keys: Vec<&str> = crate::activities::Hall::Games
            .kinds()
            .iter()
            .map(|k| k.key())
            .collect();
        assert_eq!(
            keys,
            [
                "simon", "shells", "mole", "runner", "breakout", "catch", "pong"
            ]
        );
    }
}
