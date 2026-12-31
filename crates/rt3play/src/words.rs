//! The window's own words for what the engine refuses: a short reason a
//! player can act on, and what to do about it (P3; declared wording).

use engine::industry::IndustryRefusal;
use engine::money::MoneyRefusal;
use engine::schedule::Train;
use engine::session::{
    BuyRefusal, CargoRefusal, ChoiceRefusal, DispatchRefusal, DoubleRefusal, FoundingRefusal,
    HeadRefusal, Mishap, NameRefusal, Pace, Refusal, ReplaceRefusal, RetireRefusal,
    TakeDownRefusal, TrainStatus, UndoRefusal, WireRefusal,
};
use engine::territory::{AccessRefusal, NoRights};
use engine::track::{Refusal as TrackRefusal, StationRefusal};
use rt3_kit::trade::BuildBars;
use rt3_kit::typed::plain_name;

const EARN: &str = "Build less, or let a train earn first.";

/// A refusal's reason, and the remedy.
pub(crate) type Words = (String, String);

fn said((reason, remedy): (&str, &str)) -> Words {
    (reason.to_string(), remedy.to_string())
}

/// What a territory without rights takes: the original refers to the company's
/// detail window, which this client has not.
fn rights(none: &NoRights) -> Words {
    let remedy = match none.price {
        Some(0) => "They are free here: click Rights.".to_string(),
        Some(price) => format!(
            "They cost {}: click Rights.",
            crate::host::money(price as f64)
        ),
        None => "They are not for sale. Build elsewhere.".to_string(),
    };
    (format!("You have no rights in {}", none.name), remedy)
}

/// The map limits how much track is laid.
/// What a map keeps the company from building, said from the first day.
pub(crate) fn bars(bars: BuildBars) -> Option<String> {
    let named = [
        (bars.track, "lay track"),
        (bars.stations, "build stations"),
        (bars.trains, "buy trains"),
        (bars.replacing, "replace locomotives"),
        (bars.retiring, "retire trains"),
    ];
    let named: Vec<&str> = (named.iter())
        .filter(|(barred, _)| *barred)
        .map(|(_, what)| *what)
        .collect();
    match named.split_last() {
        Some((last, [])) => Some(format!("On this map nobody can {last}.")),
        Some((last, others)) => Some(format!(
            "On this map nobody can {} or {last}.",
            others.join(", ")
        )),
        None if bars.apart => {
            Some("On this map every new track and station must join your own.".to_string())
        }
        None => None,
    }
}

/// What is left where a map bars building.
const USE_WHAT_STANDS: &str = "Make the best of what stands.";

fn no_track_left(needed: usize, left: usize) -> Words {
    (
        format!("This map lets you lay {left} more pieces of track, and this takes {needed}"),
        "Lay less. Taking track down gives its pieces back, and the map gives more.".to_string(),
    )
}

/// Why no wire is hung, and what to do about it.
pub(crate) fn wire(refusal: &WireRefusal) -> Words {
    said(match refusal {
        WireRefusal::NothingNamed | WireRefusal::UnknownTrack => {
            ("There is no track of yours", "Point at a line of yours.")
        }
        WireRefusal::NothingBare => (
            "It is electric already",
            "Buy an electric locomotive for it.",
        ),
        WireRefusal::NotYet { since } => return no_wire_yet(*since),
        WireRefusal::Barred => ("This map lets nobody lay track", USE_WHAT_STANDS),
        WireRefusal::TooExpensive(short) => {
            let [cost, cash] = [short.cost, short.cash].map(|sum| crate::host::money(sum as f64));
            return (
                format!("It costs {cost}, and you have {cash}"),
                "Drag along a part of the line for less.".to_string(),
            );
        }
    })
}

fn no_wire_yet(since: u32) -> Words {
    (
        format!("Electric track comes in {since}"),
        "Lay plain track, and hang the wire later.".to_string(),
    )
}

