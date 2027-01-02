//! Where each control stands, which control of the original it is, and what
//! its help says (U1, V2; `docs/evidence/ui-widget-art-v1.md`).
//!
//! A control of the original is named by its window layout and its id. With
//! an installation the layout itself places it; the rectangle here, a
//! rounded fraction of the 4:3 board, serves a window without one. A
//! control this client adds has no original and says so in its help.

use client_core::Tool;
use engine::laying::BridgeChoice;
use engine::services::Serves;
use engine::session::Overlook;
use engine::session::StationSize;

use super::{Control, List, MapMove, MenuDo, MenuPage, PlanDo, Viewing, Who};
use crate::clock::Speed;
use crate::options::Decides;
use crate::railway::{BankPage, LedgerPage, WorksPage};
use crate::Projection;

/// An operation of the original this version does not have. Its control is
/// drawn, dimmed, where the original has it, and explains itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Closed {
    Companies,
    CompanyDetail,
    Stock,
    Overview,
    Ledger,
    Resign,
    WoodenBridge,
    StoneBridge,
    ServiceTower,
    Maintenance,
    OtherBuilding,
    Cargo,
}

/// The one choice this version offers of a group of the original's: it is
/// drawn chosen, and a click changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Only {
    SingleTrack,
}

pub(super) const FILE: [Control; 7] = [
    Control::Reopen,
    Control::Save,
    Control::Briefing,
    Control::Settings,
    Control::Closed(Closed::Resign),
    Control::Quit,
    Control::CloseFile,
];

/// The lower strip: always there.
pub(super) const STRIP: [Control; 17] = [
    Control::Tool(Tool::Track),
    Control::Tool(Tool::Station),
    Control::Tool(Tool::Train),
    Control::Closed(Closed::Companies),
    Control::List(List::Stations),
    Control::List(List::Trains),
    Control::Closed(Closed::CompanyDetail),
    Control::Closed(Closed::Stock),
    Control::Closed(Closed::Overview),
    Control::File,
    Control::Clock { paused: true },
    Control::Speed(Speed::VerySlow),
    Control::Speed(Speed::Slow),
    Control::Clock { paused: false },
    Control::Speed(Speed::Fast),
    Control::Speed(Speed::VeryFast),
    Control::Closed(Closed::Ledger),
];

pub(super) const STATION: [Control; 9] = [
    Control::Size(StationSize::Small),
    Control::Size(StationSize::Medium),
    Control::Size(StationSize::Large),
    Control::Closed(Closed::ServiceTower),
    Control::Closed(Closed::Maintenance),
    Control::Closed(Closed::OtherBuilding),
    Control::Flexible(false),
    Control::Flexible(true),
    Control::Tool(Tool::Select),
];

pub(super) const TRACK: [Control; 5] = [
    Control::Only(Only::SingleTrack),
    Control::LayDouble,
    Control::TakeDown,
    Control::Undo,
    Control::Tool(Tool::Select),
];

/// A control of the original: its layout, its id there, and its place for
/// a window without the layout.
pub(super) struct Place {
    pub window: &'static str,
    pub id: u16,
    pub rect: [f64; 4],
}

const fn place(window: &'static str, id: u16, rect: [f64; 4]) -> Option<Place> {
    Some(Place { window, id, rect })
}

/// The buttons of the kinds of bridge: wood and stone, and steel since its year.
pub(super) fn bridges(steel: bool) -> Vec<(BridgeChoice, Place)> {
    let at = |id, y, h| Place {
        window: "tracklay",
        id,
        rect: [0.5375, y, 0.0787, h],
    };
    match steel {
        false => vec![
            (BridgeChoice::Wood, at(39009, 0.7142, 0.1058)),
            (BridgeChoice::Stone, at(39010, 0.8275, 0.1058)),
        ],
        true => vec![
            (BridgeChoice::Wood, at(39011, 0.7142, 0.0683)),
            (BridgeChoice::Stone, at(39012, 0.79, 0.0683)),
            (BridgeChoice::Steel, at(39013, 0.8658, 0.0683)),
        ],
    }
}

/// The pictures of the bridges in the pane's body, by their places in its bag, and the bars
/// between them, as the layout has them for two kinds and for three.
pub(super) fn bridge_pictures(steel: bool) -> &'static [(usize, [f64; 2])] {
    match steel {
        false => &[
            (6, [0.5375, 0.7425]),
            (7, [0.5375, 0.8558]),
            (5, [0.5362, 0.8183]),
        ],
        true => &[
            (6, [0.5375, 0.7233]),
            (7, [0.5375, 0.7992]),
            (8, [0.5375, 0.875]),
            (5, [0.5362, 0.7808]),
            (5, [0.5362, 0.8567]),
        ],
    }
}

/// Where the settings of tunnels and overpasses stand, each under its name.
pub(super) const HOW: [[f64; 4]; 2] = [
    [0.9125, 0.8067, 0.0775, 0.0367],
    [0.9125, 0.8733, 0.0775, 0.0367],
];

/// The same since there is electric track: its switch under them, and beside that the button
/// that hangs a wire over all there is.
pub(super) const HOW_WIRED: [[f64; 4]; 4] = [
    [0.9125, 0.7967, 0.0775, 0.0317],
    [0.9125, 0.8483, 0.0775, 0.0317],
    [0.9125, 0.9, 0.0425, 0.0317],
    [0.9575, 0.9, 0.0325, 0.0317],
];

/// The radar's glass, the date, the cash and the help strip.
pub(super) const RADAR: Place = Place {
    window: "Game",
    id: 2056,
    rect: [0.015, 0.636, 0.2075, 0.277],
};
pub(super) const DATE: Place = Place {
    window: "Game",
    id: 2052,
    rect: [0.013, 0.9225, 0.1025, 0.024],
};
pub(super) const CASH: Place = Place {
    window: "Game",
    id: 2053,
    rect: [0.124, 0.9225, 0.1025, 0.024],
};
pub(super) const HELP: Place = Place {
    window: "Game",
    id: 2005,
    rect: [0.041, 0.947, 0.919, 0.053],
};
/// The station pane's dial, and its picture and its three lines of words.
pub(super) const DIAL: Place = Place {
    window: "StationPlace",
    id: 27015,
    rect: [0.859, 0.7, 0.124, 0.148],
};
pub(super) const PICTURE: Place = Place {
    window: "StationPlace",
    id: 27012,
    rect: [0.4056, 0.7067, 0.2456, 0.1425],
};
/// The activity pane's felt: the inside of the station list's rectangle.
pub(super) const PANE: Place = Place {
    window: "StationList",
    id: 25002,
    rect: [0.4075, 0.706, 0.587, 0.234],
};

