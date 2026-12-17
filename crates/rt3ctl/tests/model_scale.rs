//! The model unit against the world unit (milestone 10 claim C3): over
//! every building type that has a footprint grid and a body model, the
//! model's box against the grid's box. The run needs the installation
//! (`RT3_HOME`) and skips without it, as `rt3ctl`'s other install-backed
//! checks do.

use std::path::Path;

#[test]
fn a_model_unit_is_a_world_unit_to_within_about_a_tenth() {
    let Ok(home) = std::env::var("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the model scale check");
        return;
    };
    let scale =
        rt3ctl::models_cmd::scale(Path::new(&home)).expect("the building types and their models");
    eprintln!("{scale:?}");
    assert_eq!((scale.types, scale.halves), (182, 364));
    assert_eq!(
        (scale.least, scale.middle, scale.greatest),
        (343, 906, 1607)
    );
    // Just over half of them lie within 15 % of one: the models are a
    // little smaller than their obstacle boxes in the middle, and some
    // run past or stop short of them.
    assert_eq!(scale.within, 195, "halves within 15 % of one");
}
