//! The train window (U4): the original's `TrainBuy.win`, with its own
//! route map beside the radar, the draft's stops, and Buy or Dispatch.

use client_core::scene::CELL_UNITS;
use client_core::WorldPoint;
use raster2d::{Frame, Rgb};

use super::paint::{self, edge, fill, line, plot};
use super::places::{self, Closed};
use super::{Chrome, Control, MapMove, Placed, Rect};
use crate::railway::StationView;
use crate::skin::Face;

/// The window's size, in shares of the board (`TrainBuy.win`'s own block).
const SIZE: [f64; 2] = [0.7425, 0.8883];
const BAG: &str = "TrainBuyBackground.imb";
const TOOLS: &str = "TrainDetail.imb";
/// The frames behind the map's zoom and pan buttons in [`TOOLS`].
const ZOOM_FRAME: (usize, [f64; 4]) = (5, [0.3731, 0.0742, 0.0, 0.0]);
const PAN_FRAME: (usize, [f64; 4]) = (29, [0.3731, 0.41, 0.0, 0.0]);
/// How far the map's zoom goes in and out from the fitted railway, and the
/// share of the map a pan moves.
const ZOOM_LIMIT: i32 = 3;
const PAN_SHARE: f64 = 0.25;
/// The least ground the fitted map shows across, in world units.
const LEAST_GROUND: f64 = 4_000.0;

/// The height of a row of the locomotives on sale, in pixels of the art.
const ENGINE_ROW: f64 = 38.0;
/// How high the buttons for the number of cars are.
const CARS_ROW: f64 = 38.0;

const TRACK: Rgb = [250, 244, 214];
/// Another company's.
const OTHERS: Rgb = [236, 128, 96];
const MARK: Rgb = [250, 250, 246];
const CHOSEN: Rgb = [196, 226, 150];

/// Where the route map looks: moved by its own buttons, apart from the
/// world's camera and from the radar.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct MapView {
    zoom: i32,
    /// The centre's offset from the fitted one, in world units.
    pan: [f64; 2],
}

/// The ground a map's rectangle stands for.
#[derive(Debug, Clone, Copy)]
struct Ground {
    centre: WorldPoint,
    per_px: f64,
}

impl Chrome {
    /// The train window, while the Train tool drafts a service.
    pub fn train_rect(&self) -> Option<Rect> {
        self.drafting().then(|| {
            let [x, y, w, h] = self.board.place([
                (1.0 - SIZE[0]) / 2.0,
                (1.0 - SIZE[1]) / 2.0,
                SIZE[0],
                SIZE[1],
            ]);
            Rect {
                x: x + self.beyond() / 2,
                y: y + self.middle(),
                w,
                h,
            }
        })
    }

    /// How far the middle of the window is under the board's, which stands at its foot.
    fn middle(&self) -> i64 {
        (-self.board.y / 2.0).round() as i64
    }

    /// The window's corner as [`Chrome::bound`] takes it.
    pub(super) fn train_corner(&self) -> (i64, i64) {
        let [x, y, ..] = self
            .board
            .place([(1.0 - SIZE[0]) / 2.0, (1.0 - SIZE[1]) / 2.0, 0.0, 0.0]);
        (
            x + self.beyond() / 2 - self.board.x as i64,
            y - self.board.y as i64 + self.middle(),
        )
    }

    fn in_train_window(&self, place: &places::Place) -> Rect {
        let (x, y) = self.train_corner();
        let rect = self.of_place(place);
        Rect {
            x: rect.x + x,
            y: rect.y + y,
            ..rect
        }
    }

    /// The route map's rectangle, while the window is open.
    pub fn route_map_rect(&self) -> Option<Rect> {
        self.train_rect()
            .map(|_| self.in_train_window(&places::ROUTE_MAP))
    }

