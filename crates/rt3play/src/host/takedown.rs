//! Taking down track and stations in the window (#425, `docs/evidence/taking-down-v1.md`):
//! what the pointer is on, the stretch a drag chose, and the question with what follows for
//! money, trains and towns before it is done.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use client_core::input::InputEvent;
use client_core::{Tool, WorldPoint};
use engine::session::{
    DoubleRefusal, Doubled, Fate, TakeDown, TakeDownRefusal, TakenDown, WireRefusal, Wired,
    A_BUILDING, A_PIECE,
};
use engine::track::{distance, Pieces};
use raster2d::{Frame, Rgb};

use super::standing::{of, row};
use super::{money, short_label, ActionError, SessionHost, LAY_SLOP_PX};
use crate::chrome::Activity;
use crate::railway::TakeCard;
use crate::{overlay, words, Ground, HostKey, Poll};

/// How near the pointer has to be to track, in pixels and at least in world units, and to
/// the middle of a building.
pub(super) const NEAR_TRACK: (f64, f64) = (8.0, 14.0);
const NEAR_BUILDING: (f64, f64) = (8.0, 45.0);
/// The same to the ground of a building that is nobody's.
const ON_BUILDING: (f64, f64) = (4.0, 6.0);

/// What the player is about to take down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Chosen {
    /// Pieces of track, by their numbers, and the one it began with.
    Track(BTreeSet<usize>, usize),
    Building(TakeDown),
}

/// A press in the world while things are taken down, until it is let go.
#[derive(Debug, Clone)]
struct Press {
    at: (f32, f32),
    on: Chosen,
    /// It moved far enough to choose a stretch.
    drag: bool,
}

/// The pieces of the track, and which of them stay for what stands there; found once after
/// each order.
#[derive(Debug)]
pub(super) struct Known {
    orders: usize,
    pub pieces: Pieces,
    held: BTreeMap<usize, TakeDown>,
}

/// What the question says, and when it was worked out: the orders and the tick.
type Said = ((usize, u64), Result<TakenDown, TakeDownRefusal>);

/// The same of a second track.
type SecondSaid = ((usize, u64), Result<Doubled, DoubleRefusal>);

/// The same of a wire.
type WireSaid = ((usize, u64), Result<Wired, WireRefusal>);

/// What the player is doing with the bulldozer, and with track that is to get a second one
/// beside it.
#[derive(Debug, Default)]
pub(super) struct Taking {
    on: bool,
    press: Option<Press>,
    chosen: Option<Chosen>,
    /// How many orders there were when it was chosen: after another its numbers are old.
    since: usize,
    known: RefCell<Option<Rc<Known>>>,
    said: RefCell<Option<Said>>,
    /// The track a drag runs along that would get a second one beside it, and what the
    /// question about one says.
    pub second: Option<Chosen>,
    pub doubled: RefCell<Option<SecondSaid>>,
    pub wired: RefCell<Option<WireSaid>>,
    /// Whether a wire over all of the company's track is asked about.
    pub all: bool,
}

impl Taking {
    /// Whether a press is held that may take something down.
    pub fn holds(&self) -> bool {
        self.press.is_some()
    }
}

impl SessionHost {
    /// Whether the Track tool takes down instead of laying.
    pub fn taking_down(&self) -> bool {
        self.taking.on && self.core.tool() == Tool::Track
    }

    /// The Bulldoze button: the Track tool takes down what is pointed at from now on.
    pub fn start_taking_down(&mut self) {
        if self.core.tool() != Tool::Track {
            self.select_tool(Tool::Track);
        }
        self.core.cancel_draft();
        self.core.forget_refusal();
        (self.route_notice, self.session_refusal) = (None, None);
        self.taking = Taking {
            on: true,
            ..Taking::default()
        };
    }

    /// Goes back to laying track.
    pub fn stop_taking_down(&mut self) {
        self.taking = Taking::default();
    }