/// Why no second track is laid, and what to do about it.
pub(crate) fn double(refusal: &DoubleRefusal) -> Words {
    said(match refusal {
        DoubleRefusal::NoRights(none) => return rights(none),
        DoubleRefusal::NothingNamed | DoubleRefusal::UnknownTrack => {
            ("There is no track of yours", "Point at a line of yours.")
        }
        DoubleRefusal::NothingSingle { wood: true } => (
            "A wooden bridge carries one track",
            "Take it down and build one of stone or steel.",
        ),
        DoubleRefusal::NothingSingle { wood: false } => {
            ("It has two tracks already", "Choose single track.")
        }
        DoubleRefusal::NoTrackLeft { needed, left } => return no_track_left(*needed, *left),
        DoubleRefusal::Barred => ("This map lets nobody lay track", USE_WHAT_STANDS),
        DoubleRefusal::TooExpensive(short) => {
            let [cost, cash] = [short.cost, short.cash].map(|sum| crate::host::money(sum as f64));
            return (
                format!("It costs {cost}, and you have {cash}"),
                "Drag along a part of the line for less.".to_string(),
            );
        }
    })
}

pub(crate) fn station(refusal: &StationRefusal) -> Words {
    said(match refusal {
        StationRefusal::NoRights(none) => return rights(none),
        StationRefusal::BadPlacement | StationRefusal::OutsideMap => {
            ("Off the map", "Move the pointer onto the map.")
        }
        StationRefusal::InWater => ("In the water", "Choose dry ground."),
        StationRefusal::OverlapsBuilding { .. } => {
            ("A building is in the way", "Choose a site beside it.")
        }
        StationRefusal::OverlapsStation { .. } => {
            ("A station is in the way", "Choose a site beside it.")
        }
        StationRefusal::OverlapsTrack { .. } => {
            ("Track is in the way", "Choose a site clear of the track.")
        }
        StationRefusal::OverlapsOthersTrack { owner } => {
            return (
                format!("The track of {owner} is in the way"),
                "Choose a site clear of it.".to_string(),
            )
        }
        StationRefusal::NotOnTrack => ("No track there", "Point at your track."),
        StationRefusal::NearAnother => (
            "Too close to a station, a junction or another tower",
            "Point farther along the track.",
        ),
        StationRefusal::TooSteep => ("Too steep for a tower", "Point at more level track."),
        StationRefusal::NoServices => (
            "Not in this railway",
            "Every station serves its trains, as when it was begun.",
        ),
        StationRefusal::TrackRaised => (
            "The track is off the ground there",
            "Point at track away from the bridge.",
        ),
        StationRefusal::NoTrackLeft { needed, left } => return no_track_left(*needed, *left),
        StationRefusal::MustJoin => (
            "On this map every new track and station must join your own",
            "Lay track there from your railway, then put the station on it.",
        ),
        StationRefusal::Barred => ("This map lets nobody build stations", USE_WHAT_STANDS),
        StationRefusal::NoSuchStation { .. } => {
            ("That is no station of yours", "Pick one of yours.")
        }
        StationRefusal::NotLarger => ("The station is that large already", "Pick a larger size."),
        StationRefusal::TooExpensive(_) => ("You cannot pay for it", EARN),
    })
}

