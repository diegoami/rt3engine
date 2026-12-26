//! The funded East Coast, USA run declared in `docs/evidence/rival-industry-v1.md`.
//! `RT3_INDUSTRY_HOME` points to the private vanilla profile with $3M per rival.

use std::path::PathBuf;

use engine::freight::IndustryOwner;
use engine::industry::IndustryRefusal;
use engine::money::{Deal, Opening};
use engine::session::{ScenarioDate, Session, SessionOrder};
use rt3_kit::companies::Line;
use rt3ctl::session_cmd::new_map_session;

#[test]
fn the_funded_vanilla_rivals_look_once_in_november() {
    let Some(home) = std::env::var_os("RT3_INDUSTRY_HOME").map(PathBuf::from) else {
        eprintln!("RT3_INDUSTRY_HOME unset; skipping the funded East Coast industry run");
        return;
    };
    let mut game = new_map_session(&home, "East Coast, USA", 12, 7, true).expect("funded map");
    let opening = game.rivals();
    assert_eq!(opening.len(), 2);
    let funded = [opening[0].id, opening[1].id];
    for rival in opening {
        assert_eq!(rival.books.cash(), 3_000_000.0);
    }
    for month in 1..=12_u8 {
        let date = ScenarioDate { year: 1830, month };
        assert_eq!(game.date(), Some(date));
        let rivals = game.rivals();
        let plants = (month >= 11).then(|| game.industries());
        for id in funded {
            let rival = rivals
                .iter()
                .find(|rival| rival.id == id)
                .expect("an opening company");
            let expected = (month >= 11).then_some(ScenarioDate {
                year: 1830,
                month: 11,
            });
            let assets = rival.books.line(Line::IndustryBuildings, 0).unwrap();
            let profit = rival.books.line(Line::IndustryProfits, 0).unwrap();
            println!(
                "{date}: {} last look {:?}, industry ${assets:.0}, cash ${:.0}, industry profit ${profit:.0}",
                rival.name,
                rival.industry_look,
                rival.books.cash()
            );
            assert_eq!(rival.industry_look, expected, "{} in {date}", rival.name);
            if month < 11 {
                assert_eq!(assets, 0.0, "{} in {date}", rival.name);
                assert_eq!(profit, 0.0, "{} in {date}", rival.name);
            }
            if let Some(plants) = &plants {
                let owned: Vec<_> = plants
                    .iter()
                    .filter(|plant| plant.owner == IndustryOwner::Rival(id))
                    .collect();
                assert_eq!(owned.len(), 1, "{} in {date}", rival.name);
                assert!(assets > 0.0, "{} in {date}", rival.name);
                assert!(matches!(
                    game.check_buy_industry(owned[0].works),
                    Err(IndustryRefusal::NotForSale { .. })
                ));
                if month == 12 {
                    assert_ne!(profit, 0.0, "{} in {date}", rival.name);
                }
            }
        }
        game.step_ticks(30);
        assert_eq!(game.tick(), u64::from(month) * 30);
    }
    let opening = new_map_session(&home, "East Coast, USA", 12, 7, true).expect("same funded map");
    let replayed = Session::replay(opening, game.orders(), game.tick()).expect("replays");
    assert_eq!(replayed.state_digest(), game.state_digest());
}

#[test]
fn a_rivals_industry_and_its_value_transfer_through_a_merger() {
    let Some(home) = std::env::var_os("RT3_INDUSTRY_HOME").map(PathBuf::from) else {
        eprintln!("RT3_INDUSTRY_HOME unset; skipping the funded East Coast merger");
        return;
    };
    let opening = new_map_session(&home, "East Coast, USA", 12, 7, true).expect("funded map");
    let bars = opening.bars().expect("a game with company finances");
    let mut game = opening
        .with_money(Opening {
            cash: 100_000_000,
            company: None,
            railway: false,
            bars,
        })
        .expect("a player with working capital");
    game.step_ticks(300);
    let (works, company) = game
        .industries()
        .into_iter()
        .find_map(|plant| match plant.owner {
            IndustryOwner::Rival(id) => Some((plant.works, id)),
            _ => None,
        })
        .expect("an industry bought by a rival");
    let before = game
        .rivals()
        .into_iter()
        .find(|rival| rival.id == company)
        .expect("its company");
    let assets = before.books.line(Line::IndustryBuildings, 0).unwrap();
    // The player holds some of it, so that the vote does not hang on a few shares.
    for _ in 0..3 {
        let shares = 1_000;
        game.apply(SessionOrder::Deal(Deal::BuySharesOf { company, shares }))
            .expect("shares of it");
    }
    let offer = game.outlook(company, 0).expect("merger prices").most;
    game.apply(SessionOrder::Deal(Deal::OfferMerger {
        company,
        price: offer,
    }))
    .expect("an offer");
    assert!(game.last_vote().expect("a vote").carried);
    let plant = game.industry(works).expect("the same industry");
    assert_eq!(plant.owner, IndustryOwner::Player);
    assert_eq!(plant.owned, Some(assets));
}
