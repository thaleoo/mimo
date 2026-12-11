//! The repository you opened MIMO in: branch, changes, the last commit and
//! your commits this week, read with `git` on this machine (nothing is
//! fetched or sent). Asked in a background thread while the tab is open.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};

use chrono::{Local, NaiveDate};

/// How often to look again while the tab is open.
const EVERY: f32 = 20.0;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicts: usize,
}

impl Changes {
    pub fn total(&self) -> usize {
        self.staged + self.unstaged + self.untracked + self.conflicts
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub subject: String,
    /// Unix seconds.
    pub time: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    pub branch: String,
    /// Ahead and behind its upstream, and the upstream's name.
    pub upstream: Option<(String, u32, u32)>,
    pub changes: Changes,
    /// Lines added and removed, not yet committed.
    pub lines: (u32, u32),
    pub last: Option<Commit>,
    /// Your commits on each of the last seven days, oldest first.
    pub week: Vec<(NaiveDate, u32)>,
    pub stashes: usize,
}

impl Repo {
    pub fn today(&self) -> u32 {
        self.week.last().map_or(0, |d| d.1)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Not looked yet.
    Unknown,
    /// Not inside a repository (or no git).
    None,
    Ready(Box<Repo>),
}

pub struct Watch {
    pub state: State,
    dir: PathBuf,
    rx: Option<Receiver<State>>,
    next: f32,
}

impl Watch {
    pub fn new(dir: PathBuf) -> Watch {
        Watch {
            state: State::Unknown,
            dir,
            rx: None,
            next: 0.0,
        }
    }

    /// Looks again soon.
    pub fn refresh(&mut self) {
        self.next = 0.0;
    }

    /// While `open`, asks git every so often and picks up the answer.
    pub fn update(&mut self, dt: f32, open: bool) {
        if let Some(rx) = &self.rx
            && let Ok(state) = rx.try_recv()
        {
            self.state = state;
            self.rx = None;
        }
        self.next -= dt;
        if !open || self.rx.is_some() || self.next > 0.0 {
            return;
        }
        self.next = EVERY;
        let (tx, rx) = channel();
        let dir = self.dir.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read(&dir));
        });
        self.rx = Some(rx);
    }
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        // Never take the index lock out from under you.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn read(dir: &Path) -> State {
    let Some(top) = git(dir, &["rev-parse", "--show-toplevel"]) else {
        return State::None;
    };
    let top = PathBuf::from(top.trim());
    let name = top
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let branch = git(&top, &["rev-parse", "--abbrev-ref", "HEAD"])
        .map(|b| b.trim().to_string())
        .unwrap_or_default();
    let upstream = git(&top, &["rev-parse", "--abbrev-ref", "@{upstream}"]).and_then(|up| {
        let counts = git(
            &top,
            &["rev-list", "--left-right", "--count", "@{upstream}...HEAD"],
        )?;
        let (behind, ahead) = ahead_behind(&counts)?;
        Some((up.trim().to_string(), ahead, behind))
    });
    let changes = git(&top, &["status", "--porcelain=v1"])
        .map(|s| parse_status(&s))
        .unwrap_or_default();
    let lines = git(&top, &["diff", "--numstat", "HEAD"])
        .map(|s| parse_numstat(&s))
        .unwrap_or_default();
    let last = git(&top, &["log", "-1", "--format=%h%x1f%s%x1f%ct"]).and_then(|s| parse_commit(&s));
    let email = git(&top, &["config", "user.email"]).map(|e| e.trim().to_string());
    let mut args = vec!["log", "--since=7.days", "--format=%cs"];
    let author;
    if let Some(email) = &email {
        author = format!("--author={email}");
        args.push(&author);
    }
    let today = Local::now().date_naive();
    let week = week(&git(&top, &args).unwrap_or_default(), today);
    let stashes = git(&top, &["stash", "list"]).map_or(0, |s| s.lines().count());
    State::Ready(Box::new(Repo {
        name,
        branch,
        upstream,
        changes,
        lines,
        last,
        week,
        stashes,
    }))
}