    /// Moves the route map by one of its buttons.
    pub(super) fn move_map(&mut self, by: MapMove) {
        let Some(map) = self.route_map_rect() else {
            return;
        };
        let step = self.map_ground(map).per_px * map.w as f64 * PAN_SHARE;
        let view = &mut self.map;
        match by {
            MapMove::In => view.zoom = (view.zoom + 1).min(ZOOM_LIMIT),
            MapMove::Out => view.zoom = (view.zoom - 1).max(-ZOOM_LIMIT),
            MapMove::North => view.pan[1] += step,
            MapMove::South => view.pan[1] -= step,
            MapMove::East => view.pan[0] += step,
            MapMove::West => view.pan[0] -= step,
        }
    }

    /// Every station a train can stop at: the company's, and those of whose track it joins.
    fn on_route_map(&self) -> impl Iterator<Item = &StationView> {
        self.railway.stations.iter().chain(&self.railway.theirs)
    }

    /// The ground the map shows: every station with room round it, then as
    /// its own buttons moved it.
    fn map_ground(&self, map: Rect) -> Ground {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for station in self.on_route_map() {
            for axis in 0..2 {
                low[axis] = low[axis].min(station.at[axis]);
                high[axis] = high[axis].max(station.at[axis]);
            }
        }
        if low[0] > high[0] {
            // No station yet: the whole map.
            let extent = self.terrain.as_ref().map_or([LEAST_GROUND; 2], |terrain| {
                [terrain.cols, terrain.rows].map(|n| (n * CELL_UNITS as usize) as f64)
            });
            (low, high) = ([0.0; 2], extent);
        }
        let across = [0, 1].map(|axis| (high[axis] - low[axis]).max(LEAST_GROUND) * 1.35);
        let fitted = (across[0] / map.w as f64).max(across[1] / map.h as f64);
        Ground {
            centre: [0, 1].map(|axis| (low[axis] + high[axis]) / 2.0 + self.map.pan[axis]),
            per_px: fitted * 1.6f64.powi(-self.map.zoom),
        }
    }

    fn on_map(map: Rect, ground: Ground, at: WorldPoint) -> (i64, i64) {
        let (cx, cy) = map.centre();
        (
            (cx + (at[0] - ground.centre[0]) / ground.per_px).round() as i64,
            (cy - (at[1] - ground.centre[1]) / ground.per_px).round() as i64,
        )
    }

    /// The window's controls: its buttons, and the stations on the map and
    /// in the chooser.
    pub(super) fn train_controls(&self) -> Vec<Placed> {
        let Some(map) = self.route_map_rect() else {
            return Vec::new();
        };
        let corner = self.train_corner();
        let railway = &self.railway;
        let mut controls = vec![
            if railway.replacing.is_some() {
                Control::ReplaceNow
            } else if railway.drafting {
                Control::Dispatch
            } else if railway.owned.is_some() && !railway.several {
                Control::PickTrain
            } else {
                Control::Buy
            },
            Control::LeaveTrain,
            Control::Map(MapMove::In),
            Control::Map(MapMove::Out),
            Control::Map(MapMove::North),
            Control::Map(MapMove::South),
            Control::Map(MapMove::East),
            Control::Map(MapMove::West),
            Control::RemoveStop,
            if railway.express {
                Control::Cargo
            } else {
                Control::Closed(Closed::Cargo)
            },
        ];
        controls.push(Control::AddNext);
        // The stops are not in question there.
        if railway.replacing.is_some() {
            let stops = [Control::AddNext, Control::RemoveStop, Control::Cargo];
            controls.retain(|control| {
                !stops.contains(control) && !matches!(control, Control::Closed(_))
            });
        }
        let mut placed: Vec<Placed> = controls
            .into_iter()
            .filter_map(|control| self.bound(control, corner))
            .collect();
        if !railway.draft.is_empty() {
            // This client's own button, on the felt over the engines.
            let facts = self.in_train_window(&places::FACTS);
            let h = self.art(44.0);
            placed.extend(self.row(
                Rect {
                    x: facts.x + self.art(16.0),
                    y: facts.bottom() - h - self.art(12.0),
                    w: facts.w - self.art(32.0),
                    h,
                },
                &[Control::ClearStops],
            ));
        }
        // A marker answers a little beyond its disc.
        let ground = self.map_ground(map);
        let reach = self.art(30.0);
        for (station, _) in &self.offers {
            let Some(view) = self.on_route_map().find(|view| view.id == *station) else {
                continue;
            };
            let (x, y) = Chrome::on_map(map, ground, view.at);
            if map.contains(x as f64, y as f64) {
                placed.push(Placed {
                    control: Control::AddStop(*station),
                    rect: Rect {
                        x: x - reach / 2,
                        y: y - reach / 2,
                        w: reach,
                        h: reach,
                    },
                    label: String::new(),
                });
            }
        }
        placed.extend(self.engine_controls());
        placed.extend(self.car_controls());
        // The chooser: the same stations by name, under the locomotive.
        let list = self.in_train_window(&places::ENGINES);
        let step = self.skin.line(&self.board, Face::Body);
        let (h, gap) = (self.art(44.0), self.art(8.0));
        let mut y = list.y + 3 * step + gap;
        for row in self.offer_rows(list.x + gap, list.right() - gap) {
            if y + h > list.bottom() {
                break;
            }
            placed.extend(row.into_iter().map(|offer| Placed {
                rect: Rect { y, h, ..offer.rect },
                ..offer
            }));
            y += h + gap;
        }
        placed
    }

