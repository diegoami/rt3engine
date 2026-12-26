//! What the kind numbers of an event's conditions and effects mean
//! (`docs/evidence/scenario-events-v1.md`).
//!
//! The numbers index two tables of the executable, `0x5f3d98` (conditions, 901
//! rows of 129 bytes) and `0x61039c` (effects, rows of 110 bytes). A number
//! this module does not name comes back as `Unknown`, with the number.

/// Which objects a condition is tested against, one bit each.
pub mod scope {
    pub const COMPANY: u8 = 1;
    pub const PLAYER: u8 = 2;
    pub const TERRITORY: u8 = 4;
    /// Effects only: the game as a whole.
    pub const GAME: u8 = 8;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    YearToDate,
    LifeToDate,
}

/// Whose variable: each owner has four, numbered 1 to 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Game,
    Company,
    Player,
    Territory,
}

/// The books a count of loads (or of revenue) is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Haul {
    Game,
    Company,
    ToTerritory,
    FromTerritory,
    ToTerritoryByCompany,
    FromTerritoryByCompany,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackPart {
    All,
    Single,
    Double,
    Transition,
    Electric,
    NonElectric,
    Overpass,
    Bridge,
    Tunnel,
    Ordinary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackOwner {
    Game,
    Company,
    Territory,
    CompanyInTerritory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrainClass {
    All,
    Express,
    Freight,
}

/// The left side of a condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// `-1`: always true. Selects every object class.
    Always,
    /// `-2`: never true.
    Never,
    HumanPlayers,
    Companies,
    PlayerControlsAnyCompany,
    PlayerCash,
    /// Current year minus start year: 0 during the whole first year.
    YearsElapsed,
    StartYear,
    CurrentYear,
    /// 1 to 12.
    CurrentMonth,
    /// Year × 100 + month.
    CurrentYearMonth,
    GameRevenue(Period),
    EconomyState,
    Difficulty,
    CompanyCash,
    CompanyDebt,
    CompanyTotalAssets,
    CompanyBookValue,
    CompanyRevenue(Period),
    CompanyProfit(Period),
    CompanyIndustryProfit(Period),
    CompanyTrackMiles,
    CompanySpeed(TrainClass, Period),
    PlayerStockValue,
    PlayerNetWorth,
    Variable(Owner, u8),
    /// Uniform from 1 to the number given.
    Random(u16),
    CompanyId,
    PlayerId,
    TerritoryId,
    CompanyExists,
    PlayerExists,
    PlayerControlledCompany,
    PlayerControlsThisCompany,
    /// Names a class of objects to test, and holds for each of them.
    ForceCompanies,
    ForcePlayers,
    ForceTerritories,
    Multiplayer,
    /// Loads of any cargo.
    Loads(Haul, Period),
    /// Loads of the cargo the condition names. The number is the cargo's
    /// place in the list of the installation that saved the map; the name in
    /// the condition is what counts.
    CargoLoads(Haul, Period, u8),
    TerritoryRevenue(Haul, Period),
    CompanyHasAccess,
    /// The territory tested and the territory in the condition's first place.
    TerritoryToTerritory {
        by_company: bool,
    },
    /// The territory tested and the city in the condition's first place.
    TerritoryToCity {
        by_company: bool,
    },
    /// The cities in the condition's two places.
    CityToCity {
        by_company: bool,
    },
    TrackPieces(TrackOwner, TrackPart),
    TrackVisited,
    TrackVisitedPercent,
    Stations,
    StationsVisited,
    StationsVisitedPercent,
    /// A name for the event texts; not a number.
    Name(Owner),
    CompanyTrackPiecesBuildable,
    CompanyCitiesConnected,
    CompanyTerritoriesConnected,
    GameElectricity(Period),
    CompanyElectricity(Period),
    SeededArea,
    Unknown(i32),
}

const FIRST_CARGO_KIND: i32 = 0x83;
const LAST_CARGO_KIND: i32 = 0x35e;
const CARGO_GROUP: i32 = 0x3d;
const HAULS: [Haul; 6] = [
    Haul::Game,
    Haul::Company,
    Haul::ToTerritory,
    Haul::FromTerritory,
    Haul::ToTerritoryByCompany,
    Haul::FromTerritoryByCompany,
];
const PARTS: [TrackPart; 10] = [
    TrackPart::All,
    TrackPart::Single,
    TrackPart::Double,
    TrackPart::Transition,
    TrackPart::Electric,
    TrackPart::NonElectric,
    TrackPart::Overpass,
    TrackPart::Bridge,
    TrackPart::Tunnel,
    TrackPart::Ordinary,
];

/// Whether a condition of this kind carries a 100-byte cargo name in the file.
pub fn condition_names_cargo(kind: i32) -> bool {
    (FIRST_CARGO_KIND..=LAST_CARGO_KIND).contains(&kind)
}

/// `offset` counted from a year-to-date row followed by its life-to-date row.
fn period(offset: i32) -> Period {
    if offset % 2 == 0 {
        Period::YearToDate
    } else {
        Period::LifeToDate
    }
}

impl Measure {
    pub fn from_kind(kind: i32) -> Self {
        let nth = |first: i32| (kind - first + 1) as u8;
        if condition_names_cargo(kind) {
            let group = (kind - FIRST_CARGO_KIND) / CARGO_GROUP;
            return Self::CargoLoads(
                HAULS[(group / 2) as usize],
                period(group),
                ((kind - FIRST_CARGO_KIND) % CARGO_GROUP) as u8,
            );
        }
        match kind {
            -1 => Self::Always,
            -2 => Self::Never,
            1 => Self::HumanPlayers,
            2 => Self::Companies,
            3 => Self::PlayerControlsAnyCompany,
            4 => Self::PlayerCash,
            5 => Self::YearsElapsed,
            6 => Self::StartYear,
            7 => Self::CurrentYear,
            8 => Self::CurrentMonth,
            9 | 10 => Self::Loads(Haul::Game, period(kind - 9)),
            11 | 12 => Self::GameRevenue(period(kind - 11)),
            13 => Self::EconomyState,
            14 => Self::CompanyCash,
            15 => Self::CompanyDebt,
            16 => Self::CompanyTotalAssets,
            17 => Self::CompanyBookValue,
            18 | 19 => Self::CompanyRevenue(period(kind - 18)),
            20 | 21 => Self::CompanyProfit(period(kind - 20)),
            22 | 23 => Self::Loads(Haul::Company, period(kind - 22)),
            24 => Self::CompanyTrackMiles,
            25 => Self::PlayerStockValue,
            26 => Self::PlayerNetWorth,
            27..=30 => Self::Variable(Owner::Game, nth(27)),
            31..=34 => Self::Variable(Owner::Company, nth(31)),
            35..=38 => Self::Variable(Owner::Player, nth(35)),
            39..=42 => Self::Variable(Owner::Territory, nth(39)),
            43 => Self::Random(100),
            44 => Self::Random(10_000),
            45 => Self::CompanyId,
            46 => Self::PlayerId,
            47 => Self::TerritoryId,
            48 => Self::CompanyExists,
            49 => Self::PlayerExists,
            50 => Self::PlayerControlledCompany,
            51 | 52 => Self::CompanyIndustryProfit(period(kind - 51)),
            53 | 54 => Self::CompanySpeed(TrainClass::All, period(kind - 53)),
            55 | 56 => Self::CompanySpeed(TrainClass::Express, period(kind - 55)),
            57 | 58 => Self::CompanySpeed(TrainClass::Freight, period(kind - 57)),
            59 => Self::Difficulty,
            60 => Self::CurrentYearMonth,
            61 | 62 => Self::Loads(Haul::ToTerritory, period(kind - 61)),
            63 => Self::Multiplayer,
            64 | 65 => Self::Loads(Haul::FromTerritory, period(kind - 64)),
            66 | 67 => Self::Loads(Haul::ToTerritoryByCompany, period(kind - 66)),
            68 | 69 => Self::Loads(Haul::FromTerritoryByCompany, period(kind - 68)),
            70 | 71 => Self::TerritoryRevenue(Haul::ToTerritoryByCompany, period(kind - 70)),
            72 | 73 => Self::TerritoryRevenue(Haul::FromTerritoryByCompany, period(kind - 72)),
            74 => Self::CompanyHasAccess,
            75 | 77 => Self::TerritoryToTerritory {
                by_company: kind == 77,
            },
            76 | 78 => Self::TerritoryToCity {
                by_company: kind == 78,
            },
            79..=118 => {
                let owner = match (kind - 79) / 10 {
                    0 => TrackOwner::Game,
                    1 => TrackOwner::Company,
                    2 => TrackOwner::Territory,
                    _ => TrackOwner::CompanyInTerritory,
                };
                Self::TrackPieces(owner, PARTS[((kind - 79) % 10) as usize])
            }
            119 => Self::TrackVisited,
            120 => Self::TrackVisitedPercent,
            121 => Self::Stations,
            122 => Self::StationsVisited,
            123 => Self::StationsVisitedPercent,
            124 => Self::Name(Owner::Company),
            125 => Self::Name(Owner::Player),
            126 => Self::Name(Owner::Territory),
            127 => Self::PlayerControlsThisCompany,
            128 => Self::ForceCompanies,
            129 => Self::ForcePlayers,
            130 => Self::ForceTerritories,
            863 | 864 => Self::CityToCity {
                by_company: kind == 864,
            },
            865 => Self::CompanyTrackPiecesBuildable,
            866 => Self::CompanyCitiesConnected,
            867 => Self::CompanyTerritoriesConnected,
            868 | 869 => Self::GameElectricity(period(kind - 868)),
            870 | 871 => Self::CompanyElectricity(period(kind - 870)),
            872 => Self::SeededArea,
            _ => Self::Unknown(kind),
        }
    }

    /// The classes of objects the measure reads ([`scope`] bits), as the byte
    /// at `+0x6c` of its row in the executable's table. `Always` selects all
    /// (`0x0042d700`). `None` for an unknown kind.
    pub fn scope(self) -> Option<u8> {
        use scope::{COMPANY, PLAYER, TERRITORY};
        let haul = |haul: Haul| match haul {
            Haul::Game => 0,
            Haul::Company => COMPANY,
            Haul::ToTerritory | Haul::FromTerritory => TERRITORY,
            Haul::ToTerritoryByCompany | Haul::FromTerritoryByCompany => COMPANY | TERRITORY,
        };
        Some(match self {
            Self::Always => 0x7f,
            Self::Unknown(_) => return None,
            Self::Never
            | Self::HumanPlayers
            | Self::Companies
            | Self::YearsElapsed
            | Self::StartYear
            | Self::CurrentYear
            | Self::CurrentMonth
            | Self::CurrentYearMonth
            | Self::GameRevenue(_)
            | Self::EconomyState
            | Self::Difficulty
            | Self::Random(_)
            | Self::CompanyExists
            | Self::PlayerExists
            | Self::Multiplayer
            | Self::CityToCity { by_company: false }
            | Self::TrackVisited
            | Self::TrackVisitedPercent
            | Self::Stations
            | Self::StationsVisited
            | Self::StationsVisitedPercent
            | Self::Name(_)
            | Self::GameElectricity(_)
            | Self::SeededArea => 0,
            Self::CompanyCash
            | Self::CompanyDebt
            | Self::CompanyTotalAssets
            | Self::CompanyBookValue
            | Self::CompanyRevenue(_)
            | Self::CompanyProfit(_)
            | Self::CompanyIndustryProfit(_)
            | Self::CompanyTrackMiles
            | Self::CompanySpeed(..)
            | Self::CompanyId
            | Self::ForceCompanies
            | Self::CityToCity { by_company: true }
            | Self::CompanyTrackPiecesBuildable
            | Self::CompanyCitiesConnected
            | Self::CompanyTerritoriesConnected
            | Self::CompanyElectricity(_) => COMPANY,
            Self::PlayerControlsAnyCompany
            | Self::PlayerCash
            | Self::PlayerStockValue
            | Self::PlayerNetWorth
            | Self::PlayerId
            | Self::PlayerControlledCompany
            | Self::ForcePlayers => PLAYER,
            Self::PlayerControlsThisCompany => COMPANY | PLAYER,
            Self::TerritoryId | Self::ForceTerritories => TERRITORY,
            Self::CompanyHasAccess => COMPANY | TERRITORY,
            Self::TerritoryToTerritory { by_company } | Self::TerritoryToCity { by_company } => {
                if by_company {
                    COMPANY | TERRITORY
                } else {
                    TERRITORY
                }
            }
            Self::Variable(owner, _) => match owner {
                Owner::Game => 0,
                Owner::Company => COMPANY,
                Owner::Player => PLAYER,
                Owner::Territory => TERRITORY,
            },
            Self::Loads(h, _) | Self::CargoLoads(h, _, _) | Self::TerritoryRevenue(h, _) => haul(h),
            Self::TrackPieces(owner, _) => match owner {
                TrackOwner::Game => 0,
                TrackOwner::Company => COMPANY,
                TrackOwner::Territory => TERRITORY,
                TrackOwner::CompanyInTerritory => COMPANY | TERRITORY,
            },
        })
    }

    /// A yes-or-no measure. The evaluator compares it for equality with the
    /// operand whatever comparison the file stores (row word `+0x4c` 0, 2 or 3).
    pub fn is_flag(self) -> bool {
        matches!(
            self,
            Self::PlayerControlsAnyCompany
                | Self::CompanyExists
                | Self::PlayerExists
                | Self::Multiplayer
                | Self::CompanyHasAccess
                | Self::PlayerControlsThisCompany
                | Self::ForceCompanies
                | Self::ForcePlayers
                | Self::ForceTerritories
                | Self::TerritoryToTerritory { .. }
                | Self::TerritoryToCity { .. }
                | Self::CityToCity { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Belongings {
    All,
    Track,
    Trains,
    Stations,
    Buildings,
}

/// What an effect changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PlayerCash,
    CompanyCash,
    TerritoryAccess,
    Win(Medal),
    Lose,
    EconomyState,
    Confiscate(Belongings),
    Destroy(Belongings),
    DeactivateCompany,
    DeactivatePlayer,
    RetireTrains,
    CompanyTrackPiecesBuildable,
    StartStorm,
    HumanControl,
    /// 0 light to 3 severe.
    Earthquake(u8),
    Variable(Owner, u8),
    /// A standing change in percent; the name is this project's.
    Modifier(&'static str),
    /// Of the cargo the effect names; the number is as in [`Measure::CargoLoads`].
    CargoPrice(u8),
    CargoProduction(u8),
    LocomotiveAvailable(u8),
    LocomotiveCost(u8),
    /// Of the kind the effect names, at the effect's place.
    AddBuilding(u8),
    Unknown(i32),
}

/// Kinds 55 to 105.
const MODIFIERS: [&str; 51] = [
    "stock-price",
    "credit-rating",
    "prime-rate",
    "merger-premium",
    "station-build-cost",
    "industry-buy-build-cost",
    "track-cost",
    "graded-track-cost",
    "electric-track-cost",
    "bridge-cost",
    "tunnel-cost",
    "track-maintenance",
    "station-maintenance",
    "company-overhead",
    "engine-cost",
    "steam-engine-cost",
    "diesel-engine-cost",
    "electric-engine-cost",
    "fuel-cost",
    "steam-fuel-cost",
    "diesel-fuel-cost",
    "electric-fuel-cost",
    "engine-maintenance",
    "steam-maintenance",
    "diesel-maintenance",
    "electric-maintenance",
    "engine-speed",
    "steam-speed",
    "diesel-speed",
    "electric-speed",
    "engine-reliability",
    "steam-reliability",
    "diesel-reliability",
    "electric-reliability",
    "engine-power",
    "steam-power",
    "diesel-power",
    "electric-power",
    "engine-acceleration",
    "steam-acceleration",
    "diesel-acceleration",
    "electric-acceleration",
    "load-unload-time",
    "oil-use",
    "sand-use",
    "water-use",
    "bulldoze-cost",
    "hotel-revenue",
    "tavern-revenue",
    "restaurant-revenue",
    "all-cargo-prices",
];

/// Whether an effect of this kind carries a 100-byte name in the file: a
/// cargo, a locomotive or a building.
pub fn effect_has_name(kind: i32) -> bool {
    matches!(kind, 0x6a..=0xb0 | 0xb4..=0xfa | 0xfb..=0x15f | 0x160..=0x1c4 | 0x1f7..=0x265)
}

impl Action {
    /// What a kind is in 1.06 where it is of a locomotive: 240 and 351 and its number
    /// (`0x00442a85`, `0x00442aac`), where 1.05 has 251 and 352. `None` for all others, which
    /// are as in 1.05, and for those of locomotives past the hundredth: no installation has
    /// them.
    pub fn of_a_locomotive_in_1_06(kind: i32) -> Option<Self> {
        match kind {
            0xf1..=0x15f => Some(Self::LocomotiveAvailable((kind - 0xf0) as u8)),
            0x160..=0x1c4 => Some(Self::LocomotiveCost((kind - 0x15f) as u8)),
            _ => None,
        }
    }

    pub fn from_kind(kind: i32) -> Self {
        let nth = |first: i32| (kind - first + 1) as u8;
        let index = |first: i32| (kind - first) as u8;
        match kind {
            1 => Self::PlayerCash,
            2 => Self::CompanyCash,
            3 => Self::TerritoryAccess,
            4 => Self::Win(Medal::Bronze),
            5 => Self::Win(Medal::Silver),
            6 => Self::Win(Medal::Gold),
            7 => Self::Lose,
            8 => Self::EconomyState,
            9 => Self::Confiscate(Belongings::All),
            10 => Self::Confiscate(Belongings::Track),
            11 => Self::Confiscate(Belongings::Stations),
            12 => Self::Confiscate(Belongings::Buildings),
            13 => Self::DeactivateCompany,
            14 => Self::DeactivatePlayer,
            15 => Self::RetireTrains,
            16 => Self::CompanyTrackPiecesBuildable,
            17 => Self::Destroy(Belongings::All),
            18 => Self::Destroy(Belongings::Track),
            19 => Self::Destroy(Belongings::Trains),
            20 => Self::Destroy(Belongings::Stations),
            21 => Self::Destroy(Belongings::Buildings),
            22 => Self::StartStorm,
            23 => Self::Confiscate(Belongings::Trains),
            24 => Self::HumanControl,
            25..=28 => Self::Earthquake(index(25)),
            39..=42 => Self::Variable(Owner::Game, nth(39)),
            43..=46 => Self::Variable(Owner::Company, nth(43)),
            47..=50 => Self::Variable(Owner::Player, nth(47)),
            51..=54 => Self::Variable(Owner::Territory, nth(51)),
            55..=105 => Self::Modifier(MODIFIERS[(kind - 55) as usize]),
            0x6a..=0xb0 => Self::CargoPrice(index(0x6a)),
            177 => Self::Modifier("all-cargo-production"),
            178 => Self::Modifier("factory-production"),
            179 => Self::Modifier("farm-mine-production"),
            0xb4..=0xfa => Self::CargoProduction(index(0xb4)),
            0xfb..=0x15f => Self::LocomotiveAvailable(index(0xfb)),
            0x160..=0x1c4 => Self::LocomotiveCost(index(0x160)),
            453 => Self::Modifier("territory-access-cost"),
            454 => Self::Modifier("steam-available"),
            455 => Self::Modifier("diesel-available"),
            456 => Self::Modifier("electric-available"),
            0x1f7..=0x265 => Self::AddBuilding(index(0x1f7)),
            _ => Self::Unknown(kind),
        }
    }

    /// Whom a standing change can be kept for ([`scope`] bits), as the byte at
    /// `+0x61` of its row in the executable's table. Those that happen at once are
    /// told by what they name.
    pub fn scope(self) -> u8 {
        use scope::{COMPANY, GAME, PLAYER, TERRITORY};
        const ANY: u8 = COMPANY | PLAYER | TERRITORY | GAME;
        match self {
            Self::CompanyCash
            | Self::Confiscate(_)
            | Self::DeactivateCompany
            | Self::CompanyTrackPiecesBuildable => COMPANY,
            Self::PlayerCash
            | Self::Win(_)
            | Self::Lose
            | Self::DeactivatePlayer
            | Self::HumanControl => PLAYER,
            Self::TerritoryAccess => COMPANY | TERRITORY,
            Self::RetireTrains | Self::Destroy(_) => COMPANY | TERRITORY | GAME,
            Self::Variable(owner, _) => match owner {
                Owner::Game => GAME,
                Owner::Company => COMPANY,
                Owner::Player => PLAYER,
                Owner::Territory => TERRITORY,
            },
            Self::EconomyState
            | Self::StartStorm
            | Self::Earthquake(_)
            | Self::AddBuilding(_)
            | Self::CargoPrice(_)
            | Self::Unknown(_) => GAME,
            Self::CargoProduction(_) => ANY,
            Self::LocomotiveAvailable(_) | Self::LocomotiveCost(_) => COMPANY | PLAYER | GAME,
            Self::Modifier(what) => match what {
                "all-cargo-prices" => GAME,
                "stock-price"
                | "credit-rating"
                | "prime-rate"
                | "merger-premium"
                | "track-maintenance"
                | "station-maintenance"
                | "company-overhead"
                | "engine-cost"
                | "steam-engine-cost"
                | "diesel-engine-cost"
                | "electric-engine-cost"
                | "steam-available"
                | "diesel-available"
                | "electric-available" => COMPANY | PLAYER | GAME,
                _ => ANY,
            },
        }
    }
}
