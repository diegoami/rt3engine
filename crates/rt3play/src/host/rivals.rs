//! What the window says of the other companies on a map (#429): the list of all companies,
//! what each has, and whose train or track the pointer is on.

use client_core::session_scene::rivals_train;
use client_core::view::ZoomLevel;
use client_core::WorldPoint;
use engine::money::Deal;
use engine::session::RivalView;
use engine::track::{distance, nearest_on_segment};
use rt3_kit::rivals;
use rt3_kit::typed::plain_name;

use super::standing::of;
use super::{capital, money, train_state, SessionHost};
use crate::railway::{BankPage, BankView, CompanyCounts, CompanyRow, Step};

/// How near a train the pointer has to be, in pixels and at least in world units.
const NEAR: (f64, f64) = (10.0, 30.0);

/// What a company has, in a row.
fn about(has: CompanyCounts) -> String {
    let CompanyCounts {
        trains,
        stations,
        miles,
        share,
    } = has;
    let mut words = format!(
        "{}, {}, {}",
        of(trains, "train"),
        of(stations, "station"),
        of(miles, "mile")
    );
    if let Some(price) = share {
        words.push_str(&format!("; ${price} a share"));
    }
    words
}

/// The name in the map of a chairman whom the game is to draw.
const UNASSIGNED: &str = "Unassigned";
/// The seat that the player has.
const OWN_SEAT: i32 = 1;

