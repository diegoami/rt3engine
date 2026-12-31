//! How the player becomes chairman of another company (`RT3.lng` 1468, *Attempt Takeover*;
//! `docs/evidence/mergers-v1.md`): the vote of those who hold its shares, and two companies
//! that change places.
//!
//! Nothing is bought. The player gives up the company they ran, which goes on without a
//! chairman, and keeps their own cash and all their shares. What each company has stays its
//! own, down to the numbers of its stations and trains.

use super::*;
use crate::freight::IndustryOwner;
use crate::money::{Deal, Loss, MoneyRefusal, Quote};
use rt3_kit::companies::{carries, Finance, Founding, Mood, MONTH_MINUTES};

/// This vote's own stream of random numbers.
const DRAWS: u64 = 0x6368_6169_725f_3a00;
/// How many months a vote that was lost keeps the next one away (`0x0050ccc0`).
const COOLS: u32 = 12;
/// It takes one share in so many to call for the vote (`0x005c86b8`).
const ONE_IN: i64 = 10;

/// Declared: what everybody calls the company the player founded once they left it.
const FIRST: &str = "Your First Line";

/// What becomes of the player's chair in a game.
#[derive(Debug, Clone)]
pub(super) struct Chairs {
    draws: SplitMix64,
    /// The month of the last vote that was lost.
    tried: Option<u32>,
    /// The company the player runs, once it is not the one of the map any more.
    pub own: Option<u32>,
}

impl Chairs {
    pub fn begin(seed: u64) -> Chairs {
        Chairs {
            draws: SplitMix64::new(seed ^ DRAWS),
            tried: None,
            own: None,
        }
    }

    /// Nothing before the first vote: a game without one is what it was.
    pub fn write(&self, out: &mut String) {
        if self.tried.is_none() && self.own.is_none() {
            return;
        }
        let word = |one: Option<u32>| one.map_or("never".to_string(), |one| one.to_string());
        let (tried, own) = (word(self.tried), word(self.own));
        writeln!(out, "chair {:x} {tried} {own}", self.draws.state).unwrap();
    }
}

/// What can be said of a vote for the chair of a company before it is called for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChairOutlook {
    pub shares: i64,
    /// The player's shares, which are for them, and how many it takes to ask.
    pub yours: i64,
    pub needed: i64,
    pub public: i64,
    /// How many of the public's shares are for the player, at least and at most.
    pub likely: [i64; 2],
    /// The shares of its chairman, who is against it.
    pub chairmans: i64,
}

impl Session {
    /// What a deal for the chair of another company comes to, or why it is refused.
    pub(super) fn quote_the_chair(&self, company: u32) -> Result<Quote, MoneyRefusal> {
        if self.bars().unwrap_or_default().takeover {
            return Err(MoneyRefusal::Barred);
        }
        if self.company_lost().is_some() && !self.goes_on_without_a_company() {
            return Err(MoneyRefusal::NoCompany);
        }
        let one = self.chair_outlook(company);
        let one = one.ok_or(MoneyRefusal::NoSuchCompany)?;
        if one.yours < one.needed {
            let needs = one.needed;
            return Err(MoneyRefusal::FewShares { needs });
        }
        if let Some(months) = self.chair_cools_for() {
            return Err(MoneyRefusal::VotedDown { months });
        }
        Ok(Quote {
            deal: Deal::TakeOver { company },
            shares: 0,
            price: 0,
            sum: 0,
            fee: 0,
            rate: 0.0,
            margin: false,
            left: self.purse().map_or(0, |purse| purse.cash),
        })
    }

    /// How many months the player cannot call for such a vote yet because they lost one.
    pub fn chair_cools_for(&self) -> Option<u32> {
        let tried = self.rivals.as_ref()?.chairs.tried?;
        let left = (tried + COOLS).saturating_sub(self.month());
        (left > 0).then_some(left)
    }

