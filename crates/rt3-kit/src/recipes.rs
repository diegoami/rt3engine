//! What a building makes and consumes: every field of a `.bca` record.
//!
//! [`crate::typed::BuildingBehavior`] checks a record's structure and keeps
//! its cost and scripts. This module reads the whole record, header, rules
//! and trailer, under the names `docs/evidence/industry-recipes-v1.md`
//! derives from the executable (`RT3.exe` parser `0x004120b0`, production
//! `0x004101e0`). Cargo is kept by name; the original resolves it to an index
//! at load.

use std::path::Path;

use crate::typed::{f32_at, fixed_name, i32_at, u32_at, TypedError};

const VERSION: i32 = 1010;
const HEADER: usize = 55;
pub(crate) const RULE: usize = 188;
const TRAILER: usize = 169;
const RULE_INPUTS: usize = 0x30;
const INPUT: usize = 28;
const MAX_INPUTS: usize = 5;

/// The record's class byte (header `+0x32`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildingClass {
    House,
    /// Stations, service towers and maintenance facilities.
    Railroad,
    Industry,
    /// Buildings a town grows for itself (church, museum, retail).
    Municipal,
    /// Buildings that serve a station's passengers (hotel, tavern).
    StationSupport,
    Dummy,
}

impl BuildingClass {
    fn from_byte(value: u8) -> Option<BuildingClass> {
        Some(match value {
            0 => BuildingClass::House,
            1 => BuildingClass::Railroad,
            2 => BuildingClass::Industry,
            3 => BuildingClass::Municipal,
            4 => BuildingClass::StationSupport,
            5 => BuildingClass::Dummy,
            _ => return None,
        })
    }
}

/// An amount of one cargo, in carloads.
#[derive(Debug, Clone, PartialEq)]
pub struct Quantity {
    pub cargo: String,
    pub loads: f32,
}

/// One 188-byte rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    /// The product of one run, or `None` for a rule that only consumes (its
    /// kind word is 1 and its name field a placeholder, `{Demand Only}`).
    pub output: Option<Quantity>,
    /// What one run consumes, at most five cargoes. For a rule that only
    /// consumes, the loads are wanted per year.
    pub inputs: Vec<Quantity>,
    /// First and last year the rule applies, both inclusive. The original
    /// raises the first to the latest cutoff among the rule's cargoes; see
    /// [`Rule::first_year_with`].
    pub years: (i16, i16),
    /// The rule waits for the building's upgrade. False in every shipped rule.
    pub upgraded_only: bool,
    /// The rule stops at the building's upgrade. False in every shipped rule.
    pub before_upgrade_only: bool,
    /// The rule runs like any other and the building's window does not show it:
    /// the community patch's mark, 2 in the word at `+0x28`
    /// (`docs/evidence/profile-catalogues-v1.md`). False in all of 1.05's.
    pub hidden: bool,
}

impl Rule {
    /// Whether the rule applies (`0x00412560`), leaving aside whether the
    /// scenario offers its cargoes.
    pub fn applies(&self, year: i16, upgraded: bool) -> bool {
        self.years.0 <= year
            && year <= self.years.1
            && !(self.upgraded_only && !upgraded)
            && !(self.before_upgrade_only && upgraded)
    }

    /// The first year once each cargo's availability cutoff is counted, as
    /// the parser does. `cutoff` returns a cargo's cutoff year
    /// (`CargoType::icon`), or `None` for an unknown cargo, which is skipped.
    pub fn first_year_with(&self, cutoff: impl Fn(&str) -> Option<u32>) -> i64 {
        self.output
            .iter()
            .chain(&self.inputs)
            .filter_map(|q| cutoff(&q.cargo))
            .map(i64::from)
            .fold(i64::from(self.years.0), i64::max)
    }