    /// Chooses nothing, and takes nothing down.
    pub fn leave_chosen(&mut self) {
        (self.taking.chosen, self.taking.press) = (None, None);
        self.taking.said.replace(None);
        self.taking.doubled.replace(None);
        self.taking.wired.replace(None);
        self.taking.all = false;
    }

    pub(super) fn known(&self) -> Rc<Known> {
        let orders = self.session.orders().len();
        let mut kept = self.taking.known.borrow_mut();
        if let Some(known) = kept.as_ref().filter(|known| known.orders == orders) {
            return Rc::clone(known);
        }
        let pieces = self.session.pieces();
        let known = Rc::new(Known {
            orders,
            held: self.session.pieces_held(&pieces),
            pieces,
        });
        *kept = Some(Rc::clone(&known));
        known
    }

    /// What of the company's is at a place: the nearer of its track and its buildings.
    fn chosen_at(&self, at: WorldPoint) -> Option<Chosen> {
        let per_px = self.core.view().world_per_px();
        let reach = |(px, least): (f64, f64)| (px * per_px).max(least);
        let stations = self.session.built_stations().iter();
        let stations = stations.map(|one| (one.at, TakeDown::Station(one.id)));
        let own = self.session.own_standing();
        let services = self.session.services().into_iter().filter_map(|index| {
            let building = &own?.buildings[index];
            Some((building.at, TakeDown::Service(index)))
        });
        let building = stations
            .chain(services)
            .map(|(place, what)| (distance(place, at), what))
            .filter(|(away, _)| *away <= reach(NEAR_BUILDING))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let known = self.known();
        let track = known.pieces.nearest(at, |_| true);
        let track = track.filter(|(_, away)| *away <= reach(NEAR_TRACK));
        match (building, track) {
            (Some((near, what)), Some((_, away))) if near <= away => Some(Chosen::Building(what)),
            (_, Some((piece, _))) => Some(self.track_from(&known, piece, piece)),
            (Some((_, what)), None) => Some(Chosen::Building(what)),
            (None, None) => self.nobodys_at(at, reach(ON_BUILDING)),
        }
    }

    /// The building at a place, or a little beside it, that is no station.
    fn nobodys_at(&self, at: WorldPoint, reach: f64) -> Option<Chosen> {
        let around = (0..8).map(|nth| f64::from(nth) * std::f64::consts::FRAC_PI_4);
        let around = around.map(|turn| [at[0] + turn.cos() * reach, at[1] + turn.sin() * reach]);
        let mut places = std::iter::once(at).chain(around);
        let found = places.find_map(|at| self.session.building_at(at))?;
        Some(Chosen::Building(TakeDown::Building(found.building)))
    }

    /// The track between two pieces, whole bridges with it.
    fn track_from(&self, known: &Known, from: usize, to: usize) -> Chosen {
        let way = known.pieces.between(from, to);
        let way = way.unwrap_or_else(|| BTreeSet::from([from]));
        Chosen::Track(self.free_of(known, way), from)
    }

    /// `way` with its bridges whole, and without what a station or a service building
    /// holds, unless that is all of it: then it says why.
    fn free_of(&self, known: &Known, way: BTreeSet<usize>) -> BTreeSet<usize> {
        let whole = |pieces: &BTreeSet<usize>| {
            let session = &self.session;
            session.with_whole_bridges(&known.pieces, pieces)
        };
        let way = whole(&way);
        let held = way.iter().filter(|piece| known.held.contains_key(piece));
        // A bridge that is held in part stays as a whole.
        let held = whole(&held.copied().collect());
        let free: BTreeSet<usize> = way.difference(&held).copied().collect();
        if free.is_empty() {
            way
        } else {
            free
        }
    }

    /// Moves the view on a little where what was clicked is in its middle, so that the
    /// question does not stand over it.
    pub(super) fn clear_the_middle(&mut self, at: (f32, f32)) {
        const MIDDLE: std::ops::Range<f64> = 0.36..0.64;
        const BESIDE: f64 = 0.28;
        let wide = f64::from(self.width);
        let x = f64::from(at.0);
        if !MIDDLE.contains(&(x / wide)) {
            return;
        }
        let by = self
            .ground()
            .map(|ground| ground.drag(BESIDE * wide - x, 0.0));
        if let Ok((dx_world, dz_world)) = by {
            self.following = false;
            self.input(InputEvent::Pan { dx_world, dz_world });
        }
    }