/// `git rev-list --left-right --count up...HEAD`: behind, then ahead.
fn ahead_behind(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.split_whitespace().map(|n| n.parse::<u32>().ok());
    Some((parts.next()??, parts.next()??))
}

fn parse_status(text: &str) -> Changes {
    let mut c = Changes::default();
    for line in text.lines() {
        let mut chars = line.chars();
        let (Some(x), Some(y)) = (chars.next(), chars.next()) else {
            continue;
        };
        match (x, y) {
            ('?', '?') => c.untracked += 1,
            ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D') => c.conflicts += 1,
            _ => {
                if x != ' ' {
                    c.staged += 1;
                }
                if y != ' ' {
                    c.unstaged += 1;
                }
            }
        }
    }
    c
}

fn parse_numstat(text: &str) -> (u32, u32) {
    text.lines().fold((0, 0), |(add, del), line| {
        let mut parts = line.split_whitespace();
        // Binary files show `-`: they count as nothing.
        let a = parts
            .next()
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(0);
        let d = parts
            .next()
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(0);
        (add + a, del + d)
    })
}

fn parse_commit(text: &str) -> Option<Commit> {
    let mut parts = text.trim_end().splitn(3, '\u{1f}');
    Some(Commit {
        hash: parts.next()?.to_string(),
        subject: parts.next()?.to_string(),
        time: parts.next()?.parse().ok()?,
    })
}

/// Commit dates (`YYYY-MM-DD`, one per line) as counts for the last seven
/// days, oldest first.
fn week(text: &str, today: NaiveDate) -> Vec<(NaiveDate, u32)> {
    let mut days: Vec<(NaiveDate, u32)> = (0..7)
        .rev()
        .map(|back| (today - chrono::Duration::days(back), 0))
        .collect();
    for date in text
        .lines()
        .filter_map(|l| NaiveDate::parse_from_str(l.trim(), "%Y-%m-%d").ok())
    {
        if let Some(day) = days.iter_mut().find(|(d, _)| *d == date) {
            day.1 += 1;
        }
    }
    days
}

/// How long ago, shortly: `5m`, `3h`, `2d`.
pub fn ago(seconds: i64) -> String {
    let s = seconds.max(0);
    match s {
        0..3600 => format!("{}m", s / 60),
        3600..86400 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_git_says() {
        let status = " M src/app.rs\nM  README.md\nMM Cargo.toml\n?? notes.txt\nUU merge.rs\n";
        assert_eq!(
            parse_status(status),
            Changes {
                staged: 2,
                unstaged: 2,
                untracked: 1,
                conflicts: 1
            }
        );
        assert_eq!(
            parse_numstat("10\t2\ta.rs\n-\t-\timg.png\n3\t0\tb.rs\n"),
            (13, 2)
        );
        assert_eq!(ahead_behind("1\t4\n"), Some((1, 4)));
        assert_eq!(
            parse_commit("e7fee39\u{1f}Sala: nuevo diseño\u{1f}1765400000\n"),
            Some(Commit {
                hash: "e7fee39".into(),
                subject: "Sala: nuevo diseño".into(),
                time: 1765400000
            })
        );
        let today = NaiveDate::from_ymd_opt(2026, 12, 10).unwrap();
        let w = week("2026-12-10\n2026-12-10\n2026-12-08\n2026-11-01\n", today);
        assert_eq!(w.len(), 7);
        assert_eq!(w[6], (today, 2));
        assert_eq!(w[4].1, 1);
        assert_eq!(ago(90), "1m");
        assert_eq!(ago(3 * 3600 + 5), "3h");
    }

    #[test]
    fn outside_a_repository_says_so() {
        let dir = std::env::temp_dir();
        // The temp folder is not a repository on any sane machine.
        if git(&dir, &["rev-parse", "--show-toplevel"]).is_none() {
            assert_eq!(read(&dir), State::None);
        }
    }

    #[test]
    fn this_repository_reads() {
        let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        if let State::Ready(repo) = read(&here) {
            assert!(!repo.branch.is_empty());
            assert_eq!(repo.week.len(), 7);
        }
    }
}
