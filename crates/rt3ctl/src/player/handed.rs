//! The bot goes on with a railway that a person has built, from any day of their game (#653).
//! What it does not know of the lines and trains it looks up, and what was left half done it
//! finishes: a train without stops gets some as soon as two stations are joined.

use std::collections::BTreeSet;

use engine::session::{Priority, Session, SessionOrder};
use engine::track::distance;

use super::{Plan, Player, Service, SEA};
use crate::goal::goal_to_play;

/// Why the bot cannot go on with a game; `None` where it can.
pub fn why_not(session: &Session) -> Option<&'static str> {
    if session.prices().is_none() {
        return Some("In a sandbox building is free, and the bot plays for money.");
    }
    if !session.has_freight() || !session.has_several_trains() {
        return Some("This map has rules of its own here, which the bot does not know.");
    }
    if session.company_lost().is_some() {
        return Some("You run no company any more, so there is nothing to hand over.");
    }
    if session.outcome() != engine::session::Outcome::Pending || session.finished() {
        return Some("This game is decided. The bot plays only until a medal is won or lost.");
    }
    if session.build_bars().trains && session.build_bars().track {
        return Some("Nothing can be built on this map, and the bot cannot play it.");
    }
    if goal_to_play(session).is_none() {
        return Some("This map has no medal to win, and the bot would not know what to do.");
    }
    None
}

/// So much stays in hand where what was left half done is finished.
const LEFT_IN_HAND: f64 = 20_000.0;

impl Player {
    /// Takes the railway as it stands on the day it is handed over: what its trains earn is
    /// counted from now on.
    pub(super) fn take_it_over(&mut self) {
        self.read_accounts();
        let now = self.now();
        for one in &mut self.services {
            one.since = now;
            one.account.clear();
        }
        self.trips_seen = self.receipts().last().map_or(0, |one| one.trip);
        let built = self.session.assets();
        self.stood_at = built.stations + built.track;
    }

    /// Knows the stations too that stand beside a town and serve none: each is the station of
    /// the nearest town that has no other, and its trains run from there. A town that a medal
    /// names is to get one that serves it, where there is a site.
    pub(super) fn know_its_stations(&mut self) {
        const BESIDE: f64 = 1_000.0;
        let goal = goal_to_play(&self.session).unwrap_or_default();
        let named = |town: usize| goal.cities.contains(&self.towns[town].name);
        let wants_own: Vec<bool> = (0..self.towns.len())
            .map(|town| named(town) && self.site(town).is_some())
            .collect();
        for station in self.session.built_stations() {
            if !station.serves.is_empty() {
                continue;
            }
            let away = |town: &usize| distance(self.towns[*town].at, station.at);
            let near = 0..self.towns.len();
            let near = near.filter(|town| self.towns[*town].station.is_none());
            let near = near.filter(|town| away(town) < BESIDE && !wants_own[*town]);
            if let Some(town) = near.min_by(|a, b| away(a).total_cmp(&away(b))) {
                self.towns[town].station = Some(station.id);
            }
        }
        self.take_over_trains();
    }

    /// What it looks at in a month of a railway that was handed over, before all else.
    pub(super) fn look_at_what_is_handed(&mut self) {
        self.look_at_engines();
        self.look_at_stations();
        self.know_its_land();
    }

    /// Takes a town whose middle lies in the water for one of the land its track goes to.
    pub(super) fn know_its_land(&mut self) {
        let chains = self.chains();
        for town in 0..chains.len() {
            if self.lands[town] != SEA || chains[town].is_none() {
                continue;
            }
            let mut others = 0..chains.len();
            let mate = others.find(|one| chains[*one] == chains[town] && self.lands[*one] != SEA);
            if let Some(mate) = mate {
                self.lands[town] = self.lands[mate];
            }
        }
    }

    /// Sends trains that stand without stops, or because they were stopped.
    pub(super) fn send_who_stands(&mut self) {
        let trains = self.session.trains();
        let stopped = trains.iter().filter(|train| train.stopped);
        let stopped = stopped.filter(|train| !self.beside.trains.contains(&train.id));
        let stopped: Vec<usize> = stopped.map(|train| train.id).collect();
        let services = self.services.iter().map(|one| one.train);
        let known: BTreeSet<usize> = services.chain(self.beside.trains.iter().copied()).collect();
        let idle = trains.iter().filter(|train| train.route.is_none());
        let idle: Vec<usize> = idle.map(|train| train.id).collect();
        for train in stopped {
            let priority = Priority::default();
            let _ = self.order(SessionOrder::SetPriority { train, priority });
        }
        for train in idle.into_iter().filter(|train| !known.contains(train)) {
            let Some(ends) = self.where_fewest_run() else {
                return;
            };
            self.services.push(Service {
                train,
                ends,
                since: self.now(),
                earned: Vec::new(),
                account: Vec::new(),
                stood: (0.0, 0.0),
                moved: false,
                hoped: 0.0,
                asked: None,
            });
            if !self.send(self.services.len() - 1, ends) {
                self.services.pop();
                return;
            }
        }
    }

    /// Builds the towers and sheds that the trains there need, before all else.
    pub(super) fn serve_what_is_handed(&mut self) {
        self.serve_them_within(|bot| bot.cash() - LEFT_IN_HAND);
    }