pub(crate) fn track(refusal: &TrackRefusal) -> Words {
    const AGAIN: &str = "Cancel and lay the path again.";
    said(match refusal {
        TrackRefusal::NoRights(none) => return rights(none),
        TrackRefusal::OutsideMap { .. } => ("Off the map", "Turn back toward the map."),
        TrackRefusal::InWater { point: 0 } => ("In the water", "Start on dry ground."),
        TrackRefusal::InWater { .. } => (
            "In the water",
            "Go on to the far bank, or turn back to dry ground.",
        ),
        TrackRefusal::OpenWater { .. } => (
            "No bridge crosses open water yet",
            "Go round by land or over a river, or wait for the bridges of 1895.",
        ),
        TrackRefusal::BridgeNotYet { since } => {
            return (
                format!("Steel bridges come in {since}"),
                "Choose Wood or Stone.".to_string(),
            )
        }
        TrackRefusal::WireNotYet { since } => return no_wire_yet(*since),
        TrackRefusal::NoTrackLeft { needed, left } => return no_track_left(*needed, *left),
        TrackRefusal::Barred => ("This map lets nobody lay track", USE_WHAT_STANDS),
        TrackRefusal::CrossesFootprint { .. } => (
            "A building or station is in the way",
            "Go round it, or cancel.",
        ),
        TrackRefusal::TooSharp { .. } => ("The turn is too sharp", "Widen the turn, or cancel."),
        TrackRefusal::TooSteep { .. } => (
            "The ground is too steep there",
            "Lead the line round the slope, or set Tunnels so that it bores one.",
        ),
        TrackRefusal::TooShort { .. } => ("The path is too short", "Add a point farther on."),
        TrackRefusal::TooLong { .. } => ("The stretch is too long", "Add a point nearer."),
        TrackRefusal::SelfOverlap { .. } => ("The path crosses itself", AGAIN),
        TrackRefusal::LoopUnsupported => ("A station cannot join itself", AGAIN),
        TrackRefusal::Unconnected => (
            "Track must join your railway",
            "Start or end on your track or a station.",
        ),
        TrackRefusal::JunctionUnsupported { .. } => (
            "Track cannot branch here",
            "Start from track you built, or from a track end.",
        ),
        TrackRefusal::OverTrack { .. } => (
            "There is track there already",
            "Lead the new track away from it.",
        ),
        TrackRefusal::OthersTrack { owner, .. } => {
            return (
                format!("That is the track of {owner}"),
                "You can cross it, but not join it or lie along it.".to_string(),
            )
        }
        TrackRefusal::JoinMismatch { .. } => ("The join does not fit", AGAIN),
        TrackRefusal::TooExpensive(_) => ("You cannot pay for it", EARN),
    })
}

const STORM: &str = "a storm slows every train";

/// How fast a train goes, and why no faster. `None` while it stands at a stop.
pub(crate) fn pace(pace: &Pace, train: &TrainStatus) -> Option<String> {
    if let Some(trouble) = pace.trouble {
        return Some(match trouble.crash {
            true => "It has crashed, and is lost.".to_string(),
            false => "It has broken down. Repairs take a month.".to_string(),
        });
    }
    if pace.served {
        return Some("It takes on water, sand and oil.".to_string());
    }
    if train.waiting || train.stopped || train.trip.is_none_or(Train::dwelling) {
        return None;
    }
    // What takes most of its speed, each against what there is without it.
    let steam_is_dry = pace.water <= 0.0;
    let parts = [
        (pace.level / pace.top, "its cars are heavy for it"),
        (pace.pulled / pace.level, "it climbs"),
        (1.0 - pace.bends, "the track bends"),
        (pace.deck, "it is on a bridge"),
        (if steam_is_dry { 0.5 } else { 1.0 }, "it is out of water"),
        (pace.weather, STORM),
    ];
    let least = parts.iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
    let slow = least.0 < 0.95;
    let reach = if steam_is_dry {
        pace.reach / 2.0
    } else {
        pace.reach
    };
    let why = match (pace.speed < 0.9 * reach, slow) {
        (true, true) => format!("it gathers speed, and {}", least.1),
        (true, false) => "it gathers speed".to_string(),
        (false, true) => least.1.to_string(),
        (false, false) => "that is all it can do".to_string(),
    };
    // It is said beside whatever slows the train more.
    let storm = match pace.weather < 1.0 && least.1 != STORM {
        true => " A storm slows every train by a fifth.",
        false => "",
    };
    Some(format!(
        "{:.0} of {:.0} miles an hour: {why}.{storm}",
        pace.speed, pace.top
    ))
}

pub(crate) fn mishap(mishap: &Mishap) -> String {
    match mishap.crash {
        true => format!("Train {} has crashed and is lost.", mishap.train),
        false => format!("Train {} has broken down for a month.", mishap.train),
    }
}

pub(crate) fn dispatch(refusal: &DispatchRefusal) -> Words {
    said(match refusal {
        DispatchRefusal::NoRights(none) => return rights(none),
        DispatchRefusal::UnknownTrain { .. } => ("No train is chosen", "Buy a train first."),
        DispatchRefusal::TooFewStops { count: 0 } => {
            ("The route needs two stops", "Add the first stop.")
        }
        DispatchRefusal::TooFewStops { .. } => ("The route needs two stops", "Add a second stop."),
        DispatchRefusal::StopNotOnChain { .. } => (
            "A stop has no track",
            "Remove the stop that is not on the track.",
        ),
        DispatchRefusal::StopsOnDifferentChains { .. } => (
            "No track joins the stops",
            "Remove the stop on the other line.",
        ),
        DispatchRefusal::RepeatedStop { .. } => {
            ("A stop is listed twice", "Remove the repeated stop.")
        }
        DispatchRefusal::NoElectricTrack => (
            "A part of the way has no wire",
            "An electric locomotive needs one. Choose other stops, or a steam or diesel one.",
        ),
    })
}

