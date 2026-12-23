//! The rules of [`engine::pull`] against the twelve trains of the installation's second
//! tutorial (#413), and what the installation's locomotives and cars are. Both skip
//! themselves without `RT3_HOME`.

use std::path::PathBuf;

use engine::pull::Stock;

#[path = "../examples/train_motion_against_saves.rs"]
#[allow(dead_code)]
mod motion;

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the trains of the tutorial");
    }
    home
}

#[test]
fn the_tutorials_trains_move_and_cost_as_the_rules_say() {
    let Some(home) = home() else { return };
    let stock = Stock::read(&home).expect("locomotives and cars");
    let bytes = std::fs::read(home.join("Data/Tutorial/Tutorial_2.gmp")).expect("the tutorial");
    let upkeep = motion::upkeep(&home);
    let trains = motion::readings(&bytes, &stock, &upkeep).expect("its trains");
    assert_eq!(trains.len(), 12);
    let mut run = 0;
    for one in &trains {
        if let Some([saved, rule]) = one.reach {
            assert!((rule / saved - 1.0).abs() < 0.005, "{one:?}");
            run += 1;
        }
    }
    assert_eq!(run, 7, "those that were not standing");
    let years: Vec<f64> = trains.iter().flat_map(|one| one.upkeep.clone()).collect();
    let exact = years.iter().filter(|off| **off < 1e-6).count();
    assert_eq!((exact, years.len()), (52, 53));
}

#[test]
fn the_installations_locomotives_and_cars_have_their_weights() {
    let Some(home) = home() else { return };
    let stock = Stock::read(&home).expect("locomotives and cars");
    assert_eq!(stock.engines.len(), 66);
    let planet = stock.engine("Planet Loco").expect("a Planet");
    let numbers = [planet.top_speed, planet.weight, planet.fuel];
    assert_eq!((numbers, planet.gathers), ([25.0, 25.0, 10.0], 2));
    assert!((planet.free - 10.1).abs() < 1e-3 && (planet.fiftieth - 1.7).abs() < 1e-3);
    assert_eq!(stock.usual_cars(1840), [5.0, 3.0]);
    assert_eq!(stock.usual_cars(1950), [40.0, 27.0]);
    // Every cargo has a car in every year that its kind is built.
    assert_eq!(stock.cargo.len(), 41);
    assert_eq!(
        (stock.car("Coal", 1899), stock.car("Oil", 1850)),
        (10.0, 10.0)
    );
}
