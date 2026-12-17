//! The executable's rules for a vehicle type's models, over the whole
//! catalogue (milestone 10 claim C3; `docs/evidence/rt3-exe-assets-v1.md`).
//! The run needs the installation (`RT3_HOME`) and skips without it, as
//! `rt3ctl`'s other install-backed checks do.

use std::path::Path;

#[test]
fn the_executables_rules_hold_over_the_whole_catalogue() {
    let Ok(home) = std::env::var("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the vehicle model rules check");
        return;
    };
    let vehicles =
        rt3ctl::models_cmd::vehicles(Path::new(&home)).expect("the catalogue and the archives");
    // Every type has a body and a texture; all but the executable's own
    // thirteen special engines have a LengthPoint.
    assert_eq!(vehicles.kinds.values().sum::<usize>(), 145);
    assert_eq!(
        (vehicles.kinds[&2], vehicles.kinds[&3], vehicles.kinds[&1]),
        (66, 33, 37)
    );
    assert_eq!((vehicles.with_body, vehicles.with_points), (145, 132));
    assert_eq!(vehicles.without_body, Vec::<String>::new());
    assert_eq!(
        vehicles.without_points.len(),
        13,
        "{:?}",
        vehicles.without_points
    );
    assert_eq!(vehicles.without_texture, 0);
    assert_eq!((vehicles.most_trucks, vehicles.most_wheel_sets), (3, 16));
    // The texture is the `id`, or the `short` name where the two differ.
    assert_eq!(vehicles.family, [126, 19, 0]);
    // Every tender is one engine's, and every engine ending in a tender's
    // name has it.
    assert_eq!(vehicles.tenders, [33, 33, 33]);
    let named = |id: &str| {
        vehicles
            .named
            .get(id)
            .unwrap_or_else(|| panic!("{id} is reported"))
    };
    let planet = named("PlanetL");
    assert_eq!(planet.couplers, Some((6426, -9515)));
    assert_eq!(planet.axles, Some((2140, -4195)));
    assert_eq!(
        (
            planet.wheel_sets,
            planet.trucks,
            planet.images,
            planet.tender.as_deref()
        ),
        (4, 0, 7, Some("PlanetT"))
    );
    assert_eq!(planet.texture, "PlanetL");
    let box_car = named("BoxA");
    assert_eq!(box_car.couplers, Some((7589, -6194)));
    assert_eq!(
        (
            box_car.wheel_sets,
            box_car.images,
            box_car.tender.as_deref()
        ),
        (4, 6, None)
    );
    // The short name is the texture where no resource opens under the id.
    assert_eq!(named("242_A1L").texture, "242_A1");
    assert_eq!(named("242_A1L").couplers, None);
    // A diesel has trucks, and no tender.
    let diesel = named("AMD103L");
    assert_eq!(
        (diesel.trucks, diesel.wheel_sets, diesel.tender.as_deref()),
        (2, 0, None)
    );
    assert_eq!(diesel.couplers, Some((42901, -43564)));
}
