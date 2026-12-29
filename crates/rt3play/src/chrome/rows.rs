//! The rows of the lists of trains and stations as the original has them (#693,
//! `docs/evidence/original-lists-v1.md`): a train is drawn from its side, its locomotive and
//! each car by its cargo, with coins for what it brings, a gauge for its speed and under all a
//! line that grows from the right as it comes nearer to its stop. The pointer has something to
//! say on each part.

use engine::session::Priority;
use raster2d::Frame;

use super::lists::{signed, ABOARD, CALLS, EXPRESS, FREIGHT, PROFIT, SPEED, TRAIN, TRIP, WAITS};
use super::paint::{self, Look, INK, MUTED, NOTE, PAID, REFUSED};
use super::{Chrome, Control, Placed, Rect};
use crate::host::money;
use crate::railway::{CarView, StationView, TrainView};
use crate::skin::Face;
use crate::text;

const TRAIN_ICONS: &str = "TrainIcons.imb";
/// The picture of each priority's button, from the one that stops a train to the high one.
const PRIORITIES: [usize; 4] = [20, 22, 24, 26];
const GAUGE: usize = 14;
const COIN: usize = 16;
const STATION_ICONS: &str = "StationIcons.imb";
/// Six kinds of station in each size, the largest first; the first kind is the one this game
/// builds.
const STATION_KINDS: usize = 6;
/// The column of its name.
const STATION: usize = 0;

/// One coin stands for so many dollars, as counted in the original; and for more where the
/// richest train of the list would have more coins than these, so that they still tell one
/// train from another. That is ours.
const COIN_WORTH: f64 = 10_000.0;
const MOST_COINS: f64 = 10.0;
/// Declared: the gauge's needle lies flat at the right at this speed, in miles an hour, or at
/// the most the locomotive makes, if that is more. In the original it stood a fifth of the way
/// round at 14.
const GAUGE_ENDS: f64 = 60.0;
/// Declared, by the colours seen at 0 to 14 miles an hour: red for one that stands, yellow at
/// this speed and green at twice that.
const YELLOW: f64 = 14.0;

/// What of a train's row the pointer is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Place,
    Engine,
    Car(usize),
    Coins,
    Trip,
    Profit,
    Gauge,
    Way,
}

impl Chrome {
    /// Where the train of a row is drawn, vehicle by vehicle: none without the installation's
    /// pictures. A train that is too long for its row ends where the gauge begins.
    fn vehicles(&self, train: &TrainView, r: Rect) -> Vec<(Part, (&str, usize), Rect)> {
        let look = &train.look;
        let Some(engine) = self.skin.engine_side(&look.locomotive) else {
            return Vec::new();
        };
        let cars = look.cars.iter().enumerate().filter_map(|(nth, car)| {
            let side = self.skin.car_side(&car.cargo, look.year)?;
            Some((Part::Car(nth), side))
        });
        let mut x = r.x + self.art(12.0) + self.before(train);
        let end = self.of_train(r)[TRAIN].right() - self.art(8.0);
        let mut placed = Vec::new();
        for (part, (bag, place)) in std::iter::once((Part::Engine, engine)).chain(cars) {
            let Some((w, h)) = self.skin.size(&self.board, bag, place) else {
                continue;
            };
            if x + w > end {
                break;
            }
            let y = r.bottom() - self.art(6.0) - h;
            placed.push((part, (bag, place), Rect { x, y, w, h }));
            x += w;
        }
        placed
    }

    /// How much room the priority's button takes before the words of a train's row.
    fn before(&self, train: &TrainView) -> i64 {
        train.look.priority.map_or(0, |_| self.art(40.0))
    }