    /// How many of the locomotives on sale show at a time, and the page.
    fn engine_shelf(&self) -> (usize, usize) {
        let engines = &self.railway.engines;
        let list = self.in_train_window(&places::ENGINES);
        let head = self.skin.line(&self.board, Face::Body) + self.art(12.0);
        let rows = ((list.h - head) / self.art(ENGINE_ROW)).max(2) as usize;
        if engines.len() <= rows {
            return (rows, 0);
        }
        // The last row turns the page.
        let rows = rows - 1;
        let chosen = engines.iter().position(|engine| engine.chosen);
        let page = self.engine_page.unwrap_or(chosen.unwrap_or(0) / rows);
        (rows, page % engines.len().div_ceil(rows))
    }

    /// Shows the next of the locomotives on sale.
    pub(super) fn turn_engines(&mut self) {
        let (_, page) = self.engine_shelf();
        self.engine_page = Some(page + 1);
    }

    /// The locomotives on sale, a row each, where the stations are later.
    fn engine_controls(&self) -> Vec<Placed> {
        let engines = &self.railway.engines;
        if engines.is_empty() || self.railway.drafting {
            return Vec::new();
        }
        let list = self.in_train_window(&places::ENGINES);
        let pad = self.art(8.0);
        let h = self.art(ENGINE_ROW);
        let top = list.y + self.skin.line(&self.board, Face::Body) + self.art(12.0);
        let (rows, page) = self.engine_shelf();
        let row = |nth: usize| Rect {
            x: list.x + pad,
            y: top + nth as i64 * h,
            w: list.w - 2 * pad,
            h: h - 1,
        };
        let shown = (page * rows..engines.len()).take(rows);
        let mut placed: Vec<Placed> = shown
            .enumerate()
            .map(|(nth, index)| Placed {
                control: Control::Engine(index),
                rect: row(nth),
                // The row writes its own words.
                label: engines[index].title.clone(),
            })
            .collect();
        if engines.len() > rows {
            let rect = row(rows);
            placed.push(Placed {
                control: Control::MoreEngines,
                rect: Rect {
                    x: rect.right() - rect.w / 2,
                    w: rect.w / 2,
                    ..rect
                },
                label: places::label(Control::MoreEngines).to_string(),
            });
        }
        placed
    }

    /// The two buttons for the number of cars, at the foot of what is told of the
    /// locomotive.
    fn car_controls(&self) -> Vec<Placed> {
        let railway = &self.railway;
        let fixed = railway.drafting || railway.replacing.is_some();
        if railway.cars.is_none() || railway.engines.is_empty() || fixed {
            return Vec::new();
        }
        let facts = self.in_train_window(&places::FACTS);
        let (pad, h) = (self.art(16.0), self.art(CARS_ROW));
        let w = (facts.w - 3 * pad) / 2;
        let button = |nth: i64, by: i32| Placed {
            control: Control::Cars(by),
            rect: Rect {
                x: facts.x + pad + nth * (w + pad),
                y: facts.bottom() - h - self.art(8.0),
                w,
                h,
            },
            label: places::label(Control::Cars(by)).to_string(),
        };
        vec![button(0, -1), button(1, 1)]
    }