    /// What is chosen, as long as no other order made its numbers old.
    pub(super) fn chosen(&self) -> Option<&Chosen> {
        let fresh = self.taking.since == self.session.orders().len();
        self.taking.chosen.as_ref().filter(|_| fresh)
    }

    pub(super) fn choose(&mut self, chosen: Chosen) {
        self.taking.chosen = Some(chosen);
        self.taking.since = self.session.orders().len();
        self.taking.said.replace(None);
        self.taking.doubled.replace(None);
        self.taking.wired.replace(None);
        self.taking.all = false;
    }

    fn order_for(&self, chosen: &Chosen) -> TakeDown {
        match chosen {
            Chosen::Building(what) => what.clone(),
            Chosen::Track(pieces, _) => TakeDown::Track(self.known().pieces.stretches(pieces)),
        }
    }

    /// The whole of the line that is chosen: on to the next junction or station either way.
    /// `None` where that is no more than what is chosen.
    fn whole_line(&self) -> Option<Chosen> {
        let Some(Chosen::Track(chosen, from)) = self.chosen() else {
            return None;
        };
        let known = self.known();
        if self.doubling() {
            let line = known.pieces.line_through(*from, |_| false);
            return (!line.is_subset(chosen)).then_some(Chosen::Track(line, *from));
        }
        let stop = |piece: usize| known.held.contains_key(&piece);
        let mut line = known.pieces.line_through(*from, stop);
        line.extend(chosen);
        let line = self.free_of(&known, line);
        (line != *chosen).then_some(Chosen::Track(line, *from))
    }

    /// The Whole line button.
    pub fn choose_whole_line(&mut self) {
        if let Some(line) = self.whole_line() {
            self.choose(line);
        }
    }

    /// Follows a press that chooses something to take down, and takes its button out of
    /// `poll`.
    pub(super) fn take(&mut self, poll: &mut Poll) {
        if !self.taking_down() {
            self.taking.press = None;
            return;
        }
        let now = poll.pointer;
        let began = now.primary && !self.pressed && !now.middle && !now.secondary;
        if began && self.taking.press.is_none() {
            let on = now.position.and_then(|at| {
                let on = self.chosen_at(self.under(at)?)?;
                Some(Press {
                    at,
                    on,
                    drag: false,
                })
            });
            if on.is_some() {
                // What was chosen before is left.
                self.leave_chosen();
            }
            self.taking.press = on;
        }
        let Some(mut press) = self.taking.press.clone() else {
            return;
        };
        poll.pointer.primary = false;
        if now.secondary || poll.keys.contains(&HostKey::Escape) {
            poll.pointer.secondary = false;
            poll.keys.retain(|key| *key != HostKey::Escape);
            self.taking.press = None;
            return;
        }
        let far = now
            .position
            .is_some_and(|(x, y)| f64::from((x - press.at.0).hypot(y - press.at.1)) > LAY_SLOP_PX);
        press.drag |= far;
        if let (Chosen::Track(_, from), Some(at)) = (&press.on, now.position) {
            if press.drag {
                if let Some(world) = self.under(at) {
                    let known = self.known();
                    // The nearest place of its own railway, however far the pointer is.
                    let end = known.pieces.nearest(world, |_| true);
                    let end = end.map_or(*from, |(piece, _)| piece);
                    press.on = self.track_from(&known, *from, end);
                }
            }
        }
        if now.primary {
            self.taking.press = Some(press);
            return;
        }
        self.taking.press = None;
        // Let go off the frame: nothing is chosen.
        if let Some(at) = now.position.filter(|at| self.in_frame(*at)) {
            self.choose(press.on);
            if !press.drag {
                self.clear_the_middle(at);
            }
        }
    }

