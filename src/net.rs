//! A quick internet check, only when you ask for it: how long it takes to
//! reach a few well-known servers (a TCP connection, since ping needs
//! special permissions), to look up a name, and to download a little.
//! Runs in a background thread; nothing is sent about you.

use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(3);
/// The servers whose latency is measured.
pub const TARGETS: [(&str, &str); 3] = [
    ("Cloudflare", "1.1.1.1:443"),
    ("Google", "8.8.8.8:443"),
    ("Quad9", "9.9.9.9:443"),
];
const DOWNLOAD_BYTES: u64 = 10_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// Each target's best of three connection times, in ms (`None`: no
    /// answer).
    pub latency: Vec<(&'static str, Option<f32>)>,
    pub dns: Option<f32>,
    /// Megabits per second.
    pub download: Option<f32>,
}

impl Report {
    /// The best latency of all, if anything answered.
    pub fn best(&self) -> Option<f32> {
        self.latency
            .iter()
            .filter_map(|(_, ms)| *ms)
            .reduce(f32::min)
    }
}

/// What is going on, as the test goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Latency,
    Dns,
    Download,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Idle,
    Running(Step),
    Done(Report),
}

enum Message {
    Step(Step),
    Done(Report),
}

pub struct Check {
    pub state: State,
    rx: Option<Receiver<Message>>,
    /// The previous report, kept while a new one runs.
    pub last: Option<Report>,
}

impl Default for Check {
    fn default() -> Self {
        Check {
            state: State::Idle,
            rx: None,
            last: None,
        }
    }
}

impl Check {
    pub fn running(&self) -> bool {
        matches!(self.state, State::Running(_))
    }

    pub fn start(&mut self) {
        if self.running() {
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(Message::Step(Step::Latency));
            let latency = TARGETS
                .iter()
                .map(|&(name, addr)| (name, best_of_three(addr)))
                .collect();
            let _ = tx.send(Message::Step(Step::Dns));
            let dns = lookup("cloudflare.com:443");
            let _ = tx.send(Message::Step(Step::Download));
            let download = download();
            let _ = tx.send(Message::Done(Report {
                latency,
                dns,
                download,
            }));
        });
        self.rx = Some(rx);
        self.state = State::Running(Step::Latency);
    }

    /// Picks up progress; returns the report when one just finished.
    pub fn update(&mut self) -> Option<Report> {
        let rx = self.rx.as_ref()?;
        let mut finished = None;
        while let Ok(message) = rx.try_recv() {
            match message {
                Message::Step(step) => self.state = State::Running(step),
                Message::Done(report) => finished = Some(report),
            }
        }
        if let Some(report) = &finished {
            self.rx = None;
            self.state = State::Done(report.clone());
            self.last = Some(report.clone());
        }
        finished
    }
}

fn connect_ms(addr: &SocketAddr) -> Option<f32> {
    let start = Instant::now();
    TcpStream::connect_timeout(addr, TIMEOUT).ok()?;
    Some(start.elapsed().as_secs_f32() * 1000.0)
}

fn best_of_three(addr: &str) -> Option<f32> {
    let addr: SocketAddr = addr.parse().ok()?;
    (0..3).filter_map(|_| connect_ms(&addr)).reduce(f32::min)
}

fn lookup(host: &str) -> Option<f32> {
    let start = Instant::now();
    host.to_socket_addrs().ok()?.next()?;
    Some(start.elapsed().as_secs_f32() * 1000.0)
}

/// An HTTPS client with the given overall timeout, for the network check
/// and the weather.
pub fn agent(timeout: Duration) -> ureq::Agent {
    // ring does the TLS crypto. Installing it twice is harmless: the second
    // time just reports that one is already there. (rustls marks it
    // deprecated only for lacking post-quantum key exchange, which a weather
    // forecast can live without.)
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .build()
        .into()
}

fn download() -> Option<f32> {
    let agent = agent(Duration::from_secs(20));
    let url = format!("https://speed.cloudflare.com/__down?bytes={DOWNLOAD_BYTES}");
    let start = Instant::now();
    let mut response = agent.get(&url).call().ok()?;
    let mut reader = response.body_mut().as_reader();
    let bytes = std::io::copy(&mut reader, &mut std::io::sink()).ok()?;
    let seconds = start.elapsed().as_secs_f32();
    (bytes > 0 && seconds > 0.0).then(|| bytes as f32 * 8.0 / seconds / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_latency_ignores_silent_servers() {
        let report = Report {
            latency: vec![("a", Some(40.0)), ("b", None), ("c", Some(12.5))],
            dns: None,
            download: None,
        };
        assert_eq!(report.best(), Some(12.5));
        let silent = Report {
            latency: vec![("a", None)],
            ..report
        };
        assert_eq!(silent.best(), None);
    }

    #[test]
    fn a_closed_local_port_fails_fast_without_panicking() {
        // Nothing listens on port 9 of this machine, as a rule.
        let ms = connect_ms(&"127.0.0.1:9".parse().unwrap());
        assert!(ms.is_none() || ms.unwrap() < 3000.0);
        assert_eq!(best_of_three("not an address"), None);
    }

    #[test]
    fn idle_until_started() {
        let mut check = Check::default();
        assert_eq!(check.update(), None);
        assert_eq!(check.state, State::Idle);
    }
}