/// The station list at its full height.
pub(super) const TALL: Place = Place {
    window: "StationList",
    id: 25001,
    rect: [0.4075, 0.064, 0.587, 0.876],
};
/// The button that reduces it.
pub(super) const REDUCE: [f64; 4] = [0.9463, 0.0275, 0.0381, 0.03];
/// The train window's felts and its map, from the window's corner.
pub(super) const FACTS: Place = Place {
    window: "TrainBuy",
    id: 11005,
    rect: [0.079, 0.076, 0.2875, 0.388],
};
pub(super) const ROUTE_MAP: Place = Place {
    window: "TrainBuy",
    id: 11004,
    rect: [0.3744, 0.076, 0.289, 0.387],
};
pub(super) const ENGINES: Place = Place {
    window: "TrainBuy",
    id: 11006,
    rect: [0.087, 0.482, 0.261, 0.23],
};
pub(super) const STOPS: Place = Place {
    window: "TrainBuy",
    id: 11007,
    rect: [0.381, 0.482, 0.261, 0.17],
};

/// What grows with a window that is wider than its board, and what keeps to its right end.
pub(super) const GROW: [(&str, u16); 4] = [
    (PANE.window, PANE.id),
    (TALL.window, TALL.id),
    (HELP.window, HELP.id),
    ("Game", 2075),
];
pub(super) const AT_THE_END: [(&str, u16); 2] = [("StationList", 25005), ("StationList", 25006)];

/// The parts of the lower strip that take the pointer, besides its
/// controls: the original's own hit areas (`Game.win`, 2071 to 2075).
pub(super) const SOLID: [Place; 5] = [
    Place {
        window: "Game",
        id: 2071,
        rect: [0.0, 0.617, 0.239, 0.383],
    },
    Place {
        window: "Game",
        id: 2072,
        rect: [0.011, 0.586, 0.216, 0.032],
    },
    Place {
        window: "Game",
        id: 2073,
        rect: [0.239, 0.626, 0.046, 0.375],
    },
    Place {
        window: "Game",
        id: 2074,
        rect: [0.283, 0.654, 0.139, 0.346],
    },
    Place {
        window: "Game",
        id: 2075,
        rect: [0.4225, 0.697, 0.5775, 0.303],
    },
];

/// The original's control a control is, if it is one. The file menu's
/// rectangles are fractions of the board from the menu's own corner.
pub(super) fn original(control: Control) -> Option<Place> {
    let grid = |id, col: usize, row: usize| {
        place(
            "Game",
            id,
            [
                [0.2387, 0.2863, 0.335][col],
                [0.67, 0.7442, 0.8192][row],
                0.0474,
                0.065,
            ],
        )
    };
    let lamp = |id: u16| {
        let nth = f64::from(id - 2060);
        place("Game", id, [0.2587 + 0.0169 * nth, 0.9008, 0.0169, 0.0425])
    };
    let file = |id, col: usize, row: usize| {
        place(
            "FileOpt",
            id,
            [
                [0.0813, 0.1775][col],
                [0.1292, 0.2033, 0.2792][row],
                0.08,
                0.0617,
            ],
        )
    };
    let size = |id, col: usize, row: usize| {
        place(
            "StationPlace",
            id,
            [
                [0.67, 0.7694][col],
                [0.7175, 0.7967, 0.8742][row],
                0.0706,
                0.0575,
            ],
        )
    };
    match control {
        Control::Tool(Tool::Track) => grid(2011, 0, 0),
        Control::Tool(Tool::Station) => grid(2012, 1, 0),
        Control::Tool(Tool::Train) => grid(2013, 2, 0),
        Control::Closed(Closed::Companies) | Control::List(List::Companies) => grid(2017, 0, 1),
        Control::List(List::Stations) => grid(2018, 1, 1),
        Control::List(List::Trains) => grid(2019, 2, 1),
        Control::Closed(Closed::CompanyDetail) | Control::Bank(BankPage::Company) => {
            grid(2035, 0, 2)
        }
        Control::Closed(Closed::Stock) | Control::Bank(BankPage::Exchange) => grid(2014, 1, 2),
        Control::Closed(Closed::Overview) | Control::List(List::Cargoes) => grid(2016, 2, 2),
        Control::File => place("Game", 2015, [0.2294, 0.8975, 0.029, 0.045]),
        Control::Closed(Closed::Ledger) | Control::Ledger => {
            place("Game", 2021, [0.3602, 0.8975, 0.0338, 0.045])
        }
        Control::Clock { paused: true } => lamp(2060),
        Control::Speed(Speed::VerySlow) => lamp(2061),
        Control::Speed(Speed::Slow) => lamp(2062),
        Control::Clock { paused: false } => lamp(2063),
        Control::Speed(Speed::Fast) => lamp(2064),
        Control::Speed(Speed::VeryFast) => lamp(2065),
        Control::Reopen => file(7002, 0, 0),
        Control::Save => file(7003, 1, 0),
        Control::Briefing => file(7004, 0, 1),
        Control::Settings => file(7005, 1, 1),
        Control::Closed(Closed::Resign) | Control::Resign => file(7006, 0, 2),
        Control::Quit => file(7007, 1, 2),
        Control::CloseFile => place("FileOpt", 7008, [0.1312, 0.3525, 0.08, 0.0617]),
        Control::Size(StationSize::Small) => size(27004, 0, 0),
        Control::Size(StationSize::Medium) => size(27005, 0, 1),
        Control::Size(StationSize::Large) => size(27006, 0, 2),
        Control::Closed(Closed::ServiceTower) | Control::Serve(Serves::Tower) => size(27007, 1, 0),
        Control::Closed(Closed::Maintenance) | Control::Serve(Serves::Shed) => size(27008, 1, 1),
        Control::Closed(Closed::OtherBuilding) | Control::OtherBuildings => size(27009, 1, 2),
        Control::Flexible(false) => place("StationPlace", 27014, [0.8588, 0.8675, 0.1325, 0.03]),
        Control::Flexible(true) => place("StationPlace", 27013, [0.8588, 0.91, 0.1325, 0.03]),
        Control::Undo => place("tracklay", 39000, [0.9125, 0.7133, 0.0856, 0.0608]),
        Control::Only(Only::SingleTrack) | Control::LayTrack => {
            place("tracklay", 39006, [0.4144, 0.7125, 0.1069, 0.0608])
        }
        Control::LayDouble => place("tracklay", 39007, [0.4144, 0.7883, 0.1069, 0.0625]),
        Control::TakeDown => place("tracklay", 39008, [0.4144, 0.8633, 0.1069, 0.0717]),
        Control::Expand(true) => place("StationList", 25006, [0.9463, 0.6692, 0.0381, 0.03]),
        Control::Expand(false) => place("StationList", 25005, REDUCE),
        Control::Buy | Control::ReplaceNow | Control::Dispatch | Control::PickTrain => {
            place("TrainBuy", 11002, [0.2706, 0.7608, 0.0906, 0.0617])
        }
        Control::LeaveTrain => place("TrainBuy", 11003, [0.3819, 0.7608, 0.0906, 0.0617]),
        Control::RemoveStop => place("TrainBuy", 11011, [0.4781, 0.6617, 0.0819, 0.0458]),
        Control::AddNext => place("TrainBuy", 11010, [0.3856, 0.6617, 0.0819, 0.0458]),
        Control::Closed(Closed::Cargo) | Control::Cargo => {
            place("TrainBuy", 11012, [0.5706, 0.6617, 0.0819, 0.0458])
        }
        Control::Map(by) => match by {
            MapMove::In => place("TrainBuy", 11008, [0.3787, 0.0883, 0.0144, 0.0383]),
            MapMove::Out => place("TrainBuy", 11009, [0.3863, 0.08, 0.0275, 0.0208]),
            MapMove::North => place("TrainBuy", 10300, [0.3787, 0.4133, 0.0325, 0.0183]),
            MapMove::South => place("TrainBuy", 10301, [0.3787, 0.4442, 0.0325, 0.0183]),
            MapMove::East => place("TrainBuy", 10302, [0.3988, 0.4167, 0.0137, 0.0433]),
            MapMove::West => place("TrainBuy", 10303, [0.3763, 0.4167, 0.0137, 0.0433]),
        },
        // The pane's own close tab.
        Control::Tool(Tool::Select) | Control::Fold(true) => {
            place("StationDetail", 46009, [0.4194, 0.6708, 0.0188, 0.0258])
        }
        _ => None,
    }
}