    /// Buys a train for each line that has none, where one pays its own way: a line of the
    /// bot's comes with its train, and one that a person laid may wait for it. It takes less
    /// to do this than to begin something: the track is paid for. So with towers and sheds: a
    /// train without water crawls, and a company in debt cannot wait until it has money to spare.
    ///
    /// Each line is tried once (`tried_lines`): a train that is given up there is not bought again.
    pub(super) fn finish_the_lines(&mut self) {
        loop {
            let chains = self.chains();
            let run = self.services.iter().filter_map(|one| chains[one.ends[0]]);
            let mut run: BTreeSet<usize> = run.collect();
            run.extend(self.where_others_run(&chains));
            let most = self.cash() - LEFT_IN_HAND;
            let idle = |[a, _]: [usize; 2], joined: bool| {
                joined && chains[a].is_some_and(|chain| !run.contains(&chain))
            };
            self.finishes = true;
            let plans = self.plans_between(&chains, most, None, None, idle);
            self.finishes = false;
            let new = |plan: &Plan| plan.net > 0.0 && !self.tried_lines.contains(&plan.ends);
            let pays = plans.into_iter().filter(new);
            let best = pays.max_by(|a, b| a.net.total_cmp(&b.net));
            let Some(plan) = best else {
                return;
            };
            self.tried_lines.insert(plan.ends);
            if !self.carry_out(plan, None, |_| true) {
                return;
            }
        }
    }

    /// Two towns whose stations are joined, between which the fewest trains run.
    fn where_fewest_run(&self) -> Option<[usize; 2]> {
        let chains = self.chains();
        let has = |town: &usize| self.towns[*town].station.is_some();
        let towns: Vec<usize> = (0..self.towns.len()).filter(has).collect();
        let pairs = towns.iter().enumerate();
        let pairs = pairs.flat_map(|(nth, a)| towns[nth + 1..].iter().map(move |b| [*a, *b]));
        let joined = pairs.filter(|[a, b]| chains[*a].is_some() && chains[*a] == chains[*b]);
        joined.min_by_key(|[a, b]| {
            let runs = |one: &&Service| one.ends == [*a, *b] || one.ends == [*b, *a];
            self.services.iter().filter(runs).count()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{controlled_with_objectives, Options, Planning, Style};
    use crate::session_cmd::new_map_session;

    /// A station beside a town that it does not serve is taken for that town's, as by Dublin in
    /// *Ireland*, but not by London in *Britain*, which the medal asks to be served.
    #[test]
    fn a_station_beside_a_town_is_its_own_unless_a_medal_names_the_town() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        for (map, name, known) in [("Ireland", "Dublin", true), ("Britain", "London", false)] {
            let mut session = new_map_session(&root, map, 12, 7, true).unwrap();
            let mut places = session.places().iter();
            let town = places.find(|place| place.name == name).unwrap().at;
            let sites = (0..600).map(|nth| {
                let far = 300.0 + f64::from(nth / 12) * 20.0;
                let way = f64::from(nth % 12) * std::f64::consts::FRAC_PI_6;
                [town[0] + far * way.cos(), town[1] + far * way.sin()]
            });
            let built = sites.into_iter().find_map(|at| {
                let mut tried = session.clone();
                let order = SessionOrder::BuildTracksideStation {
                    at,
                    heading: 0.0,
                    size: Default::default(),
                };
                tried.apply(order).ok()?;
                let last = tried.built_stations().last()?;
                last.serves.is_empty().then(|| tried.clone())
            });
            session = built.expect("a station that serves none");
            let mut player = Player::new(session, Style::default(), 1840);
            player.know_its_stations();
            let town = player.town(name).unwrap();
            assert_eq!(player.towns[town].station.is_some(), known, "{name}");
        }
    }

    /// The bot that goes on with a person's game leaves no station behind either, where the
    /// version before it did, and what the person built stays: here two stations without a line.
    #[test]
    fn a_game_that_is_handed_over_is_left_without_idle_stations() {
        let Some(root) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            return;
        };
        let mut session = new_map_session(&root, "Russia", 72, 422, true).unwrap();
        while let Some(asked) = session.asked() {
            let event = asked.event.id;
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).unwrap();
        }
        let places = Player::new(session.clone(), Style::default(), 1858);
        for town in 0..places.towns.len() {
            if session.built_stations().len() == 2 {
                break;
            }
            if let Some((at, heading)) = places.site(town) {
                let size = Default::default();
                let order = SessionOrder::BuildTracksideStation { at, heading, size };
                let _ = session.apply(order);
            }
        }
        session.step_ticks(17);
        let own: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
        assert_eq!(own.len(), 2);
        let known = session.orders().len();
        let left = [Planning::ObjectiveOf(8), Planning::Objective].map(|how| {
            let options = Options {
                handed: true,
                ..Options::default()
            };
            let (start, style) = (session.clone(), Style::default());
            let play = controlled_with_objectives(start, "Russia", 422, &style, options, how, None);
            let game = play.unwrap().session;
            let there = |id: &usize| game.built_stations().iter().any(|one| one.id == *id);
            assert!(own.iter().all(there), "the person's own stations");
            let since = game.orders()[known..].iter();
            assert!(since.len() > 100, "it plays on");
            crate::experiment::left_behind(since.map(|one| (one.at_tick, &one.order)))
        });
        assert!(left[0] > 0, "version 8 left some");
        assert_eq!(left[1], 0);
    }
}
