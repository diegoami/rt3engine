//! The list of the company's trains, narrowed and put in another order (#485).
//!
//! It is a view and nothing else: it reads what a host says of each train and gives
//! back which of them to show. With nothing chosen that is all of them as they come.

use std::cmp::Ordering;
use std::collections::BTreeMap;

/// What a train is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Running,
    AtStop,
    /// Stopped for another train to pass.
    Waiting,
    BrokenDown,
    #[default]
    NoStops,
}

/// What drives a locomotive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Power {
    Steam,
    Diesel,
    Electric,
}

/// How many numbers go together where a train is looked for by its number.
pub const NUMBERS: usize = 10;

/// What is known of a train.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Train {
    pub id: usize,
    pub status: Status,
    /// The stations it stops at, by id and name.
    pub stops: Vec<(usize, String)>,
    /// What it carries, or carried last where it has nothing aboard.
    pub cargo: Vec<Carried>,
    /// How many loads it has aboard, and its cars.
    pub loads: f64,
    pub cars: usize,
    /// What its last trip was paid.
    pub paid: Option<f64>,
    /// This game year's fare less billed fuel and locomotive maintenance.
    pub profit: Option<f64>,
    pub locomotive: String,
    pub power: Option<Power>,
    /// The year it was bought, in a game that keeps it.
    pub bought: Option<i32>,
}

/// A cargo of a train's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Carried {
    pub name: String,
    /// Passengers, mail or troops.
    pub express: bool,
}

impl Train {
    /// How full it is now: loads aboard for each car.
    fn full(&self) -> f64 {
        self.loads / self.cars.max(1) as f64
    }

    /// Its stations by number, whatever the order it calls at them.
    fn line(&self) -> Vec<usize> {
        let mut line: Vec<usize> = self.stops.iter().map(|(id, _)| *id).collect();
        line.sort_unstable();
        line
    }
}

/// What the list can be narrowed by, and its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    Status,
    Cargo,
    Station,
    Line,
    Trip,
    Profit,
    Locomotive,
    Cars,
    Number,
    Sort,
}

impl Field {
    pub const ALL: [Field; 10] = [
        Field::Status,
        Field::Cargo,
        Field::Station,
        Field::Line,
        Field::Trip,
        Field::Profit,
        Field::Locomotive,
        Field::Cars,
        Field::Number,
        Field::Sort,
    ];
}

/// An order of the list. A train without the figure comes last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// By what the last trip was paid.
    BestPaid,
    WorstPaid,
    Oldest,
    Newest,
    /// By the loads aboard for each car.
    Fullest,
    Emptiest,
    MostProfit,
    LeastProfit,
}

/// A choice in a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Is(Status),
    /// Bought this year.
    New,
    Express,
    Goods,
    Empty,
    Cargo(String),
    Station(usize, String),
    /// It stops at all of these stations and no other. The names are for the reader.
    Line(Vec<usize>, Vec<String>),
    /// The last trip was paid for, or brought nothing, or there was none.
    Paid,
    Unpaid,
    NoTrip,
    Profitable,
    Unprofitable,
    BreakEven,
    Power(Power),
    Locomotive(String),
    Cars(usize),
    /// Its number is this one or one of the next, [`NUMBERS`] in all.
    From(usize),
    By(Sort),
}

/// What is chosen: at most one value in each field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    chosen: BTreeMap<Field, Value>,
}

impl Filter {
    /// Whether nothing is chosen.
    pub fn is_empty(&self) -> bool {
        self.chosen.is_empty()
    }

    /// Chooses in a field, or anything with `None`.
    pub fn choose(&mut self, field: Field, value: Option<Value>) {
        match value {
            Some(value) => self.chosen.insert(field, value),
            None => self.chosen.remove(&field),
        };
    }

    pub fn chosen(&self, field: Field) -> Option<&Value> {
        self.chosen.get(&field)
    }