    /// The button for a train's priority, at the left over both lines of its row; none in a
    /// game where all go alike.
    pub(super) fn priority_button(&self, id: usize, r: Rect) -> Option<Placed> {
        let trains = &self.railway.trains;
        let priority = trains.iter().find(|train| train.id == id)?.look.priority?;
        let picture = PRIORITIES[priority as usize];
        let size = self.skin.size(&self.board, TRAIN_ICONS, picture);
        let (w, h) = size.unwrap_or((self.art(24.0), self.art(24.0)));
        Some(Placed {
            control: Control::Priority(id),
            rect: Rect {
                x: r.x + self.art(6.0),
                y: r.y + self.art(4.0),
                w,
                h,
            },
            label: String::new(),
        })
    }

    pub(super) fn draw_priority(&self, frame: &mut Frame, id: usize, r: Rect, look: Look) {
        let trains = &self.railway.trains;
        let train = trains.iter().find(|train| train.id == id);
        let Some(priority) = train.and_then(|train| train.look.priority) else {
            return;
        };
        let picture = (TRAIN_ICONS, PRIORITIES[priority as usize]);
        let shown = (self.skin).image(frame, &self.board, picture, (r.x, r.y), None);
        if !shown {
            // Without the installation's pictures a letter says it.
            let word = ["X", "L", "N", "H"][priority as usize];
            self.centred(frame, Face::Body, word, r, INK);
        }
        if look.hovered {
            paint::edge(frame, r, NOTE);
        }
    }

    /// What the help strip says of it, after the original (`RT3.lng` 2848 to 2851).
    pub(super) fn priority_told(&self, id: usize) -> Option<(String, String)> {
        let train = self.railway.trains.iter().find(|one| one.id == id)?;
        let priority = train.look.priority?;
        let (is, does) = match priority {
            Priority::Stopped => (
                "You have stopped this train.",
                "It stands until you click here, and is in nobody's way.",
            ),
            Priority::Low => (
                "This train's priority is low.",
                "It lets all others go first, but low ones with a less valuable load.",
            ),
            Priority::Normal => (
                "This train's priority is normal.",
                "It lets high ones go first, and normal ones with a more valuable load.",
            ),
            Priority::High => (
                "This train's priority is high.",
                "It lets only high ones go first that have a more valuable load.",
            ),
        };
        let next = match priority.next() {
            Priority::Stopped => "stop it",
            Priority::Low => "let it go on, with a low one",
            Priority::Normal => "give it a normal one",
            Priority::High => "give it a high one",
        };
        Some((is.to_string(), format!("{does} Click to {next}.")))
    }

    /// The gauge stands at the end of its column, over the figure.
    fn gauge(&self, r: Rect) -> Rect {
        let size = self.skin.size(&self.board, TRAIN_ICONS, GAUGE);
        let (w, h) = size.unwrap_or((0, 0));
        let line = self.skin.line(&self.board, Face::Body);
        Rect {
            x: self.of_train(r)[SPEED].right() - w,
            y: r.y + self.art(5.0) + (line - h) / 2,
            w,
            h,
        }
    }

    /// Where the coins of a train lie: as many as its load will bring, the last one in part,
    /// and no more than have room.
    fn coins(&self, train: &TrainView, r: Rect) -> Option<(Rect, i64)> {
        let worth = aboard(train);
        let (w, h) = self.skin.size(&self.board, TRAIN_ICONS, COIN)?;
        let step = self.art(8.0).max(2);
        let all = self.railway.trains.iter().map(aboard);
        let coin = (all.fold(0.0, f64::max) / MOST_COINS).max(COIN_WORTH);
        let wide = (worth.max(0.0) / coin * step as f64).round() as i64;
        let column = self.of_train(r)[ABOARD];
        let wide = wide.min(column.w * 9 / 10);
        let line = self.skin.line(&self.board, Face::Body);
        (wide > 0).then_some((
            Rect {
                x: column.right() - wide,
                y: r.bottom() - self.art(7.0) - (line + h) / 2,
                w: wide.max(w / 2),
                h,
            },
            step,
        ))
    }

