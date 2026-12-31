//! Sines, angles and powers are the same on every machine (#757,
//! `docs/evidence/same-on-every-machine-v1.md`). It needs no installation: whoever builds the
//! program somewhere else runs it there, and the job on Windows does.

use std::path::{Path, PathBuf};

use engine::exact::rounded;

/// Numbers from 0 to 1, of the test's own and always the same.
struct Draws(u64);

impl Draws {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

const COUNT: usize = 200_000;

/// The bits of all results of a function, put into one number. What the platform gives is
/// told beside it (`--nocapture`), and has to be near and no more.
#[test]
fn the_functions_come_to_the_same_bits_everywhere() {
    let mut draws = Draws(0x9e37_79b9_7f4a_7c15);
    let names = ["sin", "cos", "tan", "atan", "asin", "atan2", "power"];
    let mut sums = [0_u64; 7];
    let mut others = [0; 7];
    for turn in 0..COUNT {
        let angle = (draws.next() - 0.5) * [14.0, 1e-3, 1.6, 200.0][turn % 4];
        let single = turn % 5 == 0;
        let angle = if single {
            f64::from(angle as f32)
        } else {
            angle
        };
        let (y, x) = ((draws.next() - 0.5) * 300.0, (draws.next() - 0.5) * 4e4);
        let (part, base) = ((draws.next() - 0.5) * 2.0, draws.next());
        let pairs = [
            (rounded::sin(angle), angle.sin()),
            (rounded::cos(angle), angle.cos()),
            (rounded::tan(angle), angle.tan()),
            (rounded::atan(angle), angle.atan()),
            (rounded::asin(part), part.asin()),
            (rounded::atan2(y, x), y.atan2(x)),
            (rounded::power(base, 24), base.powf(24.0)),
        ];
        for (nth, (own, platform)) in pairs.into_iter().enumerate() {
            let apart = own.to_bits().abs_diff(platform.to_bits());
            assert!(
                apart <= 4,
                "{} of {angle} {y} {x} {part} {base}",
                names[nth]
            );
            others[nth] += usize::from(apart > 0);
            sums[nth] = (sums[nth] ^ own.to_bits()).wrapping_mul(0x100_0000_01b3);
        }
    }
    println!("of {COUNT} the platform has another last digit in {others:?}: {names:?}");
    assert_eq!(
        sums,
        [
            9_609_332_278_616_834_502,
            1_598_615_699_790_497_845,
            5_331_404_975_664_904_942,
            13_715_432_746_839_411_397,
            12_947_837_708_429_809_850,
            11_554_296_953_343_524_774,
            7_830_319_666_079_252_162,
        ]
    );
}

/// What two games asked for that went another way on Windows, and the true results, rounded
/// from a calculation with 400 bits: the opening of *Pacific Coastal* with seed 423, and the
/// track of *Go West!* in the baseline.
#[test]
fn the_angles_of_two_games_are_right() {
    for (name, first, second, right) in ASKED {
        let (first, second) = (f64::from_bits(first), f64::from_bits(second));
        let (own, platform) = match name {
            "sin" => (rounded::sin(first), first.sin()),
            "cos" => (rounded::cos(first), first.cos()),
            "tan" => (rounded::tan(first), first.tan()),
            _ => (rounded::atan2(first, second), first.atan2(second)),
        };
        if platform.to_bits() != right {
            println!(
                "the platform's {name} of {:016x} {:016x} is {:016x} and not {right:016x}",
                first.to_bits(),
                second.to_bits(),
                platform.to_bits()
            );
        }
        assert_eq!(own.to_bits(), right, "{name} of {first} {second}");
    }
}

/// What makes no number of a game in its own words: `f64`'s own functions, which the system's
/// library or the processor answers. Square roots and the four operations are exact.
const PLATFORMS: [&str; 25] = [
    "sin", "cos", "tan", "sin_cos", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh",
    "asinh", "acosh", "atanh", "exp", "exp2", "exp_m1", "ln", "ln_1p", "log2", "log10", "powf",
    "powi", "cbrt", "mul_add",
];

/// The calls of them in a source file, but for its tests and comments. Ours have the same
/// names and are called on `angles` or as `rounded::`.
fn calls(source: &str) -> Vec<String> {
    let end = source
        .find("#[cfg(test)]\nmod tests")
        .unwrap_or(source.len());
    let lines = source[..end].lines().map(str::trim);
    let code = lines.filter(|line| !line.starts_with("//"));
    let mut found = Vec::new();
    for line in code {
        for name in PLATFORMS.iter().chain(&["hypot"]) {
            let ours = [format!("angles.{name}("), format!("angles().{name}(")];
            let rest = ours
                .iter()
                .fold(line.to_string(), |line, one| line.replace(one, ""));
            let there = [
                format!(".{name}("),
                format!("f64::{name}"),
                format!("f32::{name}"),
            ];
            if there.iter().any(|one| rest.contains(one.as_str())) {
                found.push(line.to_string());
                break;
            }
        }
    }
    found
}

fn sources(place: &Path, found: &mut Vec<PathBuf>) {
    if place.is_file() {
        return found.push(place.to_path_buf());
    }
    for entry in std::fs::read_dir(place).expect("a folder") {
        let path = entry.expect("an entry").path();
        let tests = path.file_name().is_some_and(|name| name == "tests.rs");
        if !tests && (path.is_dir() || path.extension().is_some_and(|ending| ending == "rs")) {
            sources(&path, found);
        }
    }
}

#[test]
fn a_call_of_the_platforms_is_seen() {
    let source = "let a = x.sin();\nlet b = angles.atan2(y, x) + rounded::cos(a);\n\
                  // y.cos()\nlet c = f64::hypot(a, b);\n#[cfg(test)]\nmod tests { x.tan() }";
    let source = source.replace("mod tests {", "mod tests {\n");
    assert_eq!(
        calls(&source),
        ["let a = x.sin();", "let c = f64::hypot(a, b);"]
    );
}

/// What only draws: no order and no number of a game comes from there.
const DRAWING: [&str; 3] = ["scene.rs", "session_scene.rs", "view.rs"];

/// Nothing that a game or the bot decides by asks the platform, but for the one place where
/// the games begun before `angles` 1 do.
#[test]
fn no_game_asks_the_platform() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for place in [
        "engine/src",
        "rt3-kit/src",
        "client-core/src",
        "rt3ctl/src/boot_cmd.rs",
        "rt3ctl/src/session_cmd.rs",
        "rt3ctl/src/player.rs",
        "rt3ctl/src/player",
        "rt3ctl/src/experiment",
        "rt3ctl/src/mirror.rs",
        "rt3ctl/src/mirror",
    ] {
        sources(&crates.join(place), &mut files);
    }
    assert!(files.len() > 100, "{}", files.len());
    let drawing = |file: &PathBuf| {
        file.parent()
            .is_some_and(|place| place.ends_with("client-core/src"))
            && DRAWING.iter().any(|name| file.ends_with(name))
    };
    for file in files.into_iter().filter(|file| !drawing(file)) {
        let source = std::fs::read_to_string(&file)
            .expect("text")
            .replace('\r', "");
        let found = calls(&source);
        let old_way = |line: &String| {
            line.starts_with("Angles::Platform =>") || line == "self.sin_cos(angle).0"
        };
        let found = found.into_iter();
        let found: Vec<String> = match file.ends_with("engine/src/exact.rs") {
            true => found.filter(|line| !old_way(line)).collect(),
            false => found.collect(),
        };
        assert!(found.is_empty(), "{}: {found:#?}", file.display());
    }
}