    /// The places in `trains` of those to show, in the order to show them. `year` is
    /// the game's.
    pub fn pick(&self, trains: &[&Train], year: Option<i32>) -> Vec<usize> {
        let fits = |train: &Train| self.chosen.values().all(|value| fits(value, train, year));
        let mut found: Vec<usize> = (0..trains.len())
            .filter(|index| fits(trains[*index]))
            .collect();
        if let Some(Value::By(sort)) = self.chosen(Field::Sort) {
            // Those that are equal stay as they came.
            found.sort_by(|a, b| compare(*sort, trains[*a], trains[*b]));
        }
        found
    }

    /// How many trains there would be with another choice in a field.
    pub fn count_with(
        &self,
        field: Field,
        value: Option<&Value>,
        trains: &[&Train],
        year: Option<i32>,
    ) -> usize {
        let mut other = self.clone();
        other.choose(field, value.cloned());
        other.pick(trains, year).len()
    }

    /// What can be chosen in a field, `None` for anything first. The stations, the cargoes
    /// and the locomotives are those the trains have, and what is chosen already.
    /// It is `None` alone where the game does not tell them apart.
    pub fn values(&self, field: Field, trains: &[&Train], year: Option<i32>) -> Vec<Option<Value>> {
        let dated = year.is_some() && trains.iter().any(|train| train.bought.is_some());
        let has_profit = trains.iter().any(|train| train.profit.is_some());
        let mut values = match field {
            Field::Status => {
                let mut values: Vec<Value> = [
                    Status::Running,
                    Status::AtStop,
                    Status::Waiting,
                    Status::BrokenDown,
                    Status::NoStops,
                ]
                .map(Value::Is)
                .into();
                values.extend(dated.then_some(Value::New));
                values
            }
            Field::Cargo => {
                let mut names: Vec<&Carried> = trains.iter().flat_map(|t| &t.cargo).collect();
                names.sort_by(|a, b| a.name.cmp(&b.name));
                names.dedup();
                let kinds = [(true, Value::Express), (false, Value::Goods)];
                let kinds = kinds.into_iter().filter(|(express, _)| {
                    let mut names = names.iter();
                    names.any(|one| one.express == *express)
                });
                let mut values: Vec<Value> = kinds.map(|(_, value)| value).collect();
                if !values.is_empty() {
                    values.push(Value::Empty);
                }
                values.extend(names.iter().map(|one| Value::Cargo(one.name.clone())));
                values
            }
            Field::Station => {
                let mut stops: Vec<&(usize, String)> =
                    trains.iter().flat_map(|train| &train.stops).collect();
                stops.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
                stops.dedup();
                let station = |(id, name): &(usize, String)| Value::Station(*id, name.clone());
                stops.into_iter().map(station).collect()
            }
            Field::Line => {
                // Those that more than one train serves, the busiest first.
                let mut lines: Vec<(usize, Vec<usize>, Vec<String>)> = Vec::new();
                for train in trains.iter().filter(|train| !train.stops.is_empty()) {
                    let line = train.line();
                    match lines.iter_mut().find(|(_, other, _)| *other == line) {
                        Some((count, ..)) => *count += 1,
                        None => {
                            let names = train.stops.iter().map(|(_, name)| name.clone());
                            lines.push((1, line, names.collect()));
                        }
                    }
                }
                lines.retain(|(count, ..)| *count > 1);
                lines.sort_by(|a, b| (b.0, &a.2).cmp(&(a.0, &b.2)));
                let line = |(_, line, names)| Value::Line(line, names);
                lines.into_iter().map(line).collect()
            }
            Field::Cars => {
                let mut cars: Vec<usize> = trains.iter().map(|train| train.cars).collect();
                cars.sort_unstable();
                cars.dedup();
                cars.into_iter().map(Value::Cars).collect()
            }
            Field::Number => {
                let first = |train: &&Train| train.id / NUMBERS * NUMBERS;
                let mut firsts: Vec<usize> = trains.iter().map(first).collect();
                firsts.sort_unstable();
                firsts.dedup();
                firsts.into_iter().map(Value::From).collect()
            }
            Field::Trip => vec![Value::Paid, Value::Unpaid, Value::NoTrip],
            Field::Profit if has_profit => {
                vec![Value::Profitable, Value::Unprofitable, Value::BreakEven]
            }
            Field::Profit => Vec::new(),
            Field::Locomotive => {
                let mut names: Vec<&String> = trains.iter().map(|t| &t.locomotive).collect();
                names.sort();
                names.dedup();
                let mut powers: Vec<Power> = trains.iter().filter_map(|t| t.power).collect();
                powers.sort_unstable();
                powers.dedup();
                let names = names.into_iter().cloned().map(Value::Locomotive);
                powers.into_iter().map(Value::Power).chain(names).collect()
            }
            Field::Sort => {
                let mut sorts = vec![Sort::BestPaid, Sort::WorstPaid];
                if dated {
                    sorts.extend([Sort::Oldest, Sort::Newest]);
                }
                sorts.extend([Sort::Fullest, Sort::Emptiest]);
                if has_profit {
                    sorts.extend([Sort::MostProfit, Sort::LeastProfit]);
                }
                sorts.into_iter().map(Value::By).collect()
            }
        };
        if let Some(chosen) = self.chosen(field).filter(|one| !values.contains(one)) {
            values.insert(0, chosen.clone());
        }
        std::iter::once(None)
            .chain(values.into_iter().map(Some))
            .collect()
    }
}