    /// What can be said of a vote for the chair of a company, whether the player can call for
    /// it or not.
    pub fn chair_outlook(&self, company: u32) -> Option<ChairOutlook> {
        let rivals = self.rivals.as_ref().filter(|all| all.start.deal())?;
        let one = &rivals.all[rivals.place(company as i32)?];
        let shares = i64::from(one.seat.money.as_deref()?.books().shares);
        let chairmans = one.purse().map_or(0, |purse| purse.shares);
        let public = shares - chairmans - rivals.stakes.all_in(company);
        let mood = self.mood_for_the_chair(one)?;
        Some(ChairOutlook {
            shares,
            yours: rivals.stakes.of(super::PLAYER, company),
            needed: (shares + ONE_IN - 1) / ONE_IN,
            public,
            likely: [-10, 10].map(|draw| mood.drawn(draw).votes_of(public)),
            chairmans,
        })
    }

    /// What the public thinks of the player beside the chairman it has.
    fn mood_for_the_chair(&self, one: &Rival) -> Option<Mood> {
        let theirs = one.seat.money.as_deref()?.books().performance;
        let own = match self.company_lost() {
            None => self.money.as_deref()?.books().performance,
            Some(_) => self.reputation(),
        };
        Some(Mood::for_a_chair(theirs, own))
    }

    /// Lets the holders of a company's shares vote on the player as its chairman
    /// (`0x0050c940`): the public first makes up its mind, then each player.
    pub(super) fn vote_on_the_chair(&mut self, company: u32) {
        let Some(outlook) = self.chair_outlook(company) else {
            return;
        };
        let chairman = self.chairman_of(company as i32).map(|party| party.id);
        let month = self.month();
        let place = |session: &Session| session.rivals.as_ref()?.place(company as i32);
        let Some(index) = place(self) else {
            return;
        };
        let rivals = self.rivals.as_ref();
        let mood = rivals.and_then(|rivals| self.mood_for_the_chair(&rivals.all[index]));
        let (Some(mood), Some(rivals)) = (mood, &mut self.rivals) else {
            return;
        };
        let mood = mood.drawn(rivals.chairs.draws.between(-10, 10));
        let mut held: Vec<(i32, i64)> = rivals.stakes.who_has(company);
        held.extend(chairman.map(|player| (player, outlook.chairmans)));
        // Who is short has no vote.
        held.retain(|(_, shares)| *shares > 0);
        held.sort_unstable();
        let mut players = Vec::with_capacity(held.len());
        for (player, shares) in held {
            let agrees = player == super::PLAYER || {
                Some(player) != chairman && {
                    let draws = &mut rivals.chairs.draws;
                    mood.chooses([draws.between(-20, 20), draws.between(0, 100)])
                }
            };
            players.push((rivals.name_of(player), shares, agrees));
        }
        let public = mood.votes_of(outlook.public);
        let of_players = players.iter().filter(|one| one.2).map(|one| one.1);
        let votes = public + of_players.sum::<i64>();
        let carried = carries(votes, outlook.shares);
        rivals.held.push(Vote {
            company,
            name: rivals.all[index].name.clone(),
            chair: true,
            price: 0,
            shares: outlook.shares,
            votes,
            public: [outlook.public, public],
            players,
            carried,
        });
        let vote = rivals.held.len() - 1;
        if !carried {
            rivals.chairs.tried = Some(month);
        }
        self.tell_company(CompanyNews::Voted {
            company,
            price: 0,
            carried,
            vote,
        });
        if carried {
            self.change_chairs(index);
        }
    }

