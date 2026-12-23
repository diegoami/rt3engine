//! The models of a vehicle type, as the executable names them.
//!
//! Read from `RT3.exe` with the Ghidra project
//! (`docs/evidence/rt3-exe-assets-v1.md`, milestone 10 claim C3): a vehicle
//! type is a `.car` record ([`crate::typed::CarType`]), and the executable
//! names its models from the record's `id`, choosing the texture's family
//! from the record's `short` and `id` with tests on which resource opens.
//! The rules take names and a predicate; nothing here reads an archive.

use crate::three_dp;

/// The kind of `.car` record that is an engine's own body (the record of a
/// `.lco` locomotive).
pub const LOCOMOTIVE_KIND: u32 = 2;

/// The kind of `.car` record that is a tender.
pub const TENDER_KIND: u32 = 3;

/// The last number a type's parts are tried under.
const LAST_NUMBER: u32 = 254;

/// The texture family of a vehicle type, as the executable chooses it
/// (`0x0045d4f3` to `0x0045d61b`): `short` when a resource of that name
/// opens; else `id` when one of that name opens; else `id` when
/// `<id>_C.tga` opens; else `id` with an `l` added, when that with `_C.tga`
/// opens; else `id` when `<id>_C.tga` opens; else `short` — or `id`, when
/// the record has no short.
pub fn texture_family(id: &str, short: Option<&str>, opens: impl Fn(&str) -> bool) -> String {
    let short = short.unwrap_or(id);
    if opens(short) {
        return short.to_string();
    }
    if opens(id) || opens(&format!("{id}_C.tga")) {
        return id.to_string();
    }
    let with_l = format!("{id}l");
    if opens(&format!("{with_l}_C.tga")) {
        return with_l;
    }
    if opens(&format!("{id}_C.tga")) {
        return id.to_string();
    }
    short.to_string()
}

/// The tender of the engine whose `.car` record has `id`: the same with the
/// last `L` turned to `T`; `None` for an `id` that does not end in one.
pub fn tender_id(id: &str) -> Option<String> {
    let stem = id.strip_suffix('L').or_else(|| id.strip_suffix('l'))?;
    Some(format!("{stem}T"))
}

/// The model name of a vehicle type's body.
pub fn body(id: &str) -> String {
    format!("{id}_Body.3dp")
}

/// The model name of a point model of a vehicle type: `LengthPoint` or
/// `TrackPoint`.
pub fn point_model(id: &str, which: &str) -> String {
    format!("{id}_{which}.3dp")
}

/// Which of a type's parts the installation holds (`0x0045d7e9` to
/// `0x0045dd50`): the body; the trucks `<id>_Truck<N>.3dp`, numbered from
/// 1 while they open; the wheel sets `<id>_Bogie<N>.3dp`, or for a number
/// the misspelt `<id>_Boggie<N>.3dp`, numbered from 1 while either opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub body: bool,
    pub trucks: u32,
    pub wheel_sets: u32,
    /// How many of the wheel sets open under the misspelt name only.
    pub misspelt: u32,
}

impl Parts {
    /// The parts of `id` against which resources open.
    pub fn of(id: &str, opens: impl Fn(&str) -> bool) -> Parts {
        let numbered = |stem: &str| {
            (1..=LAST_NUMBER)
                .take_while(|n| opens(&format!("{stem}{n}.3dp")))
                .count()
        };
        let trucks = numbered(&format!("{id}_Truck")) as u32;
        let mut wheel_sets = 0;
        let mut misspelt = 0;
        for n in 1..=LAST_NUMBER {
            if opens(&format!("{id}_Bogie{n}.3dp")) {
                wheel_sets += 1;
            } else if opens(&format!("{id}_Boggie{n}.3dp")) {
                wheel_sets += 1;
                misspelt += 1;
            } else {
                break;
            }
        }
        Parts {
            body: opens(&body(id)),
            trucks,
            wheel_sets,
            misspelt,
        }
    }
}

/// The two points of a type's `LengthPoint` or `TrackPoint` model, as the
/// executable reads them (`0x0045d67c` to `0x0045d7e9`): each mesh's first
/// vertex, a front and a rear point on the vehicle's axis (`+` forward).
/// `None` for a model without two meshes of a vertex. One type, the
/// *Consolidation*, has them the other way round; the greater is taken for the
/// front (declared).
pub fn points(model: &three_dp::Model) -> Option<(f32, f32)> {
    let mut meshes = model.meshes();
    let front = meshes.next()?.positions.first()?[1];
    let rear = meshes.next()?.positions.first()?[1];
    Some((front.max(rear), front.min(rear)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texture_family_is_the_short_name_unless_a_resource_opens_under_the_id() {
        let none = |_: &str| false;
        assert_eq!(texture_family("242_A1L", Some("242_A1"), none), "242_A1");
        assert_eq!(texture_family("PlanetL", None, none), "PlanetL");
        assert_eq!(
            texture_family("242_A1L", Some("242_A1"), |name| name == "242_A1"),
            "242_A1"
        );
        assert_eq!(
            texture_family("242_A1L", Some("242_A1"), |name| name == "242_A1L"),
            "242_A1L"
        );
        assert_eq!(
            texture_family("242_A1L", Some("242_A1"), |name| name == "242_A1L_C.tga"),
            "242_A1L"
        );
        assert_eq!(
            texture_family("BigBoy", Some("BigBoy"), |name| name == "BigBoyl_C.tga"),
            "BigBoyl"
        );
    }

    #[test]
    fn a_tender_is_its_engines_id_with_the_last_letter_turned() {
        assert_eq!(tender_id("AMER440L").as_deref(), Some("AMER440T"));
        assert_eq!(tender_id("beuth222l").as_deref(), Some("beuth222T"));
        assert_eq!(tender_id("GG1").as_deref(), None);
        assert_eq!(tender_id("").as_deref(), None);
    }

    #[test]
    fn parts_are_numbered_from_one_while_they_open() {
        let held = [
            "PlanetL_Body.3dp",
            "PlanetL_Bogie1.3dp",
            "PlanetL_Bogie2.3dp",
            "PlanetL_Bogie4.3dp",
            "MogulL_Body.3dp",
            "MogulL_Truck1.3dp",
            "MogulL_Truck2.3dp",
            "MogulL_Truck3.3dp",
            "Odd_Body.3dp",
            "Odd_Bogie1.3dp",
            "Odd_Boggie2.3dp",
        ];
        let opens = |name: &str| held.contains(&name);
        assert_eq!(
            Parts::of("PlanetL", opens),
            Parts {
                body: true,
                trucks: 0,
                wheel_sets: 2,
                misspelt: 0,
            },
            "the third does not open, so the fourth is not asked for"
        );
        assert_eq!(Parts::of("MogulL", opens).trucks, 3);
        assert_eq!(Parts::of("Odd", opens).misspelt, 1);
        assert_eq!(
            Parts::of("None", opens),
            Parts {
                body: false,
                trucks: 0,
                wheel_sets: 0,
                misspelt: 0,
            }
        );
    }
}