    /// The first line of a train's row.
    fn train_words(&self, train: &TrainView) -> String {
        let look = &train.look;
        // The original has the number and a bracket; a name would look odd before one.
        let name = match &look.name {
            Some(name) => format!("{name}:"),
            None => format!("{})", train.id),
        };
        match &look.doing {
            Some(doing) => format!("{name} {} ({doing})", look.place),
            None => format!("{name} {}", look.place),
        }
    }

    /// One train of the list: the original's row, with its figures in columns, which the
    /// original has in its ledger alone.
    pub(super) fn draw_train_row(&self, frame: &mut Frame, id: usize, r: Rect, look: Look) {
        let trains = &self.railway.trains;
        let Some(train) = trains.iter().find(|train| train.id == id) else {
            return;
        };
        self.draw_ground(frame, r, look);
        let columns = self.of_train(r);
        let line = self.skin.line(&self.board, Face::Body);
        let first = Rect {
            x: columns[TRAIN].x + self.before(train),
            y: r.y + self.art(3.0),
            w: columns[TRAIN].w - self.before(train) - self.art(8.0),
            h: line,
        };
        self.cell(frame, first, (0, 1), &self.train_words(train), (INK, false));
        let vehicles = self.vehicles(train, r);
        if vehicles.is_empty() {
            // Without the installation's pictures the load is told in words.
            let second = Rect {
                y: first.bottom(),
                ..first
            };
            let load = crate::host::capital(&train.load);
            self.cell(frame, second, (0, 1), &load, (MUTED, false));
        }
        for (_, picture, at) in vehicles {
            self.skin
                .image(frame, &self.board, picture, (at.x, at.y), None);
        }
        let worth = aboard(train);
        if train.look.cars.iter().any(|car| car.loads > 0.0) {
            let over = Rect {
                h: line,
                y: first.y,
                ..columns[ABOARD]
            };
            self.cell(frame, over, (0, 1), &money(worth), (INK, true));
        }
        let trip = train.facts.paid.map(|paid| (money(paid), INK));
        let profit = train.facts.profit.map(|profit| {
            let ink = if profit < 0.0 { REFUSED } else { PAID };
            (signed(profit), ink)
        });
        for (column, told) in [(TRIP, trip), (PROFIT, profit)] {
            if let Some((words, ink)) = told {
                self.cell(frame, columns[column], (0, 1), &words, (ink, true));
            }
        }
        if let Some((at, step)) = self.coins(train, r) {
            let mut x = at.right() - step;
            while x > at.x - step {
                self.skin.image(
                    frame,
                    &self.board,
                    (TRAIN_ICONS, COIN),
                    (x.max(at.x), at.y),
                    None,
                );
                x -= step;
            }
        }
        if let Some([speed, top]) = train.look.speed {
            let gauge = self.gauge(r);
            let shown = (self.skin).image(
                frame,
                &self.board,
                (TRAIN_ICONS, GAUGE),
                (gauge.x, gauge.y),
                None,
            );
            if shown {
                let share = (speed / top.max(GAUGE_ENDS)).clamp(0.0, 1.0);
                needle(frame, gauge, share);
            }
            let under = Rect {
                y: r.bottom() - self.art(7.0) - line,
                h: line,
                ..columns[SPEED]
            };
            let words = format!("{speed:.0} mph");
            self.cell(frame, under, (0, 1), &words, (MUTED, true));
        }
        if let Some(way) = train.look.way {
            let speed = train.look.speed.map_or(0.0, |[speed, _]| speed);
            let wide = (r.w as f64 * way).round() as i64;
            let thick = self.art(2.0).max(1);
            text::rect(
                frame,
                r.right() - wide,
                r.bottom() - thick,
                wide,
                thick,
                line_colour(speed),
            );
        }
    }