/// What a control without art shows.
pub(super) fn label(control: Control) -> &'static str {
    match control {
        Control::Tool(Tool::Select) => "X",
        Control::Tool(Tool::Track) => "+Track",
        Control::Tool(Tool::Station) => "+Depot",
        Control::Tool(Tool::Train) => "+Train",
        Control::Closed(closed) => match closed {
            Closed::Companies => "Firms",
            Closed::CompanyDetail => "Firm",
            Closed::Stock => "Stock",
            Closed::Overview => "World",
            Closed::Ledger => "$",
            Closed::Resign => "Resign",
            Closed::WoodenBridge => "Wood",
            Closed::StoneBridge => "Stone",
            Closed::ServiceTower => "Tower",
            Closed::Maintenance => "Shed",
            Closed::OtherBuilding => "Other",
            Closed::Cargo => "Cargo",
        },
        Control::Only(Only::SingleTrack) | Control::LayTrack => "Single",
        Control::LayDouble => "Double",
        Control::Bridge(kind) => match kind {
            BridgeChoice::Wood => "Wood",
            BridgeChoice::Stone => "Stone",
            BridgeChoice::Steel => "Steel",
        },
        // Their settings stand on them.
        Control::Tunnels | Control::Valleys | Control::Overpasses | Control::Electric => "",
        Control::WireAll => "All",
        Control::WireNow => "Hang it",
        Control::SecondNow => "Lay it",
        Control::TakeDown => "Bulldoze",
        Control::Flexible(false) => "Locked",
        Control::Flexible(true) => "Flexible",
        Control::Clock { paused: true } => "||",
        Control::Clock { paused: false } => ">",
        Control::Speed(speed) => match speed {
            Speed::VerySlow => "1",
            Speed::Slow => "2",
            Speed::Normal => ">",
            Speed::Fast => "4",
            Speed::VeryFast => "5",
        },
        Control::View(Projection::Planar) => "2D",
        Control::View(Projection::ThreeD) => "3D",
        Control::Camera(camera) => match camera {
            super::Camera::MapLeft => "<",
            super::Camera::MapRight => ">",
            super::Camera::ZoomIn => "+",
            super::Camera::ZoomOut => "-",
            super::Camera::Lower => "v",
            super::Camera::Raise => "^",
            super::Camera::Reset => "Reset",
        },
        Control::File => "File",
        Control::CloseFile => "Cancel",
        Control::Quit => "Quit",
        Control::Briefing => "Briefing",
        Control::Settings => "Settings",
        Control::Resign => "Resign",
        Control::Start => "Start",
        Control::Found => "Your company",
        Control::FoundNow => "Found it",
        Control::LeaveFounding => "Not now",
        Control::OtherName => "Another",
        Control::TurnStation(steps) => {
            if steps < 0 {
                "<"
            } else {
                ">"
            }
        }
        Control::Commit => "Finish",
        Control::Cancel => "Cancel",
        Control::Undo => "Undo",
        Control::Route => "Route",
        Control::Save => "Save",
        Control::Reopen => "Load",
        Control::Continue => "Continue",
        Control::Buy => "Buy",
        Control::PickTrain => "New stops",
        Control::RemoveStop => "Remove",
        Control::ClearStops => "Clear stops",
        Control::AddNext => "+ Stop",
        Control::Dispatch => "Dispatch",
        Control::FocusTrain => "Find train",
        Control::Follow => "Follow",
        Control::Fold(folds) => match folds {
            true => "X",
            false => "",
        },
        Control::Watch(Viewing::Pause) => "Pause",
        Control::Watch(Viewing::Slower) => "Slower",
        Control::Watch(Viewing::Faster) => "Faster",
        Control::Watch(Viewing::Next) => "Next",
        Control::Watch(Viewing::Year) => "+1 year",
        Control::Watch(Viewing::TakeOver) => "Take over",
        Control::Watch(Viewing::Together) => "Together",
        Control::Watch(Viewing::Along) => "Go along again",
        Control::Retire | Control::RetireNow => "Retire",
        Control::Replace => "New locomotive",
        Control::ReplaceNow => "Replace",
        Control::Copy => "Copy train",
        Control::CopyNow => "Buy",
        Control::KeepTrain => "Keep it",
        // Its window has other words for some.
        Control::Beside(_) => "Next",
        Control::LookAgain(_) => "Kept view",
        Control::KeepView(_) => "Keep this view",
        Control::NewLook => "Look at it",
        Control::NewTrains => "Your trains",
        Control::NewName => "Name it",
        Control::LeaveNew => "Close",
        Control::Name(_) => "Rename",
        Control::NameNow => "OK",
        Control::LeaveName => "Cancel",
        Control::Rights => "Rights",
        Control::BuyRights => "Buy",
        Control::Upgrade | Control::UpgradeNow => "Upgrade",
        Control::LeaveRights | Control::LeaveDeal | Control::LeaveTake => "Not now",
        Control::TakeWhole => "Whole line",
        Control::TakeNow => "Take down",
        Control::OtherBuildings => "Other",
        Control::Serve(Serves::Tower) => "Tower",
        Control::Serve(Serves::Shed) => "Shed",
        Control::Size(StationSize::Small) => "Small",
        Control::Size(StationSize::Medium) => "Medium",
        Control::Size(StationSize::Large) => "Large",
        Control::Enlarge(..) => "Enlarge",
        Control::AllTrains => "All trains",
        Control::TurnTrain(by) => match by < 0 {
            true => "<",
            false => ">",
        },
        // The cargo's name stands on it.
        Control::MapCargo(_) | Control::Overlook(_) => "",
        Control::SortTrains(true) => "Find and sort",
        Control::SortTrains(false) => "Back to trains",
        Control::ShowTrains | Control::SortBy(_) | Control::SortValue(_) | Control::EveryTrain => {
            ""
        }
        Control::LeaveTrain => "Cancel",
        Control::List(List::Stations) => "Depots",
        Control::List(List::Trains) => "Trains",
        Control::List(List::Industry) => "Industry",
        Control::List(List::Companies) => "Firms",
        Control::List(List::Cargoes) => "World",
        Control::FindCompany(_) => "",
        Control::Expand(up) => {
            if up {
                "^"
            } else {
                "v"
            }
        }
        Control::Scroll(rows) => {
            if rows < 0 {
                "^"
            } else {
                "v"
            }
        }
        Control::Map(by) => match by {
            MapMove::In => "+",
            MapMove::Out => "-",
            MapMove::North => "^",
            MapMove::South => "v",
            MapMove::East => ">",
            MapMove::West => "<",
        },
        // Their names are the session's.
        Control::Focus(_)
        | Control::FindNext
        | Control::FindGoal(_)
        | Control::AddStop(_)
        | Control::Station(_)
        | Control::Train(_)
        | Control::Priority(_)
        | Control::HeadFor(_)
        | Control::PickIndustry(_)
        | Control::Works(_)
        | Control::OwnWorks(_)
        | Control::SortRows(_)
        | Control::Firm(_)
        | Control::Deal
        | Control::DealNow
        | Control::Engine(_)
        | Control::NewsRow(_)
        | Control::NewsStatus
        | Control::Lasting
        | Control::Answer(_)
        | Control::AskDeal(_)
        | Control::Trade { .. }
        | Control::Issue(_)
        | Control::OwnMoney(_)
        | Control::OutsideMoney(_)
        | Control::Emblem(_)
        | Control::ShareCurve(_)
        | Control::MakeDeal
        | Control::AskRights(_) => "",
        Control::Bank(BankPage::Company) => "Firm",
        Control::Bank(BankPage::Exchange) => "Stock",
        Control::Bank(_) | Control::TurnTo(_) | Control::Plan(_) | Control::SeeNew(_) => "",
        Control::Who(Who::Player) => "I play",
        Control::Who(Who::Together) => "Together",
        Control::CloseBank => "Close",
        Control::Log => "Log",
        Control::Panels => "Hide",
        Control::Menu(MenuDo::Show(MenuPage::Bot)) => "Bot plays",
        Control::Menu(_) => "Menu",
        // The panel writes them itself.
        Control::LogTopic(_) | Control::LogRow(_) | Control::LogScroll(_) => "",
        Control::LeaveAsking => "Not now",
        Control::News => "News",
        Control::CloseNews => "Close",
        Control::NewsScroll(by) => {
            if by < 0 {
                "^"
            } else {
                "v"
            }
        }
        Control::MoreEngines => "More",
        Control::Cars(by) => {
            if by < 0 {
                "Fewer cars"
            } else {
                "More cars"
            }
        }
        Control::Cargo | Control::TakesOn => "Cargo",
        Control::Ledger => "$",
        Control::TurnChoice(by) => {
            if by < 0 {
                "<"
            } else {
                ">"
            }
        }
        Control::TakeAny => "Any cargo",
        Control::CarByCar => "Car by car",
        Control::TakeGoods => "Any freight",
        Control::TakeExpress => "Any express",
        Control::Caboose => "Caboose",
        Control::DiningCar => "Dining car",
        Control::TakeNamed(_)
        | Control::DropCar(_)
        | Control::LeaveWith(_)
        | Control::TakeAtMost(_) => "",
        Control::LeaveCargo => "Exit",
        Control::TurnLedger(LedgerPage::Overview) => "Overview",
        Control::TurnLedger(LedgerPage::Accounts) => "Accounts",
        Control::TurnLedger(LedgerPage::Haulage) => "Haulage",
        Control::TurnLedger(LedgerPage::Companies) => "Companies",
        Control::TurnLedger(LedgerPage::Balance) => "Balance",
        Control::TurnLedger(LedgerPage::Shares) => "Shares",
        Control::TurnLedger(LedgerPage::Industry) => "Industry",
        Control::TurnLedger(LedgerPage::Cargo) => "Cargo",
        Control::TurnLedger(LedgerPage::Players) => "Players",
        Control::TurnLedger(LedgerPage::Trains) => "Trains",
        Control::TurnLedger(LedgerPage::Stations) => "Stations",
        Control::SortLedger(_) | Control::LedgerRow(_) => "",
        Control::CargoScroll(by) | Control::TableScroll(by) | Control::BankScroll(by) => {
            if by < 0 {
                "^"
            } else {
                "v"
            }
        }
    }
}