    pub(crate) fn parse(d: &[u8]) -> Result<Rule, String> {
        let count = i32_at(d, 0x2c);
        let count = usize::try_from(count)
            .ok()
            .filter(|n| *n <= MAX_INPUTS)
            .ok_or_else(|| format!("rule has {count} inputs"))?;
        let mut inputs = Vec::with_capacity(count);
        for i in 0..count {
            let q = &d[RULE_INPUTS + i * INPUT..RULE_INPUTS + (i + 1) * INPUT];
            inputs.push(Quantity {
                cargo: fixed_name(&q[..20])?,
                loads: loads(f32_at(q, 24))?,
            });
        }
        let output = match u32_at(d, 0) {
            0 => Some(Quantity {
                cargo: fixed_name(&d[8..28])?,
                loads: loads(f32_at(d, 4))?,
            }),
            1 => None,
            kind => return Err(format!("unknown rule kind {kind}")),
        };
        let years = u32_at(d, 0x20);
        // 1.05 takes any number here for "until the upgrade" and has only 0.
        let word = u32_at(d, 0x28);
        let hidden = word & 2 != 0;
        Ok(Rule {
            output,
            inputs,
            years: (years as u16 as i16, (years >> 16) as u16 as i16),
            upgraded_only: u32_at(d, 0x24) != 0,
            before_upgrade_only: word != 0 && !hidden,
            hidden,
        })
    }
}

fn loads(value: f32) -> Result<f32, String> {
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(format!("bad quantity {value}"))
    }
}

/// A `.bca` record.
#[derive(Debug, Clone, PartialEq)]
pub struct Industry {
    /// The behavior name a `.bty` refers to.
    pub name: String,
    /// The trailer's longer name (`Cattle Ranch` for `FarmCattle`).
    pub label: String,
    /// Base cost in dollars.
    pub cost: u32,
    /// The first year the type is offered (`0x00412510`). Zero on types that
    /// are always available.
    pub first_year: i16,
    /// Output a year of the rules that take inputs, before the upgrade. The
    /// original spreads it over those that apply.
    pub capacity: f32,
    pub class: BuildingClass,
    /// The words at `+0x3b` and `+0x3f`: a company can build the type, and can
    /// buy a standing one. Inferred from the corpus and from where the
    /// executable tests them (`0x00509d80`, `0x004b6fe0`).
    pub can_build: bool,
    pub can_buy: bool,
    /// Whether the type has an upgrade. The stored cost and increase that
    /// precede the flag are replaced at load; see [`Industry::upgrade_cost`].
    pub upgradeable: bool,
    pub stored_upgrade_cost: u32,
    pub stored_upgrade_increase: f32,
    /// 0 to 4: small, medium and large station, service tower, maintenance.
    /// Zero, and meaningless, outside [`BuildingClass::Railroad`].
    pub railroad_kind: u8,
    /// Weights for the game's choice of a municipal building to add
    /// (`0x00412ca0`), one for each of five ascending ranges of a figure of
    /// the town. That figure is open.
    pub town_weights: [i32; 5],
    /// Weights for passengers, mail and troops, two each: at a destination
    /// and at an origin.
    pub express: [[f32; 2]; 3],
    /// 1 hotel, 2 tavern, 3 post office, 4 customs house; otherwise 0.
    pub support_kind: u8,
    pub is_port: bool,
    pub is_warehouse: bool,
    pub rules: Vec<Rule>,
}

impl Industry {
    pub fn parse(path: &Path, d: &[u8]) -> Result<Industry, TypedError> {
        let fail = |detail: String| TypedError::new(path, detail);
        if d.len() < HEADER + TRAILER {
            return Err(fail(format!("truncated: {} bytes", d.len())));
        }
        let version = i32_at(d, 0);
        if version != VERSION {
            return Err(fail(format!("unsupported .bca version {version}")));
        }
        let body = d.len() - HEADER - TRAILER;
        let count = u32_at(d, 0x33);
        if !body.is_multiple_of(RULE) || body / RULE != count as usize {
            return Err(fail(format!(
                "count {count} does not fit {} bytes",
                d.len()
            )));
        }
        let mut rules = Vec::with_capacity(body / RULE);
        for (i, rule) in d[HEADER..HEADER + body]
            .as_chunks::<RULE>()
            .0
            .iter()
            .enumerate()
        {
            rules.push(Rule::parse(rule).map_err(|e| fail(format!("rule {i}: {e}")))?);
        }
        let t = &d[HEADER + body..];
        Ok(Industry {
            name: fixed_name(&d[4..34]).map_err(fail)?,
            label: fixed_name(&t[20..81]).map_err(fail)?,
            cost: u32_at(d, 0x22),
            first_year: u32_at(d, 0x26) as u16 as i16,
            capacity: loads(f32_at(d, 0x2a)).map_err(fail)?,
            class: BuildingClass::from_byte(d[0x32])
                .ok_or_else(|| fail(format!("unknown class {}", d[0x32])))?,
            can_build: u32_at(t, 0) != 0,
            can_buy: u32_at(t, 4) != 0,
            stored_upgrade_cost: u32_at(t, 8),
            stored_upgrade_increase: f32_at(t, 12),
            upgradeable: u32_at(t, 16) != 0,
            railroad_kind: t[81],
            town_weights: std::array::from_fn(|i| i32_at(t, 82 + 4 * i)),
            express: std::array::from_fn(|i| [f32_at(t, 102 + 8 * i), f32_at(t, 106 + 8 * i)]),
            support_kind: t[126],
            is_port: t[127] != 0,
            is_warehouse: t[128] != 0,
            rules,
        })
    }