fn fits(value: &Value, train: &Train, year: Option<i32>) -> bool {
    match value {
        Value::Is(status) => train.status == *status,
        Value::New => train.bought.is_some() && train.bought == year,
        Value::Express => train.cargo.iter().any(|one| one.express),
        Value::Goods => train.cargo.iter().any(|one| !one.express),
        Value::Empty => train.loads <= 0.0,
        Value::Cargo(name) => train.cargo.iter().any(|one| one.name == *name),
        Value::Station(id, _) => train.stops.iter().any(|(stop, _)| stop == id),
        Value::Line(line, _) => !train.stops.is_empty() && train.line() == *line,
        Value::Power(power) => train.power == Some(*power),
        Value::Cars(cars) => train.cars == *cars,
        Value::From(first) => (*first..first + NUMBERS).contains(&train.id),
        Value::Paid => train.paid.is_some_and(|paid| paid > 0.0),
        Value::Unpaid => train.paid.is_some_and(|paid| paid <= 0.0),
        Value::NoTrip => train.paid.is_none(),
        Value::Profitable => train.profit.is_some_and(|profit| profit > 0.0),
        Value::Unprofitable => train.profit.is_some_and(|profit| profit < 0.0),
        Value::BreakEven => train.profit == Some(0.0),
        Value::Locomotive(name) => train.locomotive == *name,
        Value::By(_) => true,
    }
}