#[rustfmt::skip]
const ASKED: [(&str, u64, u64, u64); 148] = [
    ("atan2", 0x0000000000000000, 0xc057000000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc067000000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc071400000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc077000000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc07cc00000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc081400000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc089e00000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc08cc00000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc08fa00000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc091400000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc098700000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc099e00000000000, 0x400921fb54442d18),
    ("atan2", 0x0000000000000000, 0xc0b0e40000000000, 0x400921fb54442d18),
    ("atan2", 0x4057000000000000, 0x0000000000000000, 0x3ff921fb54442d18),
    ("atan2", 0x4057000000000000, 0x4057000000000000, 0x3fe921fb54442d18),
    ("atan2", 0x4057000000000000, 0xc057000000000000, 0x4002d97c7f3321d2),
    ("atan2", 0x4067000000000000, 0x0000000000000000, 0x3ff921fb54442d18),
    ("atan2", 0x4067000000000000, 0x4067000000000000, 0x3fe921fb54442d18),
    ("atan2", 0x4067000000000000, 0xc067000000000000, 0x4002d97c7f3321d2),
    ("atan2", 0x4071400000000000, 0x0000000000000000, 0x3ff921fb54442d18),
    ("atan2", 0x4071400000000000, 0x4071400000000000, 0x3fe921fb54442d18),
    ("atan2", 0x4071400000000000, 0xc071400000000000, 0x4002d97c7f3321d2),
    ("atan2", 0x4077000000000000, 0xc077000000000000, 0x4002d97c7f3321d2),
    ("atan2", 0x407cc00000000000, 0xc07cc00000000000, 0x4002d97c7f3321d2),
    ("atan2", 0x4089e00000000000, 0x0000000000000000, 0x3ff921fb54442d18),
    ("atan2", 0x4091400000000000, 0x0000000000000000, 0x3ff921fb54442d18),
    ("atan2", 0x40a6480000000000, 0x0000000000000000, 0x3ff921fb54442d18),
    ("atan2", 0xc057000000000000, 0x0000000000000000, 0xbff921fb54442d18),
    ("atan2", 0xc057000000000000, 0xc057000000000000, 0xc002d97c7f3321d2),
    ("atan2", 0xc05aa80000000000, 0xc022a65800000000, 0xbffa8749d2fba629),
    ("atan2", 0xc067000000000000, 0x0000000000000000, 0xbff921fb54442d18),
    ("atan2", 0xc067000000000000, 0xc067000000000000, 0xc002d97c7f3321d2),
    ("atan2", 0xc071400000000000, 0x0000000000000000, 0xbff921fb54442d18),
    ("atan2", 0xc071400000000000, 0xc071400000000000, 0xc002d97c7f3321d2),
    ("atan2", 0xc077000000000000, 0x0000000000000000, 0xbff921fb54442d18),
    ("atan2", 0xc077000000000000, 0xc077000000000000, 0xc002d97c7f3321d2),
    ("atan2", 0xc07cc00000000000, 0x0000000000000000, 0xbff921fb54442d18),
    ("atan2", 0xc081400000000000, 0x0000000000000000, 0xbff921fb54442d18),
    ("atan2", 0xc081400000000000, 0xc081400000000000, 0xc002d97c7f3321d2),
    ("atan2", 0xc087000000000000, 0xc087000000000000, 0xc002d97c7f3321d2),
    ("atan2", 0xc08cc00000000000, 0xc08cc00000000000, 0xc002d97c7f3321d2),
    ("cos", 0x0000000000000000, 0x0, 0x3ff0000000000000),
    ("cos", 0x3fc41b2f769cf0e0, 0x0, 0x3fef9b24942fe45c),
    ("cos", 0x3fd41b2f769cf0e0, 0x0, 0x3fee6f0e134454ff),
    ("cos", 0x3fde28c731eb6950, 0x0, 0x3fec83201d3d2c6d),
    ("cos", 0x3fe41b2f769cf0e0, 0x0, 0x3fe9e3779b97f4a8),
    ("cos", 0x3fe921fb54442d18, 0x0, 0x3fe6a09e667f3bcd),
    ("cos", 0x3fee28c731eb6950, 0x0, 0x3fe2cf2304755a5e),
    ("cos", 0x3ff197c987c952c4, 0x0, 0x3fdd0e2e2b44de01),
    ("cos", 0x3ff41b2f769cf0e0, 0x0, 0x3fd3c6ef372fe950),
    ("cos", 0x3ff69e9565708efc, 0x0, 0x3fc4060b67a85377),
    ("cos", 0x3ff921fb54442d18, 0x0, 0x3c91a62633145c07),
    ("cos", 0x3ffba5614317cb34, 0x0, 0xbfc4060b67a85373),
    ("cos", 0x3ffe28c731eb6950, 0x0, 0xbfd3c6ef372fe94e),
    ("cos", 0x40005616905f83b6, 0x0, 0xbfdd0e2e2b44ddff),
    ("cos", 0x400197c987c952c4, 0x0, 0xbfe2cf2304755a5d),
    ("cos", 0x4002d97c7f3321d2, 0x0, 0xbfe6a09e667f3bcc),
    ("cos", 0x40041b2f769cf0e0, 0x0, 0xbfe9e3779b97f4a7),
    ("cos", 0x4004f1a5a0000000, 0x0, 0xbfebb6789be662f6),
    ("cos", 0x40055ce26e06bfee, 0x0, 0xbfec83201d3d2c6c),
    ("cos", 0x40069e9565708efc, 0x0, 0xbfee6f0e134454ff),
    ("cos", 0x4007e0485cda5e0a, 0x0, 0xbfef9b24942fe45b),
    ("cos", 0x400921fa00000000, 0x0, 0xbfefffffffff8eef),
    ("cos", 0x400921fb54442d18, 0x0, 0xbff0000000000000),
    ("cos", 0x400a63ae4badfc26, 0x0, 0xbfef9b24942fe45c),
    ("cos", 0x400ba5614317cb34, 0x0, 0xbfee6f0e13445500),
    ("cos", 0x400ce7143a819a42, 0x0, 0xbfec83201d3d2c6d),
    ("cos", 0x400d524e60000000, 0x0, 0xbfebb67decf6e257),
    ("cos", 0x400e28c731eb6950, 0x0, 0xbfe9e3779b97f4a9),
    ("cos", 0x400f6a7a2955385e, 0x0, 0xbfe6a09e667f3bce),
    ("cos", 0x40105616905f83b6, 0x0, 0xbfe2cf2304755a5f),
    ("cos", 0x4010f6f00c146b3d, 0x0, 0xbfdd0e2e2b44de03),
    ("cos", 0x401197c987c952c4, 0x0, 0xbfd3c6ef372fe952),
    ("cos", 0x401238a3037e3a4b, 0x0, 0xbfc4060b67a8537b),
    ("cos", 0x4012d97c7f3321d2, 0x0, 0xbcaa79394c9e8a0a),
    ("cos", 0x4014f1a5a0000000, 0x0, 0x3fdffff01322df74),
    ("cos", 0xbfc41b2f769cf0e0, 0x0, 0x3fef9b24942fe45c),
    ("cos", 0xbfd41b2f769cf0e0, 0x0, 0x3fee6f0e134454ff),
    ("cos", 0xbfde28c731eb6950, 0x0, 0x3fec83201d3d2c6d),
    ("cos", 0xbfe41b2f769cf0e0, 0x0, 0x3fe9e3779b97f4a8),
    ("cos", 0xbfe921fb54442d18, 0x0, 0x3fe6a09e667f3bcd),
    ("cos", 0xbfee28c731eb6950, 0x0, 0x3fe2cf2304755a5e),
    ("cos", 0xbff197c987c952c4, 0x0, 0x3fdd0e2e2b44de01),
    ("cos", 0xbff41b2f769cf0e0, 0x0, 0x3fd3c6ef372fe950),
    ("cos", 0xbff69e9565708efc, 0x0, 0x3fc4060b67a85377),
    ("cos", 0xbff921fb54442d18, 0x0, 0x3c91a62633145c07),
    ("cos", 0xc002d97c7f3321d2, 0x0, 0xbfe6a09e667f3bcc),
    ("cos", 0xc00921fb54442d18, 0x0, 0xbff0000000000000),
    ("cos", 0xc00a63ae4badfc26, 0x0, 0xbfef9b24942fe45c),
    ("cos", 0xc00ba5614317cb34, 0x0, 0xbfee6f0e13445500),
    ("cos", 0xc00ce7143a819a42, 0x0, 0xbfec83201d3d2c6d),
    ("cos", 0xc00e28c731eb6950, 0x0, 0xbfe9e3779b97f4a9),
    ("cos", 0xc00f6a7a2955385e, 0x0, 0xbfe6a09e667f3bce),
    ("cos", 0xc01756d800000000, 0x0, 0x3fecd63c7992a112),
    ("sin", 0x0000000000000000, 0x0, 0x0000000000000000),
    ("sin", 0x3fc41b2f769cf0e0, 0x0, 0x3fc4060b67a85375),
    ("sin", 0x3fd41b2f769cf0e0, 0x0, 0x3fd3c6ef372fe94f),
    ("sin", 0x3fde28c731eb6950, 0x0, 0x3fdd0e2e2b44de00),
    ("sin", 0x3fe41b2f769cf0e0, 0x0, 0x3fe2cf2304755a5e),
    ("sin", 0x3fe921fb54442d18, 0x0, 0x3fe6a09e667f3bcc),
    ("sin", 0x3fee28c731eb6950, 0x0, 0x3fe9e3779b97f4a8),
    ("sin", 0x3ff197c987c952c4, 0x0, 0x3fec83201d3d2c6c),
    ("sin", 0x3ff41b2f769cf0e0, 0x0, 0x3fee6f0e134454ff),
    ("sin", 0x3ff69e9565708efc, 0x0, 0x3fef9b24942fe45c),
    ("sin", 0x3ff921fb54442d18, 0x0, 0x3ff0000000000000),
    ("sin", 0x3ffba5614317cb34, 0x0, 0x3fef9b24942fe45c),
    ("sin", 0x3ffe28c731eb6950, 0x0, 0x3fee6f0e13445500),
    ("sin", 0x40005616905f83b6, 0x0, 0x3fec83201d3d2c6d),
    ("sin", 0x400197c987c952c4, 0x0, 0x3fe9e3779b97f4a8),
    ("sin", 0x4002d97c7f3321d2, 0x0, 0x3fe6a09e667f3bcd),
    ("sin", 0x40041b2f769cf0e0, 0x0, 0x3fe2cf2304755a5f),
    ("sin", 0x4004f1a5a0000000, 0x0, 0x3fe00003fb36c955),
    ("sin", 0x40055ce26e06bfee, 0x0, 0x3fdd0e2e2b44de02),
    ("sin", 0x40069e9565708efc, 0x0, 0x3fd3c6ef372fe951),
    ("sin", 0x4007e0485cda5e0a, 0x0, 0x3fc4060b67a85379),
    ("sin", 0x400921fa00000000, 0x0, 0x3ec54442d184507d),
    ("sin", 0x400921fb54442d18, 0x0, 0x3ca1a62633145c07),
    ("sin", 0x400a63ae4badfc26, 0x0, 0xbfc4060b67a85370),
    ("sin", 0x400ba5614317cb34, 0x0, 0xbfd3c6ef372fe94d),
    ("sin", 0x400ce7143a819a42, 0x0, 0xbfdd0e2e2b44ddff),
    ("sin", 0x400d524e60000000, 0x0, 0xbfdffff58b8f09fe),
    ("sin", 0x400e28c731eb6950, 0x0, 0xbfe2cf2304755a5d),
    ("sin", 0x400f6a7a2955385e, 0x0, 0xbfe6a09e667f3bcc),
    ("sin", 0x40105616905f83b6, 0x0, 0xbfe9e3779b97f4a7),
    ("sin", 0x4010f6f00c146b3d, 0x0, 0xbfec83201d3d2c6c),
    ("sin", 0x401197c987c952c4, 0x0, 0xbfee6f0e134454ff),
    ("sin", 0x401238a3037e3a4b, 0x0, 0xbfef9b24942fe45b),
    ("sin", 0x4012d97c7f3321d2, 0x0, 0xbff0000000000000),
    ("sin", 0x4014f1a5a0000000, 0x0, 0xbfebb67f813a68cd),
    ("sin", 0xbfc41b2f769cf0e0, 0x0, 0xbfc4060b67a85375),
    ("sin", 0xbfd41b2f769cf0e0, 0x0, 0xbfd3c6ef372fe94f),
    ("sin", 0xbfde28c731eb6950, 0x0, 0xbfdd0e2e2b44de00),
    ("sin", 0xbfe41b2f769cf0e0, 0x0, 0xbfe2cf2304755a5e),
    ("sin", 0xbfe921fb54442d18, 0x0, 0xbfe6a09e667f3bcc),
    ("sin", 0xbfee28c731eb6950, 0x0, 0xbfe9e3779b97f4a8),
    ("sin", 0xbff197c987c952c4, 0x0, 0xbfec83201d3d2c6c),
    ("sin", 0xbff41b2f769cf0e0, 0x0, 0xbfee6f0e134454ff),
    ("sin", 0xbff69e9565708efc, 0x0, 0xbfef9b24942fe45c),
    ("sin", 0xbff921fb54442d18, 0x0, 0xbff0000000000000),
    ("sin", 0xc002d97c7f3321d2, 0x0, 0xbfe6a09e667f3bcd),
    ("sin", 0xc00921fb54442d18, 0x0, 0xbca1a62633145c07),
    ("sin", 0xc00a63ae4badfc26, 0x0, 0x3fc4060b67a85370),
    ("sin", 0xc00ba5614317cb34, 0x0, 0x3fd3c6ef372fe94d),
    ("sin", 0xc00ce7143a819a42, 0x0, 0x3fdd0e2e2b44ddff),
    ("sin", 0xc00e28c731eb6950, 0x0, 0x3fe2cf2304755a5d),
    ("sin", 0xc00f6a7a2955385e, 0x0, 0x3fe6a09e667f3bcc),
    ("sin", 0xc01756d800000000, 0x0, 0x3fdbbe8574a513d7),
    ("tan", 0x3fd921fb54442d18, 0x0, 0x3fda827999fcef32),
];