    /// The rules that make something.
    pub fn recipes(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter().filter(|r| r.output.is_some())
    }

    /// Whether the original counts the type as a factory (its record word
    /// `+0x78c`, `0x00411ce0`): an industry that makes nothing, or one with no
    /// rule that lacks inputs. Mines and farms are not.
    pub fn is_factory(&self) -> bool {
        self.class == BuildingClass::Industry
            && (self.recipes().next().is_none() || self.rules.iter().all(|r| !r.inputs.is_empty()))
    }

    /// Nominal output of `rule` in a year, before the upgrade, when it is the
    /// only rule with inputs that applies and its cargo is at its base price:
    /// the capacity with inputs, the rule's own rate without. Zero for a rule
    /// that only consumes.
    pub fn yearly_output(&self, rule: &Rule) -> f32 {
        match &rule.output {
            None => 0.0,
            Some(q) if rule.inputs.is_empty() => q.loads,
            Some(_) => self.capacity,
        }
    }

    /// What the upgrade costs before price adjustments (`0x004123e5`): 65 % of
    /// the base cost cut to a multiple of $5,000, at least $5,000. It doubles
    /// the output.
    pub fn upgrade_cost(&self) -> Option<u32> {
        self.upgradeable
            .then(|| ((f64::from(self.cost) * 0.65 / 5000.0) as u32 * 5000).max(5000))
    }