    /// Keeps the core from laying while things are taken down. The camera is its own.
    pub(super) fn keeps_from_core(&mut self, event: &InputEvent) -> bool {
        if !self.taking_down() {
            // A question about a second track is left first.
            let leaves = matches!(event, InputEvent::Cancel) && self.chosen().is_some();
            if leaves {
                self.leave_chosen();
            }
            return leaves;
        }
        if matches!(event, InputEvent::Cancel) {
            match self.taking.chosen {
                Some(_) => self.leave_chosen(),
                None => self.stop_taking_down(),
            }
        }
        !matches!(
            event,
            InputEvent::Pan { .. } | InputEvent::Zoom { .. } | InputEvent::Turn { .. }
        )
    }

    /// What taking down what is chosen comes to, or why it is refused, as it is now.
    fn verdict(&self, chosen: &Chosen) -> Result<TakenDown, TakeDownRefusal> {
        let key = (self.session.orders().len(), self.session.tick());
        let mut kept = self.taking.said.borrow_mut();
        if let Some((at, said)) = kept.as_ref() {
            if *at == key {
                return said.clone();
            }
        }
        let said = self.session.check_take_down(&self.order_for(chosen));
        *kept = Some((key, said.clone()));
        said
    }

    /// The Take down button: does what the question asks.
    pub fn take_it_down(&mut self) -> Result<(), ActionError> {
        let Some(what) = self.chosen().map(|chosen| self.order_for(chosen)) else {
            return Ok(());
        };
        self.flush()?;
        self.apply(what.order())?;
        self.core.adopt_session(&self.session);
        self.leave_chosen();
        let stations = self.session.built_stations();
        self.inspected = self
            .inspected
            .filter(|id| stations.iter().any(|one| one.id == *id));
        Ok(())
    }

    /// The name of what is chosen, for the question.
    fn named(&self, chosen: &Chosen) -> String {
        match chosen {
            Chosen::Track(pieces, _) => {
                let miles = match pieces.len() / 2 {
                    0 | 1 => String::new(),
                    miles => format!(", {miles} miles"),
                };
                format!("{} of track{miles}", of(pieces.len(), "piece"))
            }
            Chosen::Building(TakeDown::Station(id)) => {
                format!("the station {}", short_label(&self.station_label(*id)))
            }
            Chosen::Building(TakeDown::Service(index)) => {
                let own = self.session.own_standing();
                own.map_or_else(String::new, |own| own.buildings[*index].name.clone())
            }
            Chosen::Building(TakeDown::Building(building)) => {
                let ground = self.session.building_ground(*building);
                ground.map_or_else(String::new, |(kind, _)| format!("the {kind}"))
            }
            Chosen::Building(TakeDown::Track(_)) => String::new(),
        }
    }

    /// The question over the world: what goes, and what follows.
    pub(super) fn take_card(&self) -> Option<TakeCard> {
        if !self.taking_down() || self.taking.press.is_some() {
            return None;
        }
        let chosen = self.chosen()?;
        let line = self.whole_line().is_some();
        let aside = self.card_goes_left(chosen);
        let said = match self.verdict(chosen) {
            Ok(said) => said,
            Err(refusal) => {
                let (reason, next) = words::take_down(&refusal);
                return Some(TakeCard {
                    title: format!("{reason}."),
                    lines: vec![next],
                    sure: false,
                    line,
                    left: aside,
                    second: false,
                    wire: false,
                });
            }
        };
        let paid = self.session.prices().is_some();
        let mut lines = Vec::new();
        if paid {
            let cash = self.session.player().cash;
            lines.push(format!(
                "It costs {}. You have {}, and then {}.",
                money(said.cost),
                money(cash),
                money(cash - said.cost)
            ));
            let [before, after] = said.upkeep;
            let upkeep = format!(
                "The railway costs {} a year to keep, and then {}.",
                money(before),
                money(after)
            );
            lines.push(match said.written_off >= 0.5 {
                true => format!(
                    "Nothing is paid back: {} leave your books. {upkeep}",
                    money(said.written_off)
                ),
                false => upkeep,
            });
        } else {
            lines.push("It costs nothing in this game, and nothing is paid back.".to_string());
        }
        lines.extend(trains(&said));
        lines.extend(towns(&said));
        if let Some([before, after]) = said.territories.filter(|[before, after]| before != after) {
            lines.push(format!(
                "Your stations join {after} territories, and not {before}."
            ));
        }
        lines.push("No undo brings it back, nor reaches what you built before.".to_string());
        Some(TakeCard {
            title: format!("Take down {}?", self.named(chosen)),
            lines,
            sure: true,
            line,
            left: aside,
            second: false,
            wire: false,
        })
    }