    /// Lets the player run the company at a place of the list, and leaves the one they ran
    /// there without a chairman (`0x00428a30`, `0x00427c70`).
    fn change_chairs(&mut self, index: usize) {
        // What the game began with is asked of the player's place, which another gets now.
        self.boot_input_digest();
        let lost = self.lost.take();
        let reputation = self.reputation();
        self.settle_what_is_made(index);
        self.settle_what_is_built();
        self.as_rival(index, Session::settle_what_is_built);
        // The player's stations are on the ground by their own ids, and stay so.
        let mut railway = self.own_standing().cloned().unwrap_or_default();
        self.name_the_prints(&mut railway, &self.stations);
        self.grown = Some(Arc::new(railway));
        let (year, seed) = (self.present_year(), self.rules.seed);
        let Some(mut rivals) = self.rivals.take() else {
            return;
        };
        let left = rivals.own() as u32;
        let one = &mut rivals.all[index];
        let company = one.id;
        if one.seat.industry.is_none() {
            // In a game where others own none it had no list of its own.
            let own = self.industry.as_deref();
            one.seat.industry = own.map(|own| own.for_rival([0.0; 2]));
        }
        // What stands on the ground is known to the player's place alone.
        let prints = std::mem::take(&mut self.live_site.footprints);
        self.change_seats(&mut one.seat);
        self.live_site.footprints = prints;
        self.know_its_prints();
        self.names.trains = Default::default();
        self.arrivals.0.clear();

        if rivals.chairs.own.is_none() {
            // The one the player began with is named after them in the state; a map or a save
            // that has it says what it is called.
            let known = one.seat.standing.as_ref().and_then(|all| all.own.as_ref());
            let known = known.map(|own| own.name.as_str());
            let given = self.names.company.take().map(|(name, _)| name);
            let given = given.as_deref().or(known).filter(|name| !name.is_empty());
            let name = given.unwrap_or(FIRST);
            one.seat.company.name = name.to_string();
        }
        one.name.clone_from(&one.seat.company.name);
        one.id = left;
        let chairman = one.chairman.take();
        let before = one.guest.take();
        let nobody = Whose {
            company: left as i32,
            player: 0,
        };
        let leans = level::without_a_person(0.0);
        let mut guest = self.a_guest(&rivals.start, nobody, None, leans);
        if let Some(before) = &before {
            guest.numbers = std::mem::replace(&mut self.numbers, before.numbers);
        }
        one.guest = Some(Box::new(guest));

        // Cash and shares go with those who have them, and not with the company.
        let (Some(own), Some(theirs)) = (&mut self.money, &mut one.seat.money) else {
            unreachable!("both have books");
        };
        let mine = std::mem::take(theirs.purse_mut());
        let bought = rivals.stakes.of(super::PLAYER, company);
        rivals.stakes.add(super::PLAYER, company, -bought);
        rivals.stakes.add(super::PLAYER, left, mine.shares);
        let purse = Purse {
            shares: bought,
            ..mine
        };
        let was = std::mem::replace(own.purse_mut(), purse);
        if let Some((id, _)) = chairman {
            rivals.stakes.add(id, company, was.shares);
            let mut plans = Plans::begin(seed, u32::try_from(id).unwrap_or(0));
            plans.go_on_from(
                before.as_deref().and_then(|guest| guest.plans.as_ref()),
                rivals.start.seat_players(),
            );
            rivals.lone.push(Lone {
                id,
                cash: was.cash,
                held: Vec::new(),
                plans,
            });
        }

        // What the shareholders think of the player goes with them too.
        let books = theirs.books_mut();
        let standing = match lost {
            Some(_) => reputation,
            None => {
                let standing = books.standing_of_who_leaves(year);
                books.new_chairman(0, 0, year);
                standing
            }
        };
        own.books_mut().new_chairman(super::PLAYER, standing, year);
        if let Some((date, Loss::WoundUp)) = lost {
            one.ended = Some(date);
        }

        rivals.chairs.own = Some(company);
        rivals.railways.retain(|one| one.company != company);
        rivals.count_holders();
        self.rivals = Some(rivals);
        self.power.change_places(company, left);
        let whose = Whose {
            company: company as i32,
            player: super::PLAYER,
        };
        if let Some(events) = &mut self.events {
            events.standing.look_at(whose);
        }
        self.pay_by_level();
        self.own_its_industry(IndustryOwner::Player);
        self.as_rival(index, |session| {
            session.own_its_industry(IndustryOwner::Rival(left));
            session.know_ways();
            if let Some(guest) = &mut session.guest {
                // Declared: its trains have been wherever it has a way.
                guest.visited = guest.ways.joined().collect();
            }
        });
        self.show_what_stands(index);
        // Each looks for the ways of its trains by what is its own now.
        self.as_rival(index, |session| session.take_trains(None));
        self.take_trains(None);
        self.count_track();
        self.let_it_stand();
    }