    /// What a new building costs before price adjustments. From version 1.03
    /// the original adds an eighth to a factory, in steps (`0x005084a0`).
    pub fn build_cost(&self) -> u32 {
        if !self.is_factory() {
            return self.cost;
        }
        let cost = f64::from(self.cost);
        let eighth = cost * 0.125;
        self.cost
            + if cost > 1_000_000.0 {
                ((eighth + 50_000.0) / 100_000.0) as u32 * 100_000
            } else {
                ((eighth + 25_000.0) / 50_000.0) as u32 * 50_000
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typed::{scan_family, CargoType};

    fn put(d: &mut [u8], at: usize, bytes: &[u8]) {
        d[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn rule(output: Option<(&str, f32)>, inputs: &[(&str, f32)], years: (i16, i16)) -> Vec<u8> {
        let mut d = vec![0u8; RULE];
        let (name, loads) = output.unwrap_or(("{Demand Only}", 0.0));
        put(&mut d, 0, &u32::from(output.is_none()).to_le_bytes());
        put(&mut d, 4, &loads.to_le_bytes());
        put(&mut d, 8, name.as_bytes());
        put(&mut d, 0x20, &years.0.to_le_bytes());
        put(&mut d, 0x22, &years.1.to_le_bytes());
        put(&mut d, 0x2c, &(inputs.len() as i32).to_le_bytes());
        for (i, (name, loads)) in inputs.iter().enumerate() {
            put(&mut d, RULE_INPUTS + i * INPUT, name.as_bytes());
            put(&mut d, RULE_INPUTS + i * INPUT + 24, &loads.to_le_bytes());
        }
        d
    }

    fn record(cost: u32, capacity: f32, class: u8, rules: &[Vec<u8>]) -> Vec<u8> {
        let mut d = vec![0u8; HEADER];
        put(&mut d, 0, &VERSION.to_le_bytes());
        put(&mut d, 4, b"Works");
        put(&mut d, 0x22, &cost.to_le_bytes());
        put(&mut d, 0x26, &1880i16.to_le_bytes());
        put(&mut d, 0x2a, &capacity.to_le_bytes());
        d[0x32] = class;
        put(&mut d, 0x33, &(rules.len() as u32).to_le_bytes());
        for r in rules {
            d.extend_from_slice(r);
        }
        let mut t = vec![0u8; TRAILER];
        put(&mut t, 4, &1u32.to_le_bytes());
        put(&mut t, 8, &123u32.to_le_bytes());
        put(&mut t, 12, &0.5f32.to_le_bytes());
        put(&mut t, 16, &1u32.to_le_bytes());
        put(&mut t, 20, b"The Works");
        t[81] = 2;
        put(&mut t, 86, &7i32.to_le_bytes());
        put(&mut t, 110, &3.0f32.to_le_bytes());
        put(&mut t, 122, &4.0f32.to_le_bytes());
        t[126] = 3;
        t[128] = 1;
        d.extend_from_slice(&t);
        d
    }

    fn parse(d: &[u8]) -> Result<Industry, TypedError> {
        Industry::parse(Path::new("x.bca"), d)
    }

    #[test]
    fn recipes_read_every_field_at_its_offset() {
        let d = record(
            1_100_000,
            4.0,
            2,
            &[
                rule(Some(("A", 2.0)), &[("B", 1.0), ("C", 0.5)], (1850, 1900)),
                rule(None, &[("D", 3.0)], (1800, 9999)),
            ],
        );
        let w = parse(&d).unwrap();
        assert_eq!((w.name.as_str(), w.label.as_str()), ("Works", "The Works"));
        assert_eq!((w.first_year, w.class), (1880, BuildingClass::Industry));
        assert_eq!((w.can_build, w.can_buy, w.upgradeable), (false, true, true));
        assert_eq!(
            (w.stored_upgrade_cost, w.stored_upgrade_increase),
            (123, 0.5)
        );
        assert_eq!((w.railroad_kind, w.support_kind), (2, 3));
        assert_eq!(w.town_weights, [0, 7, 0, 0, 0]);
        assert_eq!(w.express, [[0.0, 0.0], [3.0, 0.0], [0.0, 4.0]]);
        assert_eq!((w.is_port, w.is_warehouse), (false, true));

        let r = &w.rules[0];
        let out = r.output.as_ref().unwrap();
        assert_eq!((out.cargo.as_str(), out.loads), ("A", 2.0));
        assert_eq!((r.inputs[1].cargo.as_str(), r.inputs[1].loads), ("C", 0.5));
        assert!(r.applies(1850, false) && r.applies(1900, true));
        assert!(!r.applies(1849, false) && !r.applies(1901, false));
        assert_eq!(r.first_year_with(|c| (c == "C").then_some(1870)), 1870);
        assert_eq!(r.first_year_with(|_| Some(1800)), 1850);
        assert_eq!(w.yearly_output(r), 4.0);

        assert_eq!(w.rules[1].output, None);
        assert_eq!(w.yearly_output(&w.rules[1]), 0.0);
        assert_eq!(w.recipes().count(), 1);
    }

    #[test]
    fn recipes_honour_the_upgrade_conditions() {
        let mut r = rule(Some(("A", 1.0)), &[], (1800, 9999));
        put(&mut r, 0x24, &1u32.to_le_bytes());
        let mut s = rule(Some(("A", 1.0)), &[], (1800, 9999));
        put(&mut s, 0x28, &1u32.to_le_bytes());
        let mut t = rule(None, &[("B", 0.1)], (1800, 9999));
        put(&mut t, 0x28, &2u32.to_le_bytes());
        let w = parse(&record(1, 0.0, 2, &[r, s, t])).unwrap();
        // A hidden rule runs before the upgrade and after it.
        assert_eq!([0, 1, 2].map(|i| w.rules[i].hidden), [false, false, true]);
        assert!(w.rules[2].applies(1850, false) && w.rules[2].applies(1850, true));
        assert!(w.rules[0].applies(1850, true) && !w.rules[0].applies(1850, false));
        assert!(w.rules[1].applies(1850, false) && !w.rules[1].applies(1850, true));
    }

    #[test]
    fn recipes_cost_like_the_original() {
        let made = |cost, inputs: &[(&str, f32)]| {
            let rules = [rule(Some(("A", 2.0)), inputs, (1800, 9999))];
            parse(&record(cost, 3.0, 2, &rules)).unwrap()
        };
        let factory = made(1_100_000, &[("B", 1.0)]);
        assert!(factory.is_factory());
        assert_eq!(factory.build_cost(), 1_200_000);
        assert_eq!(factory.upgrade_cost(), Some(715_000));
        // At a million and below the steps are of $50,000.
        assert_eq!(made(800_000, &[("B", 1.0)]).build_cost(), 900_000);
        // A mine pays no surcharge and makes its own rate.
        let mine = made(1_100_000, &[]);
        assert!(!mine.is_factory());
        assert_eq!(mine.build_cost(), 1_100_000);
        assert_eq!(mine.yearly_output(&mine.rules[0]), 2.0);
        assert_eq!(made(1_000, &[]).upgrade_cost(), Some(5_000));
    }

    #[test]
    fn recipes_reject_what_they_cannot_read() {
        let good = record(1, 1.0, 2, &[rule(Some(("A", 1.0)), &[], (1800, 9999))]);
        assert!(parse(&good).is_ok());
        for len in [0, 3, HEADER, good.len() - 1] {
            assert!(parse(&good[..len]).is_err(), "{len} bytes");
        }
        let broken = |at: usize, bytes: &[u8]| {
            let mut d = good.clone();
            put(&mut d, at, bytes);
            parse(&d).is_err()
        };
        assert!(broken(0, &1009i32.to_le_bytes()));
        assert!(broken(0x32, &[6]));
        assert!(broken(0x33, &u32::MAX.to_le_bytes()));
        assert!(broken(HEADER, &2u32.to_le_bytes()));
        assert!(broken(HEADER + 4, &f32::NAN.to_le_bytes()));
        assert!(broken(HEADER + 0x2c, &6i32.to_le_bytes()));
        assert!(broken(HEADER + 0x2c, &(-1i32).to_le_bytes()));
    }

    /// Install-backed check over the 67 shipped files; skips without
    /// `RT3_HOME`.
    #[test]
    fn recipes_of_the_shipped_files() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed recipe check");
            return;
        };
        let data = Path::new(&home).join("Data");
        let scan = scan_family(&data.join("BuildingTypes"), "bca", Industry::parse);
        assert!(scan.failures.is_empty(), "{:?}", scan.failures);
        assert_eq!(scan.records.len(), 67);
        let cargo = scan_family(&data.join("CargoTypes"), "cty", CargoType::parse).records;
        let known = |name: &str| cargo.iter().any(|(_, c)| c.name.eq_ignore_ascii_case(name));

        let all: Vec<&Industry> = scan.records.iter().map(|(_, r)| r).collect();
        let rules: Vec<&Rule> = all.iter().flat_map(|r| &r.rules).collect();
        assert_eq!(rules.len(), 99);
        assert_eq!(rules.iter().filter(|r| r.output.is_none()).count(), 35);
        for r in &rules {
            assert!(r.output.iter().chain(&r.inputs).all(|q| known(&q.cargo)));
            assert!(!r.upgraded_only && !r.before_upgrade_only && !r.hidden);
            assert!(r.output.is_some() || r.inputs.len() == 1);
            assert!(r.years.0 <= r.years.1);
        }

        let get = |name: &str| *all.iter().find(|r| r.name == name).unwrap();
        // The chains, as (industry, output, loads a year, inputs of a run).
        let chain = |name: &str, i: usize| {
            let industry = get(name);
            let rule = industry.recipes().nth(i).unwrap();
            let out = rule.output.as_ref().unwrap();
            let inputs: Vec<(&str, f32)> = rule
                .inputs
                .iter()
                .map(|q| (q.cargo.as_str(), q.loads))
                .collect();
            (
                out.cargo.as_str(),
                out.loads,
                industry.yearly_output(rule),
                inputs,
            )
        };
        assert_eq!(
            chain("Textile Mill", 0),
            ("Clothing", 1.0, 4.0, vec![("Cotton", 1.0)])
        );
        assert_eq!(
            chain("Textile Mill", 1),
            ("Clothing", 1.0, 4.0, vec![("Wool", 1.0)])
        );
        assert_eq!(
            chain("Lumber Mill", 0),
            ("Lumber", 1.0, 5.0, vec![("Logs", 1.0)])
        );
        assert_eq!(
            chain("Steel Mill", 0),
            ("Steel", 2.0, 10.0, vec![("Iron", 1.0), ("Coal", 1.0)])
        );
        assert_eq!(
            chain("Oil Refinery", 0),
            ("Diesel", 1.0, 8.0, vec![("Oil", 1.0)])
        );
        assert_eq!(chain("Oil Well", 0), ("Oil", 3.0, 3.0, vec![]));

        // The prices and rates seen on screen (docs/evidence/industry-recipes-v1.md).
        assert_eq!(get("Textile Mill").build_cost(), 1_200_000);
        assert_eq!(get("Tool And Die").capacity, 3.0);
        assert_eq!(get("Tool And Die").upgrade_cost(), Some(910_000));
    }
}