fn compare(sort: Sort, a: &Train, b: &Train) -> Ordering {
    let bought = |train: &Train| train.bought.map(f64::from);
    let full = |train: &Train| Some(train.full());
    let (a, b, most_first) = match sort {
        Sort::BestPaid => (a.paid, b.paid, true),
        Sort::WorstPaid => (a.paid, b.paid, false),
        Sort::Oldest => (bought(a), bought(b), false),
        Sort::Newest => (bought(a), bought(b), true),
        Sort::Fullest => (full(a), full(b), true),
        Sort::Emptiest => (full(a), full(b), false),
        Sort::MostProfit => (a.profit, b.profit, true),
        Sort::LeastProfit => (a.profit, b.profit, false),
    };
    match (a, b) {
        (Some(a), Some(b)) if most_first => b.total_cmp(&a),
        (Some(a), Some(b)) => a.total_cmp(&b),
        (a, b) => b.is_some().cmp(&a.is_some()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carried(name: &str, express: bool) -> Carried {
        Carried {
            name: name.to_string(),
            express,
        }
    }

    fn trains() -> Vec<Train> {
        let stop = |id: usize, name: &str| (id, name.to_string());
        let (west, east, pit) = (stop(7, "West"), stop(8, "East"), stop(9, "Pit"));
        vec![
            Train {
                id: 1,
                status: Status::Running,
                stops: vec![pit.clone(), east.clone()],
                cargo: vec![carried("Coal", false)],
                loads: 3.0,
                cars: 4,
                paid: Some(9_000.0),
                profit: Some(-1_500.0),
                locomotive: "Planet".to_string(),
                power: Some(Power::Steam),
                bought: Some(1850),
            },
            Train {
                id: 2,
                status: Status::AtStop,
                stops: vec![west.clone(), east.clone()],
                cargo: vec![carried("Mail", true), carried("Coal", false)],
                loads: 0.0,
                cars: 4,
                paid: Some(0.0),
                profit: Some(0.0),
                locomotive: "GP7".to_string(),
                power: Some(Power::Diesel),
                bought: Some(1848),
            },
            Train {
                id: 4,
                cars: 2,
                locomotive: "Planet".to_string(),
                bought: Some(1852),
                ..Train::default()
            },
            Train {
                id: 15,
                status: Status::Waiting,
                stops: vec![east, west],
                cargo: vec![carried("Passengers", true)],
                loads: 2.0,
                cars: 2,
                paid: Some(12_000.0),
                profit: Some(3_500.0),
                locomotive: "Planet".to_string(),
                power: None,
                bought: Some(1850),
            },
        ]
    }

    fn each(trains: &[Train]) -> Vec<&Train> {
        trains.iter().collect()
    }

    fn ids(filter: &Filter) -> Vec<usize> {
        let trains = trains();
        let found = filter.pick(&each(&trains), Some(1852));
        found.into_iter().map(|index| trains[index].id).collect()
    }

    fn with(field: Field, value: Value) -> Filter {
        let mut filter = Filter::default();
        filter.choose(field, Some(value));
        filter
    }

    #[test]
    fn nothing_chosen_is_every_train_as_it_comes() {
        assert!(Filter::default().is_empty());
        assert_eq!(ids(&Filter::default()), [1, 2, 4, 15]);
        assert!(Filter::default().pick(&[], None).is_empty());
    }

    #[test]
    fn each_choice_has_its_trains() {
        let station = Value::Station(7, "West".to_string());
        let planet = Value::Locomotive("Planet".to_string());
        for (field, value, expected) in [
            (Field::Status, Value::Is(Status::Running), vec![1]),
            (Field::Status, Value::Is(Status::AtStop), vec![2]),
            (Field::Status, Value::Is(Status::Waiting), vec![15]),
            (Field::Status, Value::Is(Status::BrokenDown), vec![]),
            (Field::Status, Value::Is(Status::NoStops), vec![4]),
            (Field::Status, Value::New, vec![4]),
            (Field::Cargo, Value::Express, vec![2, 15]),
            (Field::Cargo, Value::Goods, vec![1, 2]),
            (Field::Cargo, Value::Empty, vec![2, 4]),
            (Field::Cargo, Value::Cargo("Coal".to_string()), vec![1, 2]),
            (Field::Station, station, vec![2, 15]),
            (Field::Trip, Value::Paid, vec![1, 15]),
            (Field::Trip, Value::Unpaid, vec![2]),
            (Field::Trip, Value::NoTrip, vec![4]),
            (Field::Profit, Value::Profitable, vec![15]),
            (Field::Profit, Value::Unprofitable, vec![1]),
            (Field::Profit, Value::BreakEven, vec![2]),
            (Field::Locomotive, planet, vec![1, 4, 15]),
            (Field::Locomotive, Value::Power(Power::Steam), vec![1]),
            (Field::Locomotive, Value::Power(Power::Electric), vec![]),
            // The same stations, whichever is called at first; none is no line.
            (
                Field::Line,
                Value::Line(vec![7, 8], Vec::new()),
                vec![2, 15],
            ),
            (Field::Line, Value::Line(vec![8], Vec::new()), vec![]),
            (Field::Line, Value::Line(Vec::new(), Vec::new()), vec![]),
            (Field::Cars, Value::Cars(2), vec![4, 15]),
            (Field::Number, Value::From(0), vec![1, 2, 4]),
            (Field::Number, Value::From(10), vec![15]),
        ] {
            assert_eq!(ids(&with(field, value.clone())), expected, "{value:?}");
        }
    }

    #[test]
    fn each_order_puts_a_train_without_the_figure_last() {
        for (sort, expected) in [
            (Sort::BestPaid, [15, 1, 2, 4]),
            (Sort::WorstPaid, [2, 1, 15, 4]),
            // Two of one year stay as they came.
            (Sort::Oldest, [2, 1, 15, 4]),
            (Sort::Newest, [4, 1, 15, 2]),
            (Sort::Fullest, [15, 1, 2, 4]),
            (Sort::Emptiest, [2, 4, 1, 15]),
            (Sort::MostProfit, [15, 2, 1, 4]),
            (Sort::LeastProfit, [1, 2, 15, 4]),
        ] {
            assert_eq!(ids(&with(Field::Sort, Value::By(sort))), expected);
        }
        let mut undated = trains();
        undated[0].bought = None;
        let found = with(Field::Sort, Value::By(Sort::Newest)).pick(&each(&undated), Some(1852));
        assert_eq!(found, [2, 3, 1, 0]);
    }

    #[test]
    fn choices_go_together_and_are_taken_back() {
        let mut filter = with(Field::Station, Value::Station(8, "East".to_string()));
        filter.choose(Field::Trip, Some(Value::Paid));
        filter.choose(Field::Sort, Some(Value::By(Sort::BestPaid)));
        assert_eq!(ids(&filter), [15, 1]);
        // Another choice in a field takes the place of the first.
        filter.choose(Field::Trip, Some(Value::Unpaid));
        assert_eq!(ids(&filter), [2]);
        assert_eq!(
            filter.count_with(Field::Trip, None, &each(&trains()), None),
            3
        );
        for field in Field::ALL {
            filter.choose(field, None);
        }
        assert_eq!(filter, Filter::default());
    }

    #[test]
    fn what_can_be_chosen_is_what_the_trains_have_and_what_is_chosen() {
        let mut filter = Filter::default();
        let values = |filter: &Filter, field| filter.values(field, &each(&trains()), Some(1852));
        let cargo = |name: &str| Some(Value::Cargo(name.to_string()));
        assert_eq!(
            values(&filter, Field::Cargo),
            [
                None,
                Some(Value::Express),
                Some(Value::Goods),
                Some(Value::Empty),
                cargo("Coal"),
                cargo("Mail"),
                cargo("Passengers"),
            ]
        );
        let station = |id, name: &str| Some(Value::Station(id, name.to_string()));
        assert_eq!(
            values(&filter, Field::Station),
            [
                None,
                station(8, "East"),
                station(9, "Pit"),
                station(7, "West")
            ]
        );
        let names = ["West", "East"].map(str::to_string).to_vec();
        let line = Some(Value::Line(vec![7, 8], names));
        assert_eq!(values(&filter, Field::Line), [None, line]);
        let powers = [Power::Steam, Power::Diesel].map(|power| Some(Value::Power(power)));
        assert_eq!(values(&filter, Field::Locomotive)[1..3], powers);
        assert_eq!(values(&filter, Field::Locomotive).len(), 5);
        let cars = [None, Some(Value::Cars(2)), Some(Value::Cars(4))];
        assert_eq!(values(&filter, Field::Cars), cars);
        let numbers = [None, Some(Value::From(0)), Some(Value::From(10))];
        assert_eq!(values(&filter, Field::Number), numbers);
        // Taken down since: it is still there to be seen, and to be left.
        let gone = Value::Station(3, "Gone".to_string());
        filter.choose(Field::Station, Some(gone.clone()));
        assert_eq!(values(&filter, Field::Station)[1], Some(gone));
        // No year and no goods: nothing to tell by them.
        let mut plain = trains();
        for train in &mut plain {
            (train.bought, train.cargo, train.profit) = (None, Vec::new(), None);
        }
        assert_eq!(filter.values(Field::Cargo, &each(&plain), None), [None]);
        assert_eq!(filter.values(Field::Profit, &each(&plain), None), [None]);
        let sorts = filter.values(Field::Sort, &each(&plain), None);
        assert!(!sorts.contains(&Some(Value::By(Sort::Oldest))));
        assert!(!sorts.contains(&Some(Value::By(Sort::MostProfit))));
        let status = filter.values(Field::Status, &each(&plain), None);
        assert!(!status.contains(&Some(Value::New)));
    }
}