pub(crate) fn refusal(refusal: &Refusal) -> Words {
    said(match refusal {
        Refusal::Station(reason) => return station(reason),
        Refusal::Track(reason) => return track(reason),
        Refusal::Wire(reason) => return wire(reason),
        Refusal::Dispatch(reason) => return dispatch(reason),
        Refusal::Undo(UndoRefusal::NothingToRemove) => ("There is nothing to undo", ""),
        Refusal::Undo(UndoRefusal::TrainOnTrack { .. }) => (
            "Your train runs on that track",
            "Track and stations a train needs stay.",
        ),
        Refusal::Buy(BuyRefusal::TooExpensive(_)) => ("You cannot pay for the train", EARN),
        Refusal::Buy(BuyRefusal::Barred) => ("This map lets nobody buy trains", USE_WHAT_STANDS),
        Refusal::Buy(BuyRefusal::NotOnSale) => (
            "That locomotive is not on sale",
            "Choose one from the list.",
        ),
        Refusal::Buy(BuyRefusal::NoElectricTrack) => (
            "It needs electric track",
            "Choose one that runs by steam or diesel.",
        ),
        Refusal::Buy(_) => ("That train cannot be bought", ""),
        Refusal::Replace(ReplaceRefusal::Buy(reason)) => match reason {
            BuyRefusal::TooExpensive(_) => ("You cannot pay for that locomotive", EARN),
            other => return self::refusal(&Refusal::Buy(other.clone())),
        },
        Refusal::Retire(RetireRefusal::Barred) => {
            ("This map lets nobody retire trains", USE_WHAT_STANDS)
        }
        Refusal::Replace(ReplaceRefusal::Barred) => {
            ("This map lets nobody replace locomotives", USE_WHAT_STANDS)
        }
        Refusal::Replace(ReplaceRefusal::BrokenDown { .. }) => (
            "The train is broken down",
            "Its locomotive can be replaced once it runs again.",
        ),
        Refusal::Replace(ReplaceRefusal::NoElectricTrack) => (
            "Not all of this train's way is electric track",
            "Choose one that runs by steam or diesel.",
        ),
        Refusal::Replace(_) => ("That locomotive cannot be replaced", ""),
        Refusal::Access(reason) => return access(reason),
        Refusal::Industry(reason) => return industry(reason),
        Refusal::Money(reason) => return deal(reason),
        Refusal::NoCompany => (
            "You have no company any more",
            "Without one you cannot build or run trains.",
        ),
        Refusal::Choice(ChoiceRefusal::Open { .. }) => (
            "You are asked something",
            "Answer it first: the clock waits for you.",
        ),
        Refusal::Choice(_) => ("Nothing is asked now", ""),
        Refusal::TakeDown(reason) => return take_down(reason),
        Refusal::Double(reason) => return double(reason),
        Refusal::Retire(_) => ("There is no such train", ""),
        Refusal::Sandbox(_) => ("This is no sandbox", ""),
        Refusal::Founding(reason) => {
            return said(match reason {
                FoundingRefusal::TooLate => (
                    "Your company is founded",
                    "How is said before anything else in a game.",
                ),
                FoundingRefusal::NotOffered { .. } => ("Nobody offers that sum", ""),
                FoundingRefusal::Name(_) => ("The name cannot be written", "Take another."),
                FoundingRefusal::NameTaken => ("Another company has that name", "Take another."),
                FoundingRefusal::NoSuchEmblem { .. } => ("There is no such emblem", ""),
            })
        }
        Refusal::Head(reason) => {
            return said(match reason {
                HeadRefusal::OneTrain | HeadRefusal::UnknownTrain { .. } => {
                    ("There is no such train", "")
                }
                HeadRefusal::NoStops => ("It has no stops yet", "Give it some first."),
                HeadRefusal::UnknownStop { .. } => ("It has no such stop", ""),
                HeadRefusal::BoundForIt => ("It goes there already", ""),
                HeadRefusal::StandsThere => ("It stands there", ""),
                HeadRefusal::NoWay => ("No way leads there from where it is", ""),
            })
        }
        Refusal::Name(reason) => {
            return said(match reason {
                NameRefusal::OneTrain | NameRefusal::UnknownTrain { .. } => {
                    ("There is no such train", "")
                }
                NameRefusal::UnknownStation { .. } => ("There is no such station of yours", ""),
                NameRefusal::TooLong { .. } => ("The name is too long", "30 letters are the most."),
                NameRefusal::Unwritable => ("The name cannot be written", "Take other letters."),
                NameRefusal::Number => (
                    "A number alone is no name",
                    "It would be taken for another train.",
                ),
            })
        }
        Refusal::Cargo(reason) => return cargo(reason),
        Refusal::HorizonNotRaised { .. } => ("The horizon cannot be lowered", ""),
    })
}

