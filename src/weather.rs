//! The weather where you are, from Open-Meteo (free, no account). Only the
//! city you type in is sent, never your location, and only once you set
//! one. Asked in a background thread, at most every 30 minutes.
//!
//! The moon's phase needs no network: it is worked out here.

use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use chrono::{Datelike, NaiveDate};
use serde_json::Value;

use crate::lang::tr;

const REFRESH: f32 = 30.0 * 60.0;
/// After a failure, try again sooner.
const RETRY: f32 = 5.0 * 60.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    pub temperature: f32,
    pub code: u8,
    pub humidity: Option<f32>,
    pub wind: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub date: NaiveDate,
    pub min: f32,
    pub max: f32,
    pub code: u8,
    pub rain_chance: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub place: String,
    pub now: Now,
    pub days: Vec<Day>,
    /// Today's sunrise and sunset, `HH:MM` local to the place.
    pub sunrise: Option<String>,
    pub sunset: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// No city set: nothing is asked.
    Off,
    Loading,
    Ready(Weather),
    Failed(String),
}

/// The broad kind of weather, for MIMO's outfit and the little icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

pub struct Service {
    pub state: State,
    city: String,
    rx: Option<Receiver<Result<Weather, String>>>,
    next: f32,
    /// Whether it may use the network (not in tests).
    online: bool,
}

impl Service {
    pub fn new(city: &str, online: bool) -> Service {
        let mut service = Service {
            state: State::Off,
            city: String::new(),
            rx: None,
            next: 0.0,
            online,
        };
        service.set_city(city);
        service
    }

    pub fn city(&self) -> &str {
        &self.city
    }

    pub fn set_city(&mut self, city: &str) {
        self.city = city.trim().to_string();
        self.rx = None;
        self.next = 0.0;
        self.state = if self.city.is_empty() {
            State::Off
        } else {
            State::Loading
        };
    }

    /// Starts a request when one is due, and picks up the answer.
    pub fn update(&mut self, dt: f32) {
        if let Some(rx) = &self.rx
            && let Ok(result) = rx.try_recv()
        {
            self.rx = None;
            match result {
                Ok(weather) => {
                    self.state = State::Ready(weather);
                    self.next = REFRESH;
                }
                Err(error) => {
                    // Keep showing the last weather if there was one.
                    if !matches!(self.state, State::Ready(_)) {
                        self.state = State::Failed(error);
                    }
                    self.next = RETRY;
                }
            }
        }
        if self.city.is_empty() || self.rx.is_some() || !self.online {
            return;
        }
        self.next -= dt;
        if self.next > 0.0 {
            return;
        }
        let (tx, rx) = channel();
        let city = self.city.clone();
        let lang = crate::lang::current().code();
        std::thread::spawn(move || {
            let _ = tx.send(fetch(&city, lang));
        });
        self.rx = Some(rx);
        self.next = REFRESH;
    }

    /// Asks again now (unless a request is on its way or no city is set).
    pub fn refresh(&mut self) {
        if !self.city.is_empty() && self.rx.is_none() {
            self.next = 0.0;
            if !matches!(self.state, State::Ready(_)) {
                self.state = State::Loading;
            }
        }
    }

    pub fn weather(&self) -> Option<&Weather> {
        match &self.state {
            State::Ready(weather) => Some(weather),
            _ => None,
        }
    }
}

fn get(agent: &ureq::Agent, url: &str, query: &[(&str, &str)]) -> Result<Value, String> {
    let mut request = agent.get(url);
    for (key, value) in query {
        request = request.query(*key, *value);
    }
    let text = request
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn fetch(city: &str, lang: &str) -> Result<Weather, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let found = get(
        &agent,
        "https://geocoding-api.open-meteo.com/v1/search",
        &[
            ("name", city),
            ("count", "1"),
            ("language", lang),
            ("format", "json"),
        ],
    )?;
    let (place, lat, lon) = parse_place(&found).ok_or_else(|| format!("“{city}”?"))?;
    let (lat, lon) = (lat.to_string(), lon.to_string());
    let forecast = get(
        &agent,
        "https://api.open-meteo.com/v1/forecast",
        &[
            ("latitude", lat.as_str()),
            ("longitude", lon.as_str()),
            (
                "current",
                "temperature_2m,relative_humidity_2m,weather_code,wind_speed_10m",
            ),
            (
                "daily",
                "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset",
            ),
            ("timezone", "auto"),
            ("forecast_days", "3"),
        ],
    )?;
    parse_forecast(&forecast, place).ok_or_else(|| "?".to_string())
}

