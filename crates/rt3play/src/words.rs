//! The window's own words for what the engine refuses: a short reason a
//! player can act on, and what to do about it (P3; declared wording).

use engine::session::{BuyRefusal, DispatchRefusal, Refusal, UndoRefusal};
use engine::track::{Refusal as TrackRefusal, StationRefusal};

const EARN: &str = "Build less, or let a train earn first.";

/// A refusal's reason, and the remedy.
pub(crate) type Words = (&'static str, &'static str);

pub(crate) fn station(refusal: &StationRefusal) -> Words {
    match refusal {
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
    }
}

pub(crate) fn track(refusal: &TrackRefusal) -> Words {
    const AGAIN: &str = "Cancel and lay the path again.";
    match refusal {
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
    }
}

pub(crate) fn dispatch(refusal: &DispatchRefusal) -> Words {
    match refusal {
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
    }
}

pub(crate) fn refusal(refusal: &Refusal) -> Words {
    match refusal {
        Refusal::Station(reason) => station(reason),
        Refusal::Track(reason) => track(reason),
        Refusal::Dispatch(reason) => dispatch(reason),
        Refusal::Undo(UndoRefusal::NothingToRemove) => ("There is nothing to undo", ""),
        Refusal::Undo(UndoRefusal::TrainOnTrack { .. }) => (
            "Your train runs on that track",
            "Track and stations a train needs stay.",
        ),
        Refusal::Buy(BuyRefusal::TooExpensive(_)) => ("You cannot pay for the train", EARN),
        Refusal::Buy(_) => ("That train cannot be bought", ""),
        Refusal::Retire(_) => ("There is no such train to retire", ""),
        Refusal::HorizonNotRaised { .. } => ("The horizon cannot be lowered", ""),
    }
}