    /// What the help strip says of the part of a train's row that the pointer is on.
    pub(super) fn train_told(&self, id: usize) -> Option<(String, String)> {
        const HERE: &str = "Click to look at this train.";
        let train = self.railway.trains.iter().find(|one| one.id == id)?;
        let r = self.rect_of(super::Control::Train(id))?;
        let (x, y) = self.previous.position?;
        let (x, y) = (f64::from(x), f64::from(y));
        let vehicles = self.vehicles(train, r).into_iter();
        let mut parts: Vec<(Part, Rect)> = vehicles.map(|(part, _, at)| (part, at)).collect();
        if train.look.way.is_some() {
            // Under all the rest.
            let foot = self.art(6.0).max(3);
            let line = Rect {
                y: r.bottom() - foot,
                h: foot,
                ..r
            };
            parts.insert(0, (Part::Way, line));
        }
        let columns = self.of_train(r);
        for (part, column) in [
            (Part::Coins, ABOARD),
            (Part::Trip, TRIP),
            (Part::Profit, PROFIT),
            (Part::Gauge, SPEED),
        ] {
            parts.push((part, columns[column]));
        }
        let words = self.train_words(train);
        let line = self.skin.line(&self.board, Face::Body);
        let place = Rect {
            w: self.skin.width(&self.board, Face::Body, &words)
                + self.art(12.0)
                + self.before(train),
            h: line,
            ..r
        };
        parts.push((Part::Place, place));
        let on = parts.into_iter().find(|(_, at)| at.contains(x, y));
        let look = &train.look;
        let told = match on.map(|(part, _)| part) {
            Some(Part::Engine) => {
                let top = look.speed.map_or(String::new(), |[_, top]| {
                    format!(", top speed {top:.0} miles an hour")
                });
                let age = match look.age {
                    Some(1) => ", 1 year old".to_string(),
                    Some(age) => format!(", {age} years old"),
                    None => String::new(),
                };
                (format!("{}{top}{age}", look.title), HERE.to_string())
            }
            Some(Part::Car(nth)) => {
                let CarView {
                    cargo,
                    loads,
                    worth,
                } = look.cars.get(nth)?;
                let full = (loads * 100.0).round().min(100.0);
                let words = format!(
                    "This car is {full:.0}% full. It will bring {}.",
                    money(*worth)
                );
                (cargo.clone(), words)
            }
            Some(Part::Coins) => {
                let worth = aboard(train);
                (format!("Its load will bring {}", money(worth)), HERE.into())
            }
            Some(Part::Way) => {
                let gone = look.way? * 100.0;
                let to = format!("{gone:.0}% of the way to {} is behind it", look.place);
                let words = "The line grows as it goes: red while it stands or is slow, green when it is fast.";
                (to, words.to_string())
            }
            Some(Part::Trip) => {
                let trip = match train.facts.paid {
                    Some(paid) => format!("Its last trip was paid {}", money(paid)),
                    None => "It has not been paid for a trip yet".to_string(),
                };
                (trip, HERE.to_string())
            }
            Some(Part::Profit) if train.facts.profit.is_some() => {
                let profit = signed(train.facts.profit?);
                let words = "What it was paid this year, less its fuel and upkeep.";
                (format!("{profit} this year"), format!("{words} {HERE}"))
            }
            Some(Part::Gauge) if look.speed.is_some() => {
                let [speed, _] = look.speed?;
                let miles = match speed.round() as i64 {
                    1 => "1 mile".to_string(),
                    miles => format!("{miles} miles"),
                };
                (format!("{miles} an hour now"), HERE.to_string())
            }
            Some(Part::Place) if look.stops > 0 => {
                let stops = match look.stops {
                    1 => "It has 1 stop.".to_string(),
                    stops => format!("It has {stops} stops."),
                };
                let after = look.after.as_ref().map_or(String::new(), |after| {
                    format!(" The one after {} is {after}.", look.place)
                });
                (format!("{stops}{after}"), HERE.to_string())
            }
            _ => (format!("Train {id}: {}", train.state), HERE.to_string()),
        };
        Some(told)
    }