fn parse_place(json: &Value) -> Option<(String, f64, f64)> {
    let first = json.get("results")?.get(0)?;
    let name = first.get("name")?.as_str()?;
    let place = match first.get("country").and_then(Value::as_str) {
        Some(country) => format!("{name}, {country}"),
        None => name.to_string(),
    };
    Some((
        place,
        first.get("latitude")?.as_f64()?,
        first.get("longitude")?.as_f64()?,
    ))
}

fn parse_forecast(json: &Value, place: String) -> Option<Weather> {
    let current = json.get("current")?;
    let number = |v: &Value, key: &str| v.get(key).and_then(Value::as_f64).map(|n| n as f32);
    let now = Now {
        temperature: number(current, "temperature_2m")?,
        code: number(current, "weather_code")? as u8,
        humidity: number(current, "relative_humidity_2m"),
        wind: number(current, "wind_speed_10m"),
    };
    let daily = json.get("daily")?;
    let column = |key: &str| daily.get(key).and_then(Value::as_array);
    let dates = column("time")?;
    let mut days = Vec::new();
    for (i, date) in dates.iter().enumerate() {
        let at = |key: &str| {
            column(key)
                .and_then(|c| c.get(i))
                .and_then(Value::as_f64)
                .map(|n| n as f32)
        };
        let Some(date) = date
            .as_str()
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        else {
            continue;
        };
        days.push(Day {
            date,
            min: at("temperature_2m_min")?,
            max: at("temperature_2m_max")?,
            code: at("weather_code")? as u8,
            rain_chance: at("precipitation_probability_max"),
        });
    }
    // "2026-12-10T05:58" → "05:58".
    let hour = |key: &str| {
        column(key)?
            .first()?
            .as_str()?
            .split_once('T')
            .map(|(_, time)| time.to_string())
    };
    Some(Weather {
        place,
        now,
        days,
        sunrise: hour("sunrise"),
        sunset: hour("sunset"),
    })
}

/// The WMO weather code, as a kind of sky.
pub fn sky(code: u8) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        2 | 3 => Sky::Cloudy,
        45 | 48 => Sky::Fog,
        71..=77 | 85 | 86 => Sky::Snow,
        95..=99 => Sky::Storm,
        _ => Sky::Rain,
    }
}

/// The WMO weather code, in words.
pub fn describe(code: u8) -> &'static str {
    match code {
        0 => tr("clear", "despejado"),
        1 => tr("mostly clear", "casi despejado"),
        2 => tr("partly cloudy", "parcialmente nublado"),
        3 => tr("overcast", "nublado"),
        45 | 48 => tr("fog", "niebla"),
        51..=57 => tr("drizzle", "llovizna"),
        61 | 80 => tr("light rain", "lluvia ligera"),
        63 | 81 => tr("rain", "lluvia"),
        65 | 82 => tr("heavy rain", "lluvia fuerte"),
        66 | 67 => tr("freezing rain", "lluvia helada"),
        71..=77 | 85 | 86 => tr("snow", "nieve"),
        95..=99 => tr("thunderstorm", "tormenta"),
        _ => tr("rain", "lluvia"),
    }
}

/// The moon's age as a share of its cycle (0 = new, 0.5 = full).
pub fn moon_age(date: NaiveDate) -> f32 {
    // A known new moon: 2000-01-06, and the synodic month.
    const SYNODIC: f64 = 29.530_588_853;
    let known = NaiveDate::from_ymd_opt(2000, 1, 6).expect("a real date");
    let days = (date - known).num_days() as f64 + 0.5;
    (days / SYNODIC).rem_euclid(1.0) as f32
}