    /// How fast the chosen locomotive pulls trains, above those buttons.
    fn draw_pulls(&self, frame: &mut Frame, rows: &[[String; 5]]) {
        let facts = self.in_train_window(&places::FACTS);
        let step = self.skin.line(&self.board, Face::Body);
        let pad = self.art(16.0);
        let foot = facts.bottom() - self.art(CARS_ROW + 16.0);
        let top = foot - step * (rows.len() as i64 + 1);
        let words = "Miles an hour with cars of goods:";
        let at = (facts.x + pad, top);
        self.skin.write(
            frame,
            &self.board,
            Face::Body,
            words,
            at,
            paint::NOTE,
            facts.right(),
        );
        // The column of the number of cars that is chosen stands out.
        let chosen = self.railway.cars.map_or(0, |cars| cars.div_ceil(2));
        let first = self.art(150.0);
        let column = (facts.w - 2 * pad - first) / 4;
        for (nth, row) in rows.iter().enumerate() {
            let y = top + (nth as i64 + 1) * step;
            for (index, words) in row.iter().enumerate() {
                let ink = match (nth, index) {
                    (_, 0) => paint::MUTED,
                    (_, index) if index == chosen => paint::NOTE,
                    (0, _) => paint::MUTED,
                    _ => paint::INK,
                };
                let x = match index {
                    0 => facts.x + pad,
                    // Numbers stand under each other by their last figure.
                    index => {
                        let right = facts.x + pad + first + index as i64 * column;
                        right - self.skin.width(&self.board, Face::Body, words)
                    }
                };
                self.skin.write(
                    frame,
                    &self.board,
                    Face::Body,
                    words,
                    (x, y),
                    ink,
                    facts.right(),
                );
            }
        }
    }