/// Why something is not taken down, and what to do about it.
pub(crate) fn take_down(refusal: &TakeDownRefusal) -> Words {
    let name = |label: &str| label.strip_suffix(" Station").unwrap_or(label).to_string();
    said(match refusal {
        TakeDownRefusal::Barred => (
            "This scenario does not allow the bulldozer",
            "What stands stays.",
        ),
        TakeDownRefusal::NothingNamed | TakeDownRefusal::UnknownTrack => {
            ("There is no track of yours", "Point at a line of yours.")
        }
        TakeDownRefusal::BuildingOwned { name, .. } => {
            return (
                format!("A company owns the {name}"),
                "Build round it.".to_string(),
            )
        }
        TakeDownRefusal::UnknownStation { .. }
        | TakeDownRefusal::UnknownBuilding { .. }
        | TakeDownRefusal::UnknownService { .. } => ("Nothing of yours stands there", ""),
        TakeDownRefusal::StationThere { label, .. } => {
            return (
                format!("The station {} stands at that track", name(label)),
                "Take down the station first, if its track is to go too.".to_string(),
            )
        }
        TakeDownRefusal::ServiceThere { name, .. } => {
            return (
                format!("{name} stands at that track"),
                "Take it down first, if the track is to go too.".to_string(),
            )
        }
        TakeDownRefusal::TrainOnTrack { train } => {
            return (
                format!("Train {train} is on that track or close to it"),
                "Let the clock run until it has gone by.".to_string(),
            )
        }
        TakeDownRefusal::TooExpensive(short) => {
            let sum = |sum: i64| crate::host::money(sum as f64);
            return (
                format!(
                    "It costs {} to take down, and you have {}",
                    sum(short.cost),
                    sum(short.cash)
                ),
                "Choose less, or let a train earn first.".to_string(),
            );
        }
    })
}

/// Why a train does not take on what was chosen.
pub(crate) fn cargo(refusal: &CargoRefusal) -> Words {
    said(match refusal {
        CargoRefusal::GoodsAlone => (
            "Trains carry goods alone in this game",
            "They take what gains most.",
        ),
        CargoRefusal::UnknownTrain { .. } => ("There is no such train", "Buy one first."),
        CargoRefusal::NoStop { .. } => ("The train does not stop there", "Give it new stops."),
        CargoRefusal::NothingNamed => ("No cargo is chosen", "Choose at least one."),
        CargoRefusal::TooManyCars => ("A train has eight cars at the most", "Take one out first."),
        CargoRefusal::NoWaiting => (
            "Trains leave with what they have in this game",
            "Begin a new one to have them wait.",
        ),
        CargoRefusal::TooFewCars { cars } => {
            return (
                format!("The train takes {cars} cars at the most"),
                "Choose fewer.".to_string(),
            )
        }
        CargoRefusal::NotTraded { cargo } => {
            return (
                format!("Nobody makes {} here now", plain_name(cargo).to_lowercase()),
                "Choose another.".to_string(),
            )
        }
    })
}