/// Whether a control is a picture, or a sign, that does not say what it does. It is told
/// beside the pointer.
pub(super) fn is_picture(control: Control) -> bool {
    matches!(
        control,
        Control::Tool(_)
            | Control::Closed(
                Closed::Companies
                    | Closed::CompanyDetail
                    | Closed::Stock
                    | Closed::Overview
                    | Closed::Ledger
                    | Closed::WoodenBridge
                    | Closed::StoneBridge
                    | Closed::ServiceTower
                    | Closed::Maintenance
                    | Closed::OtherBuilding
            )
            | Control::List(List::Companies | List::Stations | List::Trains | List::Cargoes)
            | Control::Bank(BankPage::Company | BankPage::Exchange)
            | Control::File
            | Control::Ledger
            | Control::Watch(
                Viewing::Pause | Viewing::Slower | Viewing::Faster | Viewing::Next | Viewing::Year
            )
            | Control::Clock { .. }
            | Control::Speed(_)
            | Control::Camera(_)
            | Control::View(_)
            | Control::Size(_)
            | Control::Serve(_)
            | Control::OtherBuildings
            | Control::Only(Only::SingleTrack)
            | Control::LayTrack
            | Control::LayDouble
            | Control::TakeDown
            | Control::Bridge(_)
            | Control::Undo
            | Control::SortTrains(true)
            | Control::Expand(_)
    )
}