/// A number whose bits all hang on all of another's (the finaliser of SplitMix64).
fn mixed(number: u64) -> u64 {
    let mut z = number.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl SessionHost {
    /// Tells the host whether the window lists the companies: they are read only then.
    pub fn read_companies(&mut self, listed: bool) {
        self.companies = listed;
    }

    /// The rows of the list: the player's company first.
    pub(super) fn company_rows(&self) -> Vec<CompanyRow> {
        if !self.companies {
            return Vec::new();
        }
        let session = &self.session;
        let own = session.railways().and_then(|all| all.own.as_ref());
        let mut rows = vec![CompanyRow {
            id: None,
            name: match own {
                _ if session.runs_another() => format!("{}, yours", session.player().name),
                Some(own) => format!("{}, yours", own.name),
                None => match session.company_name() {
                    Some(name) => format!("{name}, yours"),
                    None => self.own_name(),
                },
            },
            about: String::new(),
            counts: Some(CompanyCounts {
                trains: session.trains().len(),
                stations: session.built_stations().len(),
                miles: session.track_count(None).pieces / 2,
                share: session.share_price(),
            }),
        }];
        rows.extend(session.rivals().into_iter().map(|one| CompanyRow {
            id: Some(one.id),
            name: one.name.to_string(),
            about: match one.ended {
                None => String::new(),
                Some(date) if one.bought => format!("Bought by you in {date}"),
                Some(date) if one.miles > 0 => {
                    format!("Wound up in {date}; its track stands idle")
                }
                Some(date) => format!("Wound up in {date}"),
            },
            counts: one.ended.is_none().then_some(CompanyCounts {
                trains: one.trains.len(),
                stations: one.stations.len(),
                miles: self.miles_of(&one),
                share: Some(one.share_price),
            }),
        }));
        for row in &mut rows {
            if let Some(counts) = row.counts {
                row.about = about(counts);
            }
        }
        rows
    }

    /// The miles of track another company has, cut as the original does, where the engine
    /// counts half a mile as one.
    pub(super) fn miles_of(&self, one: &RivalView) -> usize {
        let mut railways = self.session.others().iter();
        let railway = railways.find(|railway| railway.company == one.id);
        railway.map_or(one.miles, |railway| railway.count().pieces / 2)
    }

    pub(super) fn rival(&self, company: u32) -> Option<RivalView<'_>> {
        let mut all = self.session.rivals().into_iter();
        all.find(|one| one.id == company)
    }

    /// Who runs another company. The original draws a character for a seat of the map that has
    /// none, from those its maker checked. Here that is a name to show and nothing else: the
    /// same one for the same game.
    pub(super) fn chairman(&self, one: &RivalView) -> Option<String> {
        let name = one.chairman?;
        if name != UNASSIGNED {
            return Some(name.to_string());
        }
        // The one whose traits they have, in a game that drew them.
        let known = one.character.filter(|one| *one != 0);
        let character = known.or_else(|| self.drawn(one.player?));
        let name = character.and_then(|character| self.character_name(character));
        name.or_else(|| Some("A chairman".to_string()))
    }

    fn character_name(&self, character: u8) -> Option<String> {
        let id = rivals::CHARACTER_NAMES + i64::from(character);
        self.skin.as_ref().and_then(|skin| skin.string(id))
    }

    /// Whose portrait another company's chairman has: that of their character, or of the one
    /// whose name they bear. Nought is a shadow.
    pub(super) fn face_of(&self, one: &RivalView) -> u8 {
        let known = one.character.filter(|one| *one != 0);
        let named = || match one.chairman {
            None | Some(UNASSIGNED) => self.drawn(one.player?),
            Some(name) => (1..rivals::CHARACTERS as u8)
                .find(|character| self.character_name(*character).as_deref() == Some(name)),
        };
        known.or_else(named).unwrap_or(0)
    }

    /// The player's own portrait, by the same rule.
    pub(super) fn own_face(&self) -> u8 {
        let known = self.session.own_character().filter(|one| *one != 0);
        known.or_else(|| self.drawn(OWN_SEAT)).unwrap_or(0)
    }

    /// The character that is drawn for a seat without one.
    fn drawn(&self, player: i32) -> Option<u8> {
        let map = self.assets.as_ref().map(|all| all.map.as_slice());
        let mut pool = rivals::pool(map.unwrap_or_default());
        if pool.is_empty() {
            return None;
        }
        // The number of the game sorts them.
        let seed = self.session.seed();
        pool.sort_by_key(|character| mixed(seed ^ (u64::from(*character) << 32)));
        Some(pool[player.unsigned_abs() as usize % pool.len()])
    }

    /// What another company has, owes and earns.
    pub(super) fn rivals_page(&self, company: u32) -> Option<BankView> {
        let one = self.rival(company)?;
        let year = self.session.date()?.year;
        let row = |what: &str, sum: String| [what.to_string(), sum];
        let books = &one.books;
        let find = (one.miles > 0).then(|| (Step::Find(company), "Go there".to_string()));
        let steps: Vec<(Step, String)> = find.into_iter().collect();
        if let Some(date) = one.ended {
            if one.bought {
                return Some(BankView {
                    title: one.name.to_string(),
                    rows: vec![row("Yours since", date.to_string())],
                    words: vec!["Your company bought it. All it had is yours.".to_string()],
                    steps,
                    face: None,
                });
            }
            let price = self.session.price_of_what_is_left(company);
            let deals = self.session.deals_in_others();
            let stands = match one.miles {
                0 => "Nothing of it is left.".to_string(),
                miles => format!(
                    "Its {} of track and its stations stand idle. You can lay track across them{}",
                    of(miles, "mile"),
                    match deals {
                        true => ", and your company can buy them.",
                        false => ", and in this version nobody can buy them.",
                    }
                ),
            };
            let mut rows = vec![row("Wound up in", date.to_string())];
            let mut steps = steps;
            if let Some(price) = price {
                rows.push(row("Its track and stations cost", money(price as f64)));
                rows.push(row("Your company has in cash", {
                    money(self.session.player().cash)
                }));
                let buy = Deal::BuyRailway { company };
                steps.push((Step::Deal(buy), "Buy them".to_string()));
            }
            return Some(BankView {
                title: one.name.to_string(),
                rows,
                words: vec![format!(
                    "Its trains are gone, and its shares are worth nothing. {stands}"
                )],
                steps,
                face: None,
            });
        }
        let earned = |year: u32, sum: f64| {
            let made = if sum < 0.0 { "Lost" } else { "Earned" };
            row(&format!("{made} in {year}"), money(sum.abs()))
        };
        let mut rows = vec![
            row(
                "Run by",
                self.chairman(&one)
                    .unwrap_or_else(|| "Its board".to_string()),
            ),
            row(
                "Trains, stations, miles of track",
                format!(
                    "{}, {}, {}",
                    one.trains.len(),
                    one.stations.len(),
                    self.miles_of(&one)
                ),
            ),
            row("Loads hauled this year", format!("{:.0}", one.loads)),
            row("Cash", money(books.cash())),
            row("Owed on bonds", money(books.debt())),
            row(
                "Worth, less what it owes",
                money(books.book_value(0).unwrap_or(0.0)),
            ),
            earned(year, books.profit(0).unwrap_or(0.0)),
        ];
        let last = books.profit(1).filter(|_| {
            let start = self.session.scenario_start();
            start.is_some_and(|start| year > start.year)
        });
        rows.extend(last.map(|sum| earned(year - 1, sum)));
        rows.push(row("Price of a share", format!("${}", one.share_price)));
        let mut steps = steps;
        if self.session.deals_in_others() {
            let price = u32::try_from(one.share_price).unwrap_or(1);
            // What a first offer stands at: half as much again, which half the public may take.
            let offer = price + price / 2;
            steps.push((Step::Page(BankPage::Stock(company)), "Shares".to_string()));
            steps.push((
                Step::Page(BankPage::Offer(company, offer.max(1))),
                "Buy it".to_string(),
            ));
            if !self.session.bars().unwrap_or_default().takeover {
                let vote = Deal::TakeOver { company };
                steps.push((Step::Deal(vote), "Run it".to_string()));
            }
        }
        Some(BankView {
            title: one.name.to_string(),
            rows,
            words: Vec::new(),
            steps,
            face: Some(self.face_of(&one)),
        })
    }

    /// Moves the view to a company's railway: to its first station, or to its track.
    pub fn find_company(&mut self, company: u32) {
        let station = self
            .rival(company)
            .and_then(|one| one.stations.first().map(|station| station.at));
        let track = || {
            let railways = self.session.others().iter();
            let mut own = railways.filter(|one| one.company == company);
            let line = own.find_map(|one| one.lines.first())?;
            line.points().get(line.points().len() / 2).copied()
        };
        if let Some(at) = station.or_else(track) {
            self.following = false;
            self.look_closely(at, ZoomLevel::Game);
        }
    }

    /// The words beside the pointer on a train of another company's.
    pub(super) fn rivals_train_note(&self, at: WorldPoint) -> Option<Vec<String>> {
        let reach = (NEAR.0 * self.core.view().world_per_px()).max(NEAR.1);
        let ends = self.train_ends().into_iter();
        let near = ends.filter_map(|(id, [head, back])| {
            let away = distance(nearest_on_segment(at, head, back), at);
            Some((rivals_train(id)?, away))
        });
        let near = near.filter(|(_, away)| *away <= reach);
        let ((company, id), _) = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
        let one = self.rival(company)?;
        let train = one.trains.iter().find(|train| train.id == id)?;
        let aboard = self.session.aboard_of(company, id);
        let cargo = match aboard.iter().max_by(|a, b| a.loads.total_cmp(&b.loads)) {
            None => "It carries nothing".to_string(),
            Some(most) => {
                let loads: f64 = aboard.iter().map(|line| line.loads).sum();
                let more = if aboard.len() > 1 {
                    " and other goods"
                } else {
                    ""
                };
                let cargo = plain_name(&most.cargo).to_lowercase();
                format!("It carries {loads:.0} loads: {cargo}{more}")
            }
        };
        Some(vec![
            format!("A train of {}", one.name),
            capital(&train_state(&self.session, train)),
            cargo,
        ])
    }

    /// What becomes of a company's railway, for the words beside the pointer on it.
    pub(super) fn whose_words(&self, company: u32) -> String {
        match self.rival(company) {
            None => "Nobody runs it in this version".to_string(),
            Some(one) => match one.ended {
                Some(date) => format!("Wound up in {date}: nobody runs it"),
                None if one.trains.is_empty() => "It has no train yet".to_string(),
                None => format!("{} on it", capital(&of(one.trains.len(), "train"))),
            },
        }
    }
}