/// The moon's phase in words, and how much of it is lit (0..1).
pub fn moon(date: NaiveDate) -> (&'static str, f32) {
    let age = moon_age(date);
    let lit = (1.0 - (age * std::f32::consts::TAU).cos()) / 2.0;
    let name = match (age * 8.0).round() as u32 % 8 {
        0 => tr("new moon", "luna nueva"),
        1 => tr("waxing crescent", "luna creciente"),
        2 => tr("first quarter", "cuarto creciente"),
        3 => tr("waxing gibbous", "gibosa creciente"),
        4 => tr("full moon", "luna llena"),
        5 => tr("waning gibbous", "gibosa menguante"),
        6 => tr("last quarter", "cuarto menguante"),
        _ => tr("waning crescent", "luna menguante"),
    };
    (name, lit)
}

/// Short weekday name in the language in use.
pub fn weekday(date: NaiveDate) -> &'static str {
    let i = date.weekday().num_days_from_monday() as usize;
    let en = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    let es = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
    tr(en[i], es[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_open_meteo_answers() {
        let geo: Value = serde_json::from_str(
            r#"{"results":[{"name":"Medellín","latitude":6.25,"longitude":-75.56,"country":"Colombia"}]}"#,
        )
        .unwrap();
        assert_eq!(
            parse_place(&geo),
            Some(("Medellín, Colombia".to_string(), 6.25, -75.56))
        );
        assert_eq!(parse_place(&serde_json::json!({})), None);

        let forecast: Value = serde_json::from_str(
            r#"{
              "current": {"temperature_2m": 22.4, "relative_humidity_2m": 70, "weather_code": 2, "wind_speed_10m": 8.1},
              "daily": {
                "time": ["2026-12-10", "2026-12-11"],
                "weather_code": [61, 3],
                "temperature_2m_max": [26.0, 25.0],
                "temperature_2m_min": [16.0, 17.0],
                "precipitation_probability_max": [40, 10],
                "sunrise": ["2026-12-10T05:58", "2026-12-11T05:59"],
                "sunset": ["2026-12-10T17:52", "2026-12-11T17:52"]
              }
            }"#,
        )
        .unwrap();
        let w = parse_forecast(&forecast, "Medellín".into()).unwrap();
        assert_eq!(w.now.code, 2);
        assert_eq!(w.days.len(), 2);
        assert_eq!(w.days[0].rain_chance, Some(40.0));
        assert_eq!(w.sunrise.as_deref(), Some("05:58"));
        assert_eq!(sky(w.days[0].code), Sky::Rain);
    }

    #[test]
    fn the_moon_keeps_its_calendar() {
        // Full moon on 2024-04-23, new moon on 2024-05-08.
        let full = moon_age(NaiveDate::from_ymd_opt(2024, 4, 23).unwrap());
        assert!((full - 0.5).abs() < 0.05, "{full}");
        let new = moon_age(NaiveDate::from_ymd_opt(2024, 5, 8).unwrap());
        assert!(!(0.05..0.95).contains(&new), "{new}");
        let (_, lit) = moon(NaiveDate::from_ymd_opt(2024, 4, 23).unwrap());
        assert!(lit > 0.95);
    }

    #[test]
    fn without_a_city_nothing_is_asked() {
        let mut s = Service::new("  ", false);
        assert_eq!(s.state, State::Off);
        s.update(1.0);
        assert!(s.rx.is_none());
        s.set_city("Bogotá");
        assert_eq!(s.state, State::Loading);
        assert_eq!(s.city(), "Bogotá");
        s.update(1.0);
        assert!(s.rx.is_none(), "offline in tests");
    }

    #[test]
    fn every_code_has_words_and_a_sky() {
        for code in 0..=99u8 {
            assert!(!describe(code).is_empty());
            let _ = sky(code);
        }
    }
}
