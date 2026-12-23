//! The window's own words for what the engine refuses: a short reason a
//! player can act on, and what to do about it (P3; declared wording).

use engine::industry::IndustryRefusal;
use engine::session::{
    BuyRefusal, CargoRefusal, ChoiceRefusal, DispatchRefusal, Refusal, UndoRefusal,
};
use engine::territory::{AccessRefusal, NoRights};
use engine::track::{Refusal as TrackRefusal, StationRefusal};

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
        StationRefusal::NotOnTrack => ("No track there", "Point at your track."),
        StationRefusal::TrackRaised => (
            "The track is off the ground there",
            "Point at track away from the bridge.",
        ),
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
        TrackRefusal::CrossesFootprint { .. } => (
            "A building or station is in the way",
            "Go round it, or cancel.",
        ),
        TrackRefusal::TooSharp { .. } => ("The turn is too sharp", "Widen the turn, or cancel."),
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
        TrackRefusal::JoinMismatch { .. } => ("The join does not fit", AGAIN),
        TrackRefusal::TooExpensive(_) => ("You cannot pay for it", EARN),
    })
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
    })
}

pub(crate) fn refusal(refusal: &Refusal) -> Words {
    said(match refusal {
        Refusal::Station(reason) => return station(reason),
        Refusal::Track(reason) => return track(reason),
        Refusal::Dispatch(reason) => return dispatch(reason),
        Refusal::Undo(UndoRefusal::NothingToRemove) => ("There is nothing to undo", ""),
        Refusal::Undo(UndoRefusal::TrainOnTrack { .. }) => (
            "Your train runs on that track",
            "Track and stations a train needs stay.",
        ),
        Refusal::Buy(BuyRefusal::TooExpensive(_)) => ("You cannot pay for the train", EARN),
        Refusal::Buy(BuyRefusal::NotOnSale) => (
            "That locomotive is not on sale",
            "Choose one from the list.",
        ),
        Refusal::Buy(BuyRefusal::NoElectricTrack) => (
            "It needs electric track",
            "Choose a steam or diesel locomotive.",
        ),
        Refusal::Buy(_) => ("That train cannot be bought", ""),
        Refusal::Access(reason) => return access(reason),
        Refusal::Industry(reason) => return industry(reason),
        Refusal::Choice(ChoiceRefusal::Open { .. }) => (
            "You are asked something",
            "Answer it first: the clock waits for you.",
        ),
        Refusal::Choice(_) => ("Nothing is asked now", ""),
        Refusal::Retire(_) => ("There is no such train to retire", ""),
        Refusal::Cargo(reason) => return cargo(reason),
        Refusal::HorizonNotRaised { .. } => ("The horizon cannot be lowered", ""),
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
        CargoRefusal::NotTraded { cargo } => {
            return (
                format!("Nobody makes {} here now", cargo.to_lowercase()),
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