fn access(refusal: &AccessRefusal) -> Words {
    let (reason, remedy) = match refusal {
        AccessRefusal::UnknownTerritory { .. } => {
            ("There is no such territory".to_string(), String::new())
        }
        AccessRefusal::HasAccess { name } => {
            (format!("You may build in {name} already"), String::new())
        }
        AccessRefusal::NotForSale { name } => (
            format!("The rights in {name} are not for sale"),
            String::new(),
        ),
        AccessRefusal::TooExpensive { name, .. } => (
            format!("You cannot pay for the rights in {name}"),
            EARN.to_string(),
        ),
    };
    (reason, remedy)
}

/// Why a deal with bonds or shares is refused, and what to do about it.
pub(crate) fn deal(refusal: &MoneyRefusal) -> Words {
    let sum = |sum: i64| crate::host::money(sum as f64);
    said(match refusal {
        MoneyRefusal::NotInThisGame => ("This game has no bonds or shares", "New games have."),
        MoneyRefusal::Barred => (
            "This scenario does not allow it",
            "Earn with trains and industry instead.",
        ),
        MoneyRefusal::ManyBonds => (
            "The company has twenty bonds, and no more are given",
            "Repay one first.",
        ),
        MoneyRefusal::PoorCredit { rating } => {
            return (
                format!("Nobody lends to the company: its credit is {rating} of 10"),
                "It takes 5. Steady earnings, more shares and less debt raise it.".to_string(),
            )
        }
        MoneyRefusal::NoSuchBond => ("There is no such bond", ""),
        MoneyRefusal::CompanyShort(short) => {
            return (
                format!(
                    "It costs {}, and the company has {}",
                    sum(short.cost),
                    sum(short.cash)
                ),
                "Let a train earn first.".to_string(),
            )
        }
        MoneyRefusal::WeakPrice { price } => {
            return (
                format!("Nobody sells shares that bring only ${price}"),
                "It takes $5. Earn more, and the price rises.".to_string(),
            )
        }
        MoneyRefusal::IssuedTwice => (
            "The company sold new shares twice within a year",
            "Wait until a year has gone since the first of them.",
        ),
        MoneyRefusal::NonePublic => ("Nobody else has any shares", "They are all yours."),
        MoneyRefusal::LastShares => ("The last shares cannot be bought back", ""),
        MoneyRefusal::HighDividend { most } => {
            return (
                format!(
                    "The board allows {} a share at most",
                    crate::host::cents(*most)
                ),
                "It looks at the profit, the cash and the price of the shares.".to_string(),
            )
        }
        MoneyRefusal::BankruptBefore { until } => {
            return (
                "The company was bankrupt not long ago".to_string(),
                format!("It can be again from {until} on."),
            )
        }
        MoneyRefusal::NoLosses => (
            "No judge allows it yet",
            "It takes two whole years of losses, one after the other.",
        ),
        MoneyRefusal::BadLot { most } => {
            return (
                "Shares change hands by the thousand".to_string(),
                format!("Take {most} at most at once."),
            )
        }
        MoneyRefusal::NoneHeld => ("You have no shares to sell", "Buy some first."),
        MoneyRefusal::ShortBarred => (
            "This scenario lets nobody sell shares they do not have",
            "Buy some first.",
        ),
        MoneyRefusal::ShortFull => (
            "Too many of these shares are sold short already",
            "It is at most half of what the public has.",
        ),
        MoneyRefusal::ShortTooCheap { least } => {
            return (
                "These shares are too cheap to sell short".to_string(),
                format!("Nobody lends you any under ${least}."),
            )
        }
        MoneyRefusal::PlayerShort(short) => {
            return (
                format!(
                    "They cost {}, and you can spend {}",
                    sum(short.cost),
                    sum(short.cash.max(0))
                ),
                "Your salary and dividends add to it, and so does a better price.".to_string(),
            )
        }
        MoneyRefusal::NoSuchCompany => (
            "There is nothing left to buy",
            "The button with the people lists every company.",
        ),
        MoneyRefusal::FewShares { needs } => {
            return (
                format!(
                    "It takes {} of its shares to ask",
                    crate::host::count(*needs)
                ),
                "That is one in ten. Buy some more first.".to_string(),
            )
        }
        MoneyRefusal::VotedDown { months } => {
            return (
                "You lost such a vote not long ago".to_string(),
                match months {
                    1 => "You can ask again next month.".to_string(),
                    _ => format!("You can ask again in {months} months."),
                },
            )
        }
        MoneyRefusal::CoolingOff { months } => {
            return (
                "Your last offer was voted down".to_string(),
                match months {
                    1 => "Your bankers let you ask again next month.".to_string(),
                    _ => format!("Your bankers let you ask again in {months} months."),
                },
            )
        }
        MoneyRefusal::OfferOutOfRange { least, most } => {
            return (
                format!("The offer has to be from ${least} to ${most} a share"),
                "That is from the price of today to twice as much.".to_string(),
            )
        }
        MoneyRefusal::NoCompany => (
            "You have no company any more",
            "You can still sell your shares.",
        ),
        MoneyRefusal::MarginBarred(short) => {
            return (
                format!(
                    "They cost {}, and you have {}",
                    sum(short.cost),
                    sum(short.cash)
                ),
                "This scenario lets nobody buy with borrowed money.".to_string(),
            )
        }
    })
}