    /// Draws the window under its controls.
    pub(super) fn draw_train_window(&self, frame: &mut Frame) {
        let (Some(window), Some(map)) = (self.train_rect(), self.route_map_rect()) else {
            return;
        };
        let at = (window.x, window.y);
        let framed = self.skin.image(frame, &self.board, (BAG, 0), at, None);
        let facts = self.in_train_window(&places::FACTS);
        let engines = self.in_train_window(&places::ENGINES);
        let stops = self.in_train_window(&places::STOPS);
        if !framed {
            fill(frame, window, paint::WOOD);
            edge(frame, window, paint::BRASS);
            for felt in [facts, engines, stops] {
                fill(frame, felt, paint::FELT);
                edge(frame, felt, paint::WOOD_EDGE);
            }
        }
        self.draw_route_map(frame, map);
        for (index, corner) in [ZOOM_FRAME, PAN_FRAME] {
            let (dx, dy) = self.train_corner();
            let [x, y, ..] = self.board.place(corner);
            self.skin
                .image(frame, &self.board, (TOOLS, index), (x + dx, y + dy), None);
        }
        let railway = &self.railway;
        if framed && railway.replacing.is_some() {
            // The stops are not in question then: their buttons are closed, for the frame has
            // bare plates in their places.
            for control in [Control::AddNext, Control::RemoveStop, Control::Cargo] {
                let place = places::original(control).zip(self.bound(control, self.train_corner()));
                if let Some((place, placed)) = place {
                    let (own, rect) = ((place.window, place.id), placed.rect);
                    self.skin
                        .control(frame, &self.board, own, rect.array(), false);
                    paint::wash(frame, rect, paint::WOOD_EDGE, 120);
                }
            }
        }
        let mut lines = vec![(railway.consist.clone(), paint::NOTE)];
        // Another train beside those there are, or the first.
        let owned = railway
            .owned
            .filter(|_| railway.drafting || !railway.several);
        let chosen = railway.engines.iter().find(|engine| engine.chosen);
        if let Some(engine) = chosen.filter(|_| owned.is_none()) {
            let ink = if engine.payable {
                paint::INK
            } else {
                paint::REFUSED
            };
            // The first is the price, where there is one.
            lines.extend(engine.facts.iter().enumerate().map(|(index, fact)| {
                let ink = if index == 0 { ink } else { paint::INK };
                (fact.clone(), ink)
            }));
        } else if let Some(price) = railway.price.as_ref().filter(|_| owned.is_none()) {
            lines.push((price.clone(), paint::INK));
        }
        lines.push((
            match owned {
                Some(train) => format!("Train {train} is yours. Cancel keeps it."),
                None => "Buy makes it yours at once, before it has stops.".to_string(),
            },
            paint::INK,
        ));
        lines.push(match (&railway.blocked, railway.drafting) {
            // A train just bought has no stops yet, and that is no mistake.
            (Some((reason, remedy)), true)
                if railway.draft.is_empty() && !self.offers.is_empty() =>
            {
                (format!("{reason}. {remedy}"), paint::NOTE)
            }
            (Some((reason, remedy)), _) => (format!("{reason}. {remedy}"), paint::REFUSED),
            (None, true) => match &railway.shared {
                Some((words, true)) => (words.clone(), paint::REFUSED),
                Some((words, false)) => (format!("Ready. {words}"), paint::NOTE),
                None => ("Ready: click Dispatch.".to_string(), paint::KEPT),
            },
            (None, false) => (
                "Then click its stops on the map, in order.".to_string(),
                paint::INK,
            ),
        });
        let pulls = chosen.filter(|engine| owned.is_none() && !engine.pulls.is_empty());
        if let Some(engine) = pulls.filter(|_| !railway.drafting) {
            // The table takes the room of what the guide says as well.
            lines.truncate(1 + engine.facts.len());
            self.draw_pulls(frame, &engine.pulls);
        }
        self.paragraphs(frame, facts, &lines);
        let heading = if !railway.drafting && railway.stations.iter().any(|s| s.joined) {
            "Its stops come next."
        } else if self.offers.is_empty() {
            "No station has track yet."
        } else {
            "Add a stop here or on the map:"
        };
        let head = if railway.engines.is_empty() || railway.drafting {
            vec![
                (railway.consist.clone(), paint::INK),
                (heading.to_string(), paint::MUTED),
            ]
        } else {
            vec![("Choose a locomotive:".to_string(), paint::MUTED)]
        };
        self.paragraphs(frame, engines, &head);
        if let Some((words, refused)) = &railway.replacing {
            let mut words = vec![(words.clone(), paint::INK)];
            if let Some((reason, remedy)) = refused {
                words = vec![(format!("{reason}. {remedy}"), paint::REFUSED)];
            }
            self.paragraphs(frame, stops, &words);
            return;
        }
        let draft: Vec<(String, Rgb)> = if railway.draft.is_empty() {
            // Before it is bought, a click on a station does nothing.
            let words = match railway.drafting {
                true => "No stops yet",
                false => "Buy it first, then choose its stops",
            };
            vec![(words.to_string(), paint::MUTED)]
        } else {
            railway
                .draft
                .iter()
                .enumerate()
                .map(|(index, id)| {
                    let theirs = railway.owner(*id).map_or("", |_| " (not yours)");
                    let words = format!("{}) {}{theirs}", index + 1, railway.name(*id));
                    (words, paint::INK)
                })
                .collect()
        };
        // The last rows show when there are more than fit.
        let fit = (stops.h / self.skin.line(&self.board, Face::Body).max(1)).max(1) as usize;
        self.paragraphs(frame, stops, &draft[draft.len().saturating_sub(fit)..]);
    }

    /// Lines of words down a rectangle, wrapped to it.
    pub(super) fn paragraphs(&self, frame: &mut Frame, room: Rect, words: &[(String, Rgb)]) {
        let step = self.skin.line(&self.board, Face::Body);
        let pad = self.art(16.0);
        let mut y = room.y + self.art(6.0);
        for (paragraph, ink) in words {
            for text in self
                .skin
                .wrap(&self.board, Face::Body, paragraph, room.w - 2 * pad)
            {
                if y + step > room.bottom() {
                    return;
                }
                self.skin.write(
                    frame,
                    &self.board,
                    Face::Body,
                    &text,
                    (room.x + pad, y),
                    *ink,
                    room.right(),
                );
                y += step;
            }
        }
    }