/// What a control does here: its name, and what a click does. With an
/// installation the name is the first line of the original's own help.
pub(super) fn help(control: Control) -> (&'static str, &'static str) {
    const NOT_YET: &str = "Not in this version.";
    match control {
        Control::Fold(true) => (
            "Fold this pane",
            "One line of what is asked for stays, and the world has the room.",
        ),
        Control::Fold(false) => (
            "What is asked for",
            "Click to open the pane with the objective, the industries and the news.",
        ),
        Control::Tool(Tool::Select) => (
            "Close this pane",
            "Go back to the objective. What is built stays. (F1)",
        ),
        Control::Tool(Tool::Track) => (
            "Lay track",
            "Drag from a station or your track. Route joins two stations for you. (F2)",
        ),
        Control::Tool(Tool::Station) => (
            "Build station",
            "Point at dry ground near a town, and click. The dial shows how it is turned. (F4)",
        ),
        Control::Tool(Tool::Train) => (
            "Add train",
            "Buy a train, choose its stops and send it off. (F3)",
        ),
        Control::Closed(closed) => (
            match closed {
                Closed::Companies => "View companies",
                Closed::CompanyDetail => "Company detail",
                Closed::Stock => "Stock market",
                Closed::Overview => "Overview mode",
                Closed::Ledger => "View ledger",
                Closed::Resign => "Resign",
                Closed::WoodenBridge => "Wooden bridges",
                Closed::StoneBridge => "Stone bridges",
                Closed::ServiceTower => "Service tower",
                Closed::Maintenance => "Maintenance facility",
                Closed::OtherBuilding => "Other buildings",
                Closed::Cargo => "Adjust the cargo",
            },
            match closed {
                Closed::WoodenBridge | Closed::StoneBridge => {
                    "Not in this railway: its track lies on the water, as when it was begun."
                }
                Closed::ServiceTower | Closed::Maintenance => {
                    "Not in this railway: every station serves its trains, as when it was begun."
                }
                Closed::Resign => "Only in the campaign.",
                Closed::Cargo => "Not in this version: the train keeps the cars it is bought with.",
                _ => NOT_YET,
            },
        ),
        Control::Only(Only::SingleTrack) => {
            ("Lay single track", "Trains that meet on it wait for each other.")
        }
        Control::LayTrack => ("Lay single track", "Lay one track, and take nothing down."),
        Control::LayDouble => (
            "Lay double track",
            "Trains pass each other on it. Drag for a new line, or click a line of yours for a second track.",
        ),
        Control::Bridge(BridgeChoice::Wood) => (
            "Wooden bridges",
            "The cheapest. They never take two tracks, and trains cross at half their speed.",
        ),
        Control::Bridge(BridgeChoice::Stone) => (
            "Stone bridges",
            "Three times as dear as wood. They take two tracks, and trains cross at full speed.",
        ),
        Control::Bridge(BridgeChoice::Steel) => (
            "Steel bridges",
            "Twice as dear as wood. They take two tracks, and trains cross at three quarters of their speed.",
        ),
        Control::Tunnels => (
            "Tunnels",
            "How soon track goes through a high, steep hill: never, or from which climb on. The price is shown first.",
        ),
        Control::Valleys => (
            "Bridges over valleys",
            "How soon track goes over a dry valley on the chosen bridge: never, or from which fall on. It needs a far side as high as the near one.",
        ),
        Control::Overpasses => (
            "Overpasses",
            "On: new track goes over a line it crosses, where ramps have room. Off: they cross on the level.",
        ),
        Control::Electric => (
            "Electric track",
            "On: new track has a wire, and a line of yours that you click gets one. Electric locomotives need it.",
        ),
        Control::WireAll => (
            "Electrify all",
            "Hang a wire over all of your track that has none. You are asked first.",
        ),
        Control::WireNow => (
            "Hang it",
            "It is done at once. Undo takes it back while nothing was built since.",
        ),
        Control::SecondNow => (
            "Lay it",
            "It is done at once. Undo takes it back while nothing was built since.",
        ),
        Control::TakeDown => (
            "Bulldoze",
            "Take down your track, stations and service buildings. You are asked before anything goes.",
        ),
        Control::TakeWhole => (
            "Whole line",
            "Choose all of this line, on to the next junction or station either way.",
        ),
        Control::TakeNow => ("Take down", "Do what is asked. No undo brings it back."),
        Control::LeaveTake => ("Not now", "Take nothing down."),
        Control::Size(StationSize::Small) => (
            "Place a small station",
            "Best by farms and mines. Passengers and mail come only from inside the ring.",
        ),
        Control::Size(StationSize::Medium) => (
            "Place a medium station",
            "For a town. It takes passengers and mail from farther than a small one.",
        ),
        Control::Size(StationSize::Large) => (
            "Place a large station",
            "For a city. It takes passengers and mail from farthest.",
        ),
        Control::Enlarge(..) => (
            "Make it larger",
            "You pay the full price of the new size. Nothing comes back for the old one.",
        ),
        Control::Flexible(false) => (
            "Locked",
            "The station stands exactly where you point and as the dial shows.",
        ),
        Control::Flexible(true) => (
            "Flexible",
            "The station turns, and moves a little, to the nearest place where it fits.",
        ),
        Control::Clock { paused: true } => (
            "Pause",
            "Stop the clock. You can build and plan while it is stopped. (P)",
        ),
        Control::Clock { paused: false } => ("Run", "Run the clock at normal speed. (P)"),
        Control::Speed(speed) => match speed {
            Speed::VerySlow => ("Very slow", "Run the clock at a quarter of normal speed."),
            Speed::Slow => ("Slow", "Run the clock at half of normal speed."),
            Speed::Normal => ("Run", "Run the clock at normal speed. (P)"),
            Speed::Fast => ("Fast", "Run the clock at four times normal speed."),
            Speed::VeryFast => ("Very fast", "Run the clock at sixteen times normal speed."),
        },
        Control::View(Projection::Planar) => {
            ("Plan view", "Show the map from above, north up. (V)")
        }
        Control::View(Projection::ThreeD) => ("3D view", "Show the world in three dimensions. (V)"),
        Control::Camera(camera) => match camera {
            super::Camera::MapLeft => (
                "Turn the map to the left",
                "Or drag with the right button. (E)",
            ),
            super::Camera::MapRight => (
                "Turn the map to the right",
                "Or drag with the right button. (Q)",
            ),
            super::Camera::ZoomIn => ("Zoom in", "Or turn the wheel over the map. (+)"),
            super::Camera::ZoomOut => ("Zoom out", "Or turn the wheel over the map. (-)"),
            super::Camera::Lower => ("Lower the camera", "Look along the ground. (F)"),
            super::Camera::Raise => ("Raise the camera", "Look down on the ground. (R)"),
            super::Camera::Reset => (
                "Reset the view",
                "Go back to the town you chose last, at the usual height and distance.",
            ),
        },
        Control::File => ("File options", "Load, save, read the briefing or quit."),
        Control::CloseFile => ("Cancel", "Close this menu and change nothing."),
        Control::Quit => (
            "Quit",
            "Save this railway and close the window. Continue finds it again.",
        ),
        Control::Briefing => (
            "View the scenario briefing",
            "Read what is asked for, and by when.",
        ),
        Control::Start => (
            "Start",
            "Close the briefing. The clock stays paused until you run it.",
        ),
        Control::Focus(_) | Control::FindNext => {
            ("Find this town", "Move the view to it. Nothing is built.")
        }
        Control::FindGoal(_) => (
            "Find this",
            "Move the view to a place this is about. Click again for the next one.",
        ),
        Control::TurnStation(steps) => {
            if steps < 0 {
                ("Turn the station left", "By 45 degrees. (G)")
            } else {
                ("Turn the station right", "By 45 degrees. (T)")
            }
        }
        Control::Commit => (
            "Finish the path",
            "Build the drafted track up to its last point. (Enter)",
        ),
        Control::Cancel => (
            "Drop the draft",
            "Nothing is built and nothing is removed. (Esc)",
        ),
        Control::Undo => (
            "Undo last placement",
            "Take back the last station or track you built. (Ctrl+Z)",
        ),
        Control::Route => (
            "Route between the towns",
            "This client's own shortcut: lay the whole line between the two stations. (L)",
        ),
        Control::Save => ("Save", "Keep this railway as it is now. (S)"),
        Control::Reopen => (
            "Load",
            "Go back to this railway as it was last kept. One saved railway belongs to a window.",
        ),
        Control::Continue => ("Continue", "Close this and keep playing."),
        Control::Buy => (
            "Buy",
            "The train is yours at once, even if you do not send it off now. (B)",
        ),
        Control::PickTrain => (
            "Give it new stops",
            "Choose a new list of stops for your train.",
        ),
        Control::AddStop(_) => (
            "Add this stop",
            "Put this station at the end of the train's list.",
        ),
        Control::RemoveStop => ("Remove the last stop", "The train stays yours. (Backspace)"),
        Control::ClearStops => ("Clear the stops", "The train stays yours."),
        Control::AddNext => (
            "Add a station",
            "Put the next station not yet listed at the end of the stops.",
        ),
        Control::Dispatch => (
            "Dispatch",
            "Send the train to its stops, in the order listed. (D)",
        ),
        Control::FocusTrain => ("Find your train", "Move the view to it."),
        Control::Follow => (
            "Follow your train",
            "Keep it in the middle of the view. Drag the map to let it go.",
        ),
        Control::Watch(Viewing::Pause) => (
            "Pause, or go on",
            "The game stands still while you look around. (P)",
        ),
        Control::Watch(Viewing::Slower) => ("Slower", "The game goes by more slowly."),
        Control::Watch(Viewing::Faster) => ("Faster", "The game goes by faster."),
        Control::Watch(Viewing::Next) => (
            "To the next thing",
            "Goes on at once to the next line, purchase or train that is worth a look.",
        ),
        Control::Watch(Viewing::Year) => (
            "A year on",
            "Goes on at once to the next January.",
        ),
        Control::Watch(Viewing::TakeOver) => (
            "Take over",
            "Go on with this game yourself, from here. A game that is only shown stays as it is.",
        ),
        Control::Watch(Viewing::Together) => (
            "Together",
            "Go on with this game, and the bot asks you before the large things.",
        ),
        Control::Watch(Viewing::Along) => (
            "Go along again",
            "The view goes to what is built, as before you moved it.",
        ),
        Control::Retire => (
            "Retire this train",
            "Take it out of service for good. You are asked once more.",
        ),
        Control::Replace => (
            "Another locomotive for this train",
            "It keeps its stops and its cars. An old one breaks down more and costs more.",
        ),
        Control::ReplaceNow => (
            "Replace the locomotive",
            "The new one is paid for at once. The old one brings nothing.",
        ),
        Control::Copy => (
            "Another train like this one",
            "With its stops, its cargo and its priority. You are asked once more.",
        ),
        Control::CopyNow => ("Buy it", "It goes at once by the same stops."),
        Control::RetireNow => (
            "Retire it",
            "It goes at once, with what it carries. Nothing is paid back.",
        ),
        Control::Beside(_) => ("Next", "The train, station or company beside this one."),
        Control::LookAgain(_) => ("Kept view", "Go back to a view you kept."),
        Control::KeepView(_) => ("Keep this view", "A figure goes back to it."),
        Control::NewLook => ("Look at it", "See more of what is new."),
        Control::NewName => ("Name it", "Give the train a name of your own."),
        Control::NewTrains => (
            "Your trains",
            "The oldest first. Click one, then New locomotive.",
        ),
        Control::LeaveNew => (
            "Close",
            "The options say which such windows open by themselves.",
        ),
        Control::AllTrains => ("All trains", "Go back to the list."),
        Control::SortTrains(true) => (
            "Find and sort trains",
            "List only some of them, or in another order. This version's own.",
        ),
        Control::SortTrains(false) | Control::ShowTrains => ("Back to the trains", "What you chose stays."),
        Control::EveryTrain => ("Every train", "List them all again, by number."),
        Control::SortBy(_) => ("Choose by this", "See what there is to choose from."),
        Control::SortValue(_) => ("Choose this", "It goes with what else you chose."),
        Control::KeepTrain => ("Keep it", "Close this. The train runs on."),
        Control::Name(_) => ("Rename", "Give it a name of your own. The game goes on as before."),
        Control::NameNow => ("OK", "It is called so from now on. (Enter)"),
        Control::LeaveName => ("Cancel", "It keeps the name it has. (Esc)"),
        Control::Rights => (
            "Rights in other territories",
            "See where you may not build yet, and what it costs to be let in.",
        ),
        Control::AskRights(_) => (
            "Rights in this territory",
            "See what they cost. You are asked once more before you pay.",
        ),
        Control::BuyRights => (
            "Buy the rights",
            "You may then build and run trains there, for good. Nothing is paid back.",
        ),
        Control::LeaveRights => ("Not now", "Close this and pay nothing."),
        Control::OtherBuildings => (
            "Other buildings",
            "Choose a hotel, a post office or a factory to build. It is yours, with what it earns and loses.",
        ),
        Control::PickIndustry(_) => (
            "Place this building",
            "Then point at the map. You are asked once more before you pay.",
        ),
        Control::Serve(Serves::Tower) => (
            "Place a service tower",
            "It gives water and sand to trains that run low. A steam train without it slows to half.",
        ),
        Control::Serve(Serves::Shed) => (
            "Place a maintenance shed",
            "It gives oil to trains that run low. Without it they break down far more often.",
        ),
        Control::Deal => ("Go on", "You are asked once more before anything is paid."),
        Control::DealNow => ("Do it", "It is done at once."),
        Control::Upgrade => (
            "Upgrade it",
            "It can make twice as much then. You are asked once more before anything is paid.",
        ),
        Control::UpgradeNow => ("Upgrade it", "It is paid and done at once."),
        Control::Log => (
            "What happened",
            "All that was built, bought, earned and told, and why. (H)",
        ),
        Control::Panels => (
            "Put the panels away",
            "The world alone shows. The same brings them back. (Tab)",
        ),
        Control::Menu(MenuDo::Show(MenuPage::Bot)) => (
            "Let the bot play",
            "The bot plays on from here, and you watch. You can take the game back at any time.",
        ),
        Control::Resign => (
            "Resign",
            "Give up this game of the campaign. You are asked first.",
        ),
        Control::Menu(_) | Control::Settings => (
            "The menu",
            "Options, sound, all shortcuts, and the ways out. The game waits. (Esc)",
        ),
        Control::LogTopic(_) => ("Show or hide", "Shows or hides what is of this kind."),
        Control::LogRow(_) => ("Go there", "The view goes to where it was."),
        Control::LogScroll(_) => ("Earlier or later", "The wheel does the same."),
        Control::LeaveDeal => ("Close", "Nothing is bought, sold or built."),
        Control::Priority(_) => ("Priority", "Click for the next one."),
        // `RT3.lng` 907 says the first of it; what it costs is ours.
        Control::HeadFor(_) => (
            "Send it there now",
            "Green is where it goes. Its goods lose worth, and those aboard then pay nothing.",
        ),
        Control::Train(_) => (
            "Look at this train",
            "Go to it, and see its stops, what it carries and what it earned.",
        ),
        Control::LeaveTrain => (
            "Cancel",
            "Close this window. A train you bought stays yours; its drafted stops are dropped.",
        ),
        Control::List(List::Stations) => (
            "View stations",
            "List your stations. Click one to go to it.",
        ),
        Control::List(List::Trains) => (
            "View trains",
            "See your trains, their stops and where they are.",
        ),
        Control::List(List::Industry) => (
            "Industry",
            "List what your company owns, and what it can buy: farms, mines and factories. (I)",
        ),
        Control::List(List::Companies) => (
            "View companies",
            "List every company on the map: yours, and others with a railway or money.",
        ),
        Control::List(List::Cargoes) => (
            "Overview mode",
            "See where each cargo lies and what it is worth.",
        ),
        Control::Overlook(Overlook::Grade) => (
            "How steep the track is",
            "Green is flat, yellow a climb, and red steep: there trains crawl.",
        ),
        Control::Overlook(Overlook::Traffic) => (
            "How much runs over the track",
            "Red is the busiest you have, be it much or little. A second track helps where trains wait.",
        ),
        Control::Overlook(Overlook::Holdings(_)) => (
            "Who has what",
            "Green is what the company has, red what others have. Click again for the next one.",
        ),
        Control::Overlook(Overlook::Profit) => (
            "What earns",
            "Buildings and trains: green earn well, yellow come out even, red lose money.",
        ),
        Control::MapCargo(None) => ("All cargo", "Boxes show where loads of anything lie."),
        Control::MapCargo(Some(_)) => (
            "The map of this cargo",
            "Green ground is where a load is worth most, red least. Point at a place for its price.",
        ),
        Control::Firm(None) => (
            "Your company",
            "What it has, owes and earns: borrow, sell shares, set the dividend.",
        ),
        Control::Firm(Some(_)) => (
            "Look at this company",
            "What it has, owes and earns, and what became of it.",
        ),
        Control::FindCompany(_) => (
            "Go to its railway",
            "Move the view to a station of its, or to its track.",
        ),
        Control::Works(_) => (
            "Look at this",
            "Go to it, and see what it makes, earns and costs. Nothing is bought or sold yet.",
        ),
        Control::OwnWorks(WorksPage::Own) => (
            "Your industry",
            "List what your company owns, what each is worth and what it earned.",
        ),
        Control::OwnWorks(WorksPage::Payable) => (
            "Industry you can pay",
            "List what is for sale and costs no more than your company has.",
        ),
        Control::OwnWorks(WorksPage::ForSale) => (
            "Industry for sale",
            "List what your company can buy: farms, mines and factories, and what they earn.",
        ),
        Control::OwnWorks(WorksPage::All) => (
            "All industry",
            "List every industry on the map, whoever has it.",
        ),
        Control::TurnTrain(by) => (
            match by < 0 {
                true => "The train before",
                false => "The train after",
            },
            "Look at your trains one after another, by their numbers.",
        ),
        Control::SortRows(_) => (
            "Sort by this",
            "The largest first, and names from A on. Click it again to turn that round.",
        ),
        Control::Station(_) => (
            "Go to this station",
            "See it, the ground it covers and the towns it serves. Nothing is built.",
        ),
        Control::Engine(_) => (
            "Choose this locomotive",
            "See what it costs, takes to keep and can do. Nothing is bought yet.",
        ),
        Control::MoreEngines => ("More locomotives", "Show the others on sale."),
        Control::Cars(_) => (
            "How many cars",
            "The most the train takes on. Each makes it heavier, and so slower.",
        ),
        Control::Expand(true) => ("Expand this list", "Show more rows."),
        Control::Expand(false) => ("Reduce this list", "Back to its normal size."),
        Control::News => (
            "Read the news again",
            "What the map has told and asked you, and how the game stands.",
        ),
        Control::Lasting => (
            "How long things last",
            "What waiting, spoiling, age and stops come to, in numbers.",
        ),
        Control::NewsRow(_) | Control::NewsStatus => ("Read this", "Nothing is changed by it."),
        Control::Issue(by) if by < 0 => ("The issue before", "What the papers said earlier."),
        Control::Issue(_) => ("The next issue", "What the papers said later."),
        Control::NewsScroll(_) => ("Read on", "More of this text. The wheel does it too."),
        Control::Cargo | Control::TakesOn => (
            "Adjust the cargo",
            "Choose what the train takes on, at every stop or at one.",
        ),
        Control::Ledger => (
            "View ledger",
            "What came in by the year, what it was for, and what it cost.",
        ),
        Control::TurnChoice(_) => ("Another stop", "All stops together come first."),
        Control::TakeAny => ("Any cargo", "It takes what gains most, whatever that is."),
        Control::CarByCar => (
            "Car by car",
            "Choose what each car takes, eight at the most. Off: the train takes any cargo again.",
        ),
        Control::DropCar(_) => ("One of its cars", "Click to take it out."),
        Control::TakeGoods => ("Any freight", "No passengers, mail or troops."),
        Control::TakeExpress => (
            "Any express",
            "Passengers, mail and troops, and nothing else.",
        ),
        Control::LeaveWith(0) => (
            "Leaves with what it has",
            "It does not wait for cars.",
        ),
        Control::LeaveWith(_) => (
            "Waits for cars",
            "It stands until so many cars hold something, for ever if no more comes.",
        ),
        Control::Caboose => (
            "Caboose",
            "The train breaks down half as often. It takes the place of a loaded car.",
        ),
        Control::DiningCar => (
            "Dining car",
            "Passengers pay a fifth more on this train. It takes the place of a loaded car.",
        ),
        Control::TakeAtMost(0) => (
            "Takes nothing",
            "It puts down what it brings there, and leaves empty.",
        ),
        Control::TakeAtMost(_) => (
            "Takes so many cars at the most",
            "Fewer cars climb faster.",
        ),
        Control::TakeNamed(_) => (
            "This cargo",
            "It takes the cargoes you name, and nothing else. Click again to leave it out.",
        ),
        Control::LeaveCargo => (
            "Close",
            "What is chosen stays. It holds from the next loading on.",
        ),
        Control::TurnLedger(LedgerPage::Overview) => (
            "Your company at a glance",
            "The year so far beside the two before it, and what the investors think.",
        ),
        Control::TurnLedger(LedgerPage::Haulage) => (
            "What the trains did",
            "Loads, how far they went, and what each mile brought. Breakdowns too.",
        ),
        Control::TurnLedger(LedgerPage::Companies) => (
            "List of companies",
            "Revenue, profit, cash and miles of track of all.",
        ),
        Control::TurnLedger(LedgerPage::Accounts) => (
            "Accounts",
            "What came in by the year, what it was for, and what it cost.",
        ),
        Control::TurnLedger(LedgerPage::Balance) => (
            "Balance sheet",
            "What a company has and owes, by the year. Click again for the next company.",
        ),
        Control::TurnLedger(LedgerPage::Shares) => (
            "What a share stood for",
            "Price, worth, revenue, profit and dividend. Click again for the next company.",
        ),
        Control::TurnLedger(LedgerPage::Industry) => (
            "List of industries",
            "Those your company owns, and what they earn.",
        ),
        Control::TurnLedger(LedgerPage::Cargo) => (
            "List of cargoes",
            "How much of each lies on the map, and what a load is worth.",
        ),
        Control::TurnLedger(LedgerPage::Players) => (
            "Who owns how much",
            "You and the others: cash, shares, and both together.",
        ),
        Control::TurnLedger(LedgerPage::Trains) => (
            "List of trains",
            "Age, supplies, speed and profit. A heading sorts it.",
        ),
        Control::TurnLedger(LedgerPage::Stations) => (
            "List of stations",
            "What left each and came to it in twelve months.",
        ),
        Control::SortLedger(_) => (
            "Sort by this",
            "The largest first. Once more turns it round.",
        ),
        Control::LedgerRow(_) => ("Go there", "Shows it on the map and in the pane."),
        Control::CargoScroll(_) | Control::TableScroll(_) => {
            ("Read on", "More of this list. The wheel does it too.")
        }
        Control::Who(who) => match who {
            Who::Player => ("I play", "You do everything, and the bot is silent."),
            Who::Together => (
                "Together",
                "The bot asks before the large things and does the small ones. You can build too.",
            ),
        },
        Control::SeeNew(_) => ("See what is new", "Opens its window. The clock waits meanwhile."),
        Control::Plan(what) => match what {
            PlanDo::Deciding => (
                "What the bot asks about",
                "How much it asks you, and who decides what. The button Together leads there too.",
            ),
            PlanDo::About(_) => ("Ask me about this", "From the next question on."),
            PlanDo::Decide(_, who) => match who {
                Decides::Bot => ("The bot decides", "It does this without asking, and tells you."),
                Decides::Ask => ("Ask me", "It proposes, and you choose."),
                Decides::Me => ("I do this", "The bot does nothing here, and does not ask."),
            },
            PlanDo::Without => (
                "Wait no longer",
                "The clock runs, you decide, and the bot is there again on the first of next month.",
            ),
            PlanDo::Decided => ("Done", "Back to the map, or to what the bot asks. (Esc)"),
            PlanDo::Scroll(_) => ("Read on", "More of what it does. The wheel does it too."),
            PlanDo::Show(_) => ("Look at this one", "On the map, and why. A year is after fuel, upkeep and an industry's costs, before interest."),
            PlanDo::Take => (
                "Do it",
                "The bot builds and buys it now, with your money. (Enter)",
            ),
            PlanDo::Change => (
                "Change it",
                "Another locomotive, other cars, one track or two: what it costs and earns follows.",
            ),
            PlanDo::Less(_) | PlanDo::More(_) => ("Another one", "The figures follow at once."),
            PlanDo::None => (
                "No to all of these",
                "The bot leaves them alone and thinks on from there. (X)",
            ),
            PlanDo::Myself => (
                "I do it myself",
                "Gives you the tool for it with the towns set. The bot waits until Go on.",
            ),
            PlanDo::TakeAll => (
                "Let it decide this month",
                "The bot decides the rest of this month by itself.",
            ),
            PlanDo::GoOn => ("Go on", "The bot looks at the railway again and plays on. (J)"),
            PlanDo::Did => (
                "What the bot did by itself",
                "Trains, water and the like. All of it stands in the log too.",
            ),
            PlanDo::Fold => (
                "Look at the map first",
                "Nothing is decided: the clock waits, and the bot too.",
            ),
        },
        Control::Bank(page) | Control::TurnTo(page) => match page {
            BankPage::Company => (
                "Company detail",
                "What your company has, owes and earns: borrow, sell shares, set the dividend.",
            ),
            BankPage::Exchange => (
                "Stock market",
                "Your own money: buy and sell shares for yourself.",
            ),
            BankPage::Bonds => ("Bonds", "Borrow for the company, or pay a loan back early."),
            BankPage::Shares => (
                "Shares",
                "Sell new shares for cash, or buy back those other people have.",
            ),
            BankPage::Dividend => ("Dividend", "What the company pays to those who own it."),
            BankPage::Other(_) => (
                "Look at this company",
                "What it has, owes and earns, and what became of it.",
            ),
            BankPage::Stock(_) => (
                "Shares of this company",
                "What they stand for, and who has them.",
            ),
            BankPage::Country(_) => (
                "How it stands with this country",
                "What a year's loads give and take, and how many there are so far.",
            ),
            BankPage::Offer(..) => (
                "An offer to merge",
                "Your company offers a price for all shares. Those who have them vote on it.",
            ),
        },
        Control::CloseBank => (
            "Close",
            "Go back to the map. Nothing is bought or sold by it.",
        ),
        Control::BankScroll(_) => ("Read on", "More of these. The wheel does it too."),
        Control::Found => (
            "Found your company",
            "Choose its money, its name and its emblem. Start takes what is proposed.",
        ),
        Control::OwnMoney(_) => (
            "Your own money",
            "What you put in yourself. The more it is, the more the investors offer.",
        ),
        Control::OutsideMoney(_) => (
            "The investors' money",
            "More cash for the company, and a smaller part of it for you.",
        ),
        Control::Emblem(_) => ("Its emblem", "Your company has it in every list."),
        Control::OtherName => ("Another name", "Proposes one. You can also type your own."),
        Control::FoundNow => ("Found it", "The game begins with this company. (Enter)"),
        Control::LeaveFounding => ("Not now", "Nothing is founded: go back."),
        Control::Trade { buys: true, .. } => (
            "Buy shares",
            "At once, with your own money: the price then rises. With Shift five times.",
        ),
        Control::Trade { buys: false, .. } => (
            "Sell shares",
            "At once, for yourself: the price then falls. With Shift five times.",
        ),
        Control::ShareCurve(_) => ("Its curve", "Shows it year by year, or no more."),
        Control::AskDeal(_) => (
            "Ask about this",
            "See what it costs and what it means. You are asked once more before it is done.",
        ),
        Control::MakeDeal => ("Do it", "It is done at once."),
        Control::LeaveAsking => ("Not now", "Nothing is bought, sold or borrowed."),
        Control::CloseNews => ("Close", "Go on. News has it, to be read again."),
        Control::Answer(_) => (
            "Give this answer",
            "It is done at once and cannot be taken back. The clock waits until you answer.",
        ),
        Control::Scroll(_) => ("Scroll the list", "The wheel over the list does it too."),
        Control::Map(by) => match by {
            MapMove::In => ("Zoom in", "This map only: the world's view stays."),
            MapMove::Out => ("Zoom out", "This map only: the world's view stays."),
            _ => ("Move this map", "The world's view stays."),
        },
    }
}