    /// One station of the list: its picture by its size, its name, and the loads that lie
    /// there.
    pub(super) fn draw_station_row(&self, frame: &mut Frame, id: usize, r: Rect, look: Look) {
        let stations = &self.railway.stations;
        let Some(station) = stations.iter().find(|station| station.id == id) else {
            return;
        };
        let track = if station.joined {
            ""
        } else {
            " (no track yet)"
        };
        let name = format!("{}{track}", station.name);
        let Some([goods, people]) = station.loads else {
            self.draw_row(frame, r, look, [name, serves(station)]);
            return;
        };
        self.draw_ground(frame, r, look);
        let at = self.of_station(r);
        let kind = (2 - station.size.min(2)) * STATION_KINDS;
        let room = self.skin.size(&self.board, STATION_ICONS, 0);
        let (room, _) = room.unwrap_or((0, 0));
        if let Some((w, h)) = self.skin.size(&self.board, STATION_ICONS, kind) {
            let place = (at[STATION].x + (room - w) / 2, r.y + (r.h - h) / 2);
            self.skin
                .image(frame, &self.board, (STATION_ICONS, kind), place, None);
        }
        let aside = room + self.art(12.0);
        let words = Rect {
            x: at[STATION].x + aside,
            w: at[STATION].w - aside - self.art(8.0),
            ..r
        };
        // A name that says the town already needs no second line.
        let serves = match &station.serves[..] {
            [town] if *town == station.name => None,
            _ => Some(serves(station)),
        };
        let lines = 1 + serves.iter().len() as i64;
        self.cell(frame, words, (0, lines), &name, (INK, false));
        if let Some(serves) = serves {
            self.cell(frame, words, (1, 2), &serves, (MUTED, false));
        }
        self.draw_cargoes(frame, at[WAITS], &station.waits);
        for (column, loads) in [(FREIGHT, goods), (EXPRESS, people)] {
            let ink = if loads < 0.05 { MUTED } else { INK };
            self.cell(
                frame,
                at[column],
                (0, 1),
                &format!("{loads:.1}"),
                (ink, true),
            );
        }
        let calls = self.calls_at(id);
        // A station where goods wait and no train comes is what one looks for.
        let ink = if calls == 0 && goods + people >= 1.0 {
            REFUSED
        } else {
            INK
        };
        self.cell(frame, at[CALLS], (0, 1), &calls.to_string(), (ink, true));
    }

    /// What the help strip says of a station's row.
    pub(super) fn station_told(&self, id: usize) -> Option<(String, String)> {
        let station = self.railway.stations.iter().find(|one| one.id == id)?;
        let [goods, people] = station.loads?;
        let words = format!(
            "{} has {goods:.1} loads of freight and {people:.1} of passengers and mail to haul.",
            station.name
        );
        Some((words, format!("{}. Click to go there.", serves(station))))
    }
}

/// What a train's load will bring.
fn aboard(train: &TrainView) -> f64 {
    train.look.cars.iter().map(|car| car.worth).sum()
}

fn serves(station: &StationView) -> String {
    match station.serves.is_empty() {
        true => "Serves no town".to_string(),
        false => format!("Serves {}", station.serves.join(", ")),
    }
}

/// The colour of the line under a train, by its speed.
fn line_colour(speed: f64) -> raster2d::Rgb {
    let share = (speed / YELLOW).clamp(0.0, 2.0);
    [
        (255.0 * (2.0 - share).min(1.0)) as u8,
        (255.0 * share.min(1.0)) as u8,
        24,
    ]
}

/// The gauge's needle: flat at the left at 0, upright at a half, flat at the right at 1.
fn needle(frame: &mut Frame, gauge: Rect, share: f64) {
    let turn = std::f64::consts::PI * share;
    let long = (gauge.w as f64 / 2.0 - 2.0)
        .min(gauge.h as f64 - 2.0)
        .max(1.0)
        * 0.8;
    let foot = (gauge.x + gauge.w / 2, gauge.bottom() - 2);
    let head = (
        foot.0 - (turn.cos() * long).round() as i64,
        foot.1 - (turn.sin() * long).round() as i64,
    );
    paint::line(frame, gauge, foot, head, paint::DARK);
}