    /// What is said beside the pointer of a drag along track in double, or in electric.
    pub(super) fn second_hint(&self, chosen: &Chosen) -> String {
        let named = self.named(chosen);
        match self.wants_a_wire(chosen) {
            true => format!("Let go to hang a wire over {named}"),
            false => format!("Let go for a second track beside {named}"),
        }
    }

    /// Whether the question stands at the left of the view: where the thing it is about is
    /// not.
    pub(super) fn card_goes_left(&self, chosen: &Chosen) -> bool {
        let places: Vec<f64> = self
            .outlines(chosen)
            .iter()
            .flatten()
            .filter_map(|at| self.screen(*at))
            .filter(|(x, y)| {
                (0.0..f64::from(self.width)).contains(x)
                    && (0.0..f64::from(self.height)).contains(y)
            })
            .map(|(x, _)| x)
            .collect();
        let middle = places.iter().sum::<f64>() / places.len().max(1) as f64;
        middle > f64::from(self.width) / 2.0
    }

    /// The lines that show what is chosen.
    fn outlines(&self, chosen: &Chosen) -> Vec<Vec<WorldPoint>> {
        match chosen {
            Chosen::Track(pieces, _) => {
                let known = self.known();
                let stretches = known.pieces.stretches(pieces).into_iter();
                stretches.map(|one| known.pieces.line(one)).collect()
            }
            Chosen::Building(TakeDown::Building(building)) => {
                let ground = self.session.building_ground(*building);
                let mut corners = ground.map_or_else(Vec::new, |(_, corners)| corners);
                corners.extend(corners.first().copied());
                vec![corners]
            }
            Chosen::Building(what) => {
                let slot = match what {
                    TakeDown::Service(index) => {
                        let own = self.session.own_standing();
                        own.map(|own| own.buildings[*index].slot)
                    }
                    TakeDown::Station(id) => Some(*id),
                    TakeDown::Track(_) | TakeDown::Building(_) => None,
                };
                let prints = &self.session.track_site().footprints;
                let print = prints.iter().find(|print| Some(print.slot) == slot);
                let mut corners = print.map_or_else(Vec::new, |print| print.polygon.clone());
                corners.extend(corners.first().copied());
                vec![corners]
            }
        }
    }

    /// What the pane says while things are taken down.
    pub(super) fn taking_panel(&self) -> Activity {
        let mut lines = vec![match &self.taking.press {
            Some(press) if press.drag => "Let go to choose this stretch".to_string(),
            _ if self.session.has_obstacles() => {
                "Click track or a building, or drag along track".to_string()
            }
            _ => "Click track or a station, or drag along track".to_string(),
        }];
        if self.session.prices().is_some() {
            lines.push(format!(
                "A piece of track costs {} to take down, a station {}",
                money(A_PIECE),
                money(A_BUILDING)
            ));
        }
        let mut activity = Activity {
            lines,
            ..Activity::default()
        };
        let open = self.chosen().is_some();
        if let Some(press) = &self.taking.press {
            activity.note = vec![self.named(&press.on)];
            if let (Chosen::Track(pieces, _), Some(_)) = (&press.on, self.session.prices()) {
                activity.note.push(money(A_PIECE * pieces.len() as f64));
            }
        } else if let Some(at) = self.pointer.filter(|_| !open) {
            activity.note = self.taking_note(at);
        }
        activity
    }