/// Why an industry is not bought, built or sold, and what to do about it.
pub(crate) fn industry(refusal: &IndustryRefusal) -> Words {
    said(match refusal {
        IndustryRefusal::NotInThisGame => ("Nobody owns industry in this game", ""),
        IndustryRefusal::BuildingBarred => (
            "No company may build industry in this scenario",
            "Carry what the towns make.",
        ),
        IndustryRefusal::BuyingBarred => (
            "No company may buy industry in this scenario",
            "Carry what it makes.",
        ),
        IndustryRefusal::UnknownIndustry { .. } => ("There is no such industry", ""),
        IndustryRefusal::NotForSale { name } => {
            return (
                format!("The {} is not for sale", name.to_lowercase()),
                String::new(),
            )
        }
        IndustryRefusal::AlreadyOwned { name } => {
            return (
                format!("The {} is yours already", name.to_lowercase()),
                String::new(),
            )
        }
        IndustryRefusal::NotOwned { name } => {
            return (
                format!("The {} is not yours", name.to_lowercase()),
                String::new(),
            )
        }
        IndustryRefusal::NoUpgrade { name } => {
            return (
                format!("The {} has no upgrade", name.to_lowercase()),
                String::new(),
            )
        }
        IndustryRefusal::AlreadyUpgraded { name } => {
            return (
                format!("The {} has its upgrade already", name.to_lowercase()),
                String::new(),
            )
        }
        IndustryRefusal::UnknownType { .. } => ("No company builds that", "Choose another."),
        IndustryRefusal::NotOffered { name } => {
            return (
                format!("This scenario has no {}", name.to_lowercase()),
                "Choose another.".to_string(),
            )
        }
        IndustryRefusal::NotYet { name, year } => {
            return (
                format!("Nobody builds a {} before {year}", name.to_lowercase()),
                "Choose another.".to_string(),
            )
        }
        IndustryRefusal::BadPlacement | IndustryRefusal::OutsideMap => {
            ("Off the map", "Move the pointer onto the map.")
        }
        IndustryRefusal::InWater => ("In the water", "Choose dry ground."),
        IndustryRefusal::NoRights(none) => return rights(none),
        IndustryRefusal::TooSteep => ("The ground is too steep", "Choose level ground."),
        IndustryRefusal::InTheWay { what } => {
            return (
                format!("{} is in the way", crate::host::capital(what)),
                "Choose a site beside it.".to_string(),
            )
        }
        IndustryRefusal::TooExpensive { short, .. } => {
            return (
                format!(
                    "It costs {}, and you have {}",
                    crate::host::money(short.cost as f64),
                    crate::host::money(short.cash as f64)
                ),
                EARN.to_string(),
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_track_that_is_too_dear_says_the_price() {
        let short = engine::prices::Shortfall {
            cost: 612_000,
            cash: 468_000,
        };
        let (reason, remedy) = double(&DoubleRefusal::TooExpensive(short));
        assert_eq!(reason, "It costs $612K, and you have $468K");
        assert_eq!(remedy, "Drag along a part of the line for less.");
    }
}