    /// Founds another company for a player who has lost theirs, and gives them its chair.
    pub(in crate::session) fn found_another(&mut self, founding: Founding) {
        // As in `change_chairs`, before there are others in a game that began without.
        self.boot_input_digest();
        self.know_others();
        let (Some(date), Some(rivals)) = (self.date(), self.rivals.as_ref()) else {
            return;
        };
        let start = Arc::clone(&rivals.start);
        let last = rivals.all.iter().map(|one| one.id).max().unwrap_or(0);
        let id = last.max(start.map.player_company).max(rivals.own() as u32) + 1;
        let minutes = (date.year as i32 * 12 + i32::from(date.month) - 1) * MONTH_MINUTES;
        let mut books = Finance::founded(id, date.year as u16, minutes, &founding);
        books.chairman = 0;
        let newcomer = Newcomer {
            id,
            name: String::new(),
            books,
            chairman: None,
            cash: 0,
            own_shares: 0,
            others_shares: 0,
            leans: level::without_a_person(0.0),
        };
        let company = self.rival(&start, newcomer, date.year, Railway::default());
        if let Some(purse) = self.money.as_mut().map(|money| money.purse_mut()) {
            purse.cash -= founding.paid;
        }
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        rivals.stakes.add(super::PLAYER, id, founding.founders);
        rivals.all.push(company);
        let index = rivals.all.len() - 1;
        self.change_chairs(index);
        let day = self.day();
        self.go_through([crate::session::events::Moment::Judge {
            trigger: rt3_kit::events::scenario::Trigger::CompanyStarted,
            date: Some(date),
            day,
        }]);
    }

    /// Hands both companies what their industries earned and made up to now.
    fn settle_what_is_made(&mut self, index: usize) {
        let company = self.rivals.as_ref().map_or(0, |all| all.all[index].id);
        let earned = self.freight().map(|mut freight| {
            let own = freight.take_profits();
            (own, freight.take_rival_profit(company))
        });
        if let Some((own, theirs)) = earned {
            if own != 0.0 {
                self.note_industry_profits(own);
            }
            if theirs != 0.0 {
                self.pay_rival_industry(company, theirs);
            }
        }
        self.take_power();
    }

    /// Writes what was built to the books for good: no undo reaches back over this.
    fn settle_what_is_built(&mut self) {
        self.kept = Some(Box::new(self.settle_books()));
        self.cleared.clear();
    }

    /// The ground names the stations a company had on the map by their place there; the
    /// player's have their own ids.
    fn know_its_prints(&mut self) {
        let railway = self.own_standing().cloned().unwrap_or_default();
        for building in &railway.buildings {
            let station = self.stations.iter().find(|one| one.at == building.at);
            if let Some(station) = station {
                let prints = self.live_site.footprints.iter_mut();
                for print in prints.filter(|print| print.slot == building.slot) {
                    print.slot = station.id;
                }
            }
        }
    }

    /// Writes down whose the industries of the company in the player's place are.
    fn own_its_industry(&mut self, owner: IndustryOwner) {
        let (Some(industry), Some(carriage)) = (&self.industry, &self.carriage) else {
            return;
        };
        let mut freight = carriage.freight(self.tick);
        for works in industry.owned().keys() {
            freight.set_industry_owner(*works, owner);
        }
    }
}