    /// The route map: the ground, the track, and every station with the
    /// numbers of the stops it is.
    fn draw_route_map(&self, frame: &mut Frame, map: Rect) {
        let ground = self.map_ground(map);
        fill(frame, map, paint::GLASS);
        if let Some(terrain) = &self.terrain {
            let shade = super::Shade::of(terrain);
            let (cx, cy) = map.centre();
            for y in map.y..map.bottom() {
                for x in map.x..map.right() {
                    let world = [
                        ground.centre[0] + (x as f64 - cx) * ground.per_px,
                        ground.centre[1] - (y as f64 - cy) * ground.per_px,
                    ];
                    let cell = world.map(|v| (v / CELL_UNITS as f64).round());
                    if cell[0] >= 0.0
                        && cell[1] >= 0.0
                        && cell[0] < terrain.cols as f64
                        && cell[1] < terrain.rows as f64
                    {
                        let colour = shade.at(terrain, cell[1] as usize, cell[0] as usize);
                        plot(frame, map, x, y, colour);
                    }
                }
            }
        }
        let own = self.railway.track.iter().map(|track| (track, TRACK));
        let others = self.railway.others.iter().map(|track| (track, OTHERS));
        for (track, colour) in others.chain(own) {
            for pair in track.windows(2) {
                let [from, to] = [pair[0], pair[1]].map(|at| Chrome::on_map(map, ground, at));
                line(frame, map, from, to, colour);
                line(frame, map, (from.0, from.1 + 1), (to.0, to.1 + 1), colour);
            }
        }
        for station in self.on_route_map() {
            let at = Chrome::on_map(map, ground, station.at);
            let hovered = self.hover == Some(Control::AddStop(station.id));
            let numbers: Vec<String> = self
                .railway
                .draft
                .iter()
                .enumerate()
                .filter(|(_, id)| **id == station.id)
                .map(|(index, _)| (index + 1).to_string())
                .collect();
            let colour = if numbers.is_empty() { MARK } else { CHOSEN };
            self.marker(frame, map, at, colour, &numbers.join(","));
            if hovered {
                let words = &station.name;
                let w = self.skin.width(&self.board, Face::Body, words);
                let x = (at.0 - w / 2).clamp(map.x, (map.right() - w).max(map.x));
                let y = at.1 - self.art(18.0) - self.skin.line(&self.board, Face::Body);
                for (d, ink) in [(1, paint::WOOD_EDGE), (0, paint::NOTE)] {
                    self.skin.write(
                        frame,
                        &self.board,
                        Face::Body,
                        words,
                        (x + d, y.max(map.y) + d),
                        ink,
                        map.right(),
                    );
                }
            }
        }
    }

    /// A station's disc with the numbers of its stops.
    fn marker(&self, frame: &mut Frame, map: Rect, (x, y): (i64, i64), colour: Rgb, words: &str) {
        let w = self.skin.width(&self.board, Face::Small, words);
        let radius = self.art(if words.is_empty() { 10.0 } else { 17.0 }).max(3);
        let long = (w / 2 - radius / 2).max(0);
        for row in -radius..=radius {
            for col in -(radius + long)..=radius + long {
                let far = (col.abs() - long).max(0);
                let reach = far * far + row * row;
                if reach <= radius * radius {
                    let rim = reach > (radius - 1) * (radius - 1);
                    let ink = if rim { paint::WOOD_EDGE } else { colour };
                    plot(frame, map, x + col, y + row, ink);
                }
            }
        }
        let high = self.skin.line(&self.board, Face::Small);
        let at = (x - w / 2, y - high / 2);
        self.skin.write(
            frame,
            &self.board,
            Face::Small,
            words,
            at,
            paint::DARK,
            map.right(),
        );
    }
}