    /// What is said beside the pointer of what it is on.
    fn taking_note(&self, at: WorldPoint) -> Vec<String> {
        let Some(chosen) = self.chosen_at(at) else {
            let reach = (NEAR_TRACK.0 * self.core.view().world_per_px()).max(NEAR_TRACK.1);
            let others = self.session.others_track(at, reach);
            return others.map_or_else(Vec::new, |found| {
                vec![
                    format!("The track of {}", found.owner.name),
                    "It is not yours to take down".to_string(),
                ]
            });
        };
        let mut note = vec![super::capital(&self.named(&chosen))];
        if let Chosen::Building(TakeDown::Building(_)) = chosen {
            let cost = self.session.building_at(at).and_then(|one| one.cost);
            note.extend(cost.filter(|_| self.session.prices().is_some()).map(money));
        }
        if let Chosen::Track(pieces, from) = &chosen {
            if pieces.len() > 1 {
                note.push("A bridge or a tunnel goes as a whole".to_string());
            }
            let known = self.known();
            match known.held.get(from) {
                Some(TakeDown::Station(id)) => {
                    let name = self.station_label(*id);
                    note.push(format!("It stays while {} stands", short_label(&name)));
                }
                Some(what @ TakeDown::Service(_)) => {
                    let name = self.named(&Chosen::Building(what.clone()));
                    note.push(format!("It stays while {name} stands"));
                }
                _ => {}
            }
        }
        note
    }

    /// Draws what is pointed at and what is chosen over the world.
    pub(super) fn draw_taking(&self, frame: &mut Frame) {
        if self.doubling() {
            let under = || self.pointer.and_then(|at| self.second_at(at));
            let shown = self.taking.second.clone().or(self.chosen().cloned());
            if let Some(line) = shown.or_else(under) {
                self.draw_lines(frame, &line, overlay::OK);
            }
        }
        if !self.taking_down() {
            return;
        }
        let pressed = self.taking.press.as_ref().map(|press| &press.on);
        if let Some(chosen) = pressed.or(self.chosen()) {
            self.draw_lines(frame, chosen, overlay::REFUSED);
        }
        if pressed.is_none() {
            let under = self.pointer.and_then(|at| self.chosen_at(at));
            if let Some(chosen) = under.filter(|one| Some(one) != self.chosen()) {
                self.draw_lines(frame, &chosen, overlay::JOIN);
            }
        }
    }

    fn draw_lines(&self, frame: &mut Frame, chosen: &Chosen, colour: Rgb) {
        for line in self.outlines(chosen) {
            let places: Vec<(f64, f64)> = line.iter().filter_map(|at| self.screen(*at)).collect();
            for pair in places.windows(2) {
                overlay::band(frame, pair[0], pair[1], colour);
            }
        }
    }
}

/// What becomes of the trains, in sentences.
fn trains(said: &TakenDown) -> Vec<String> {
    let names = |fate: Fate| -> Vec<String> {
        let trains = said.trains.iter().filter(|(_, found)| *found == fate);
        trains.map(|(id, _)| id.to_string()).collect()
    };
    let sentence = |ids: Vec<String>, one: &str, more: &str| match ids.len() {
        0 => None,
        1 => Some(format!("Train {} {one}", ids[0])),
        2..=6 => Some(format!("Trains {} {more}", row(ids))),
        count => Some(format!("{count} trains {more}")),
    };
    let waits = sentence(
        names(Fate::Waits),
        "loses its way and its cargo, and waits for new stops.",
        "lose their way and their cargo, and wait for new stops.",
    );
    let again = sentence(
        names(Fate::StartsAgain),
        "loses its cargo and starts again at its first stop.",
        "lose their cargo and start again at their first stops.",
    );
    waits.into_iter().chain(again).collect()
}

/// Which towns are left without a line, in a sentence.
fn towns(said: &TakenDown) -> Option<String> {
    let towns = said.towns.clone();
    Some(match towns.len() {
        0 => return None,
        1 => format!("{} has no line to another town any more.", towns[0]),
        2..=4 => format!("{} have no line to another town any more.", row(towns)),
        count => format!("{count} towns have no line to another town any more."),
    })
}
