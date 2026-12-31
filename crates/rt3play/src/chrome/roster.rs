//! The trains' list narrowed and sorted (#485): a button beside the list opens a page of
//! what it can be narrowed by, in the list's own rows. The choice is the window's: the
//! session is not asked and not told. With nothing chosen the list is as it always was.

use client_core::roster::{Field, Filter, Power, Sort, Status, Train, Value, NUMBERS};
use raster2d::Frame;

use super::paint::{Look, DARK};
use super::{places, Chrome, Control, Pane, Placed, Rect};
use crate::text;

/// What the trains' list shows in place of the trains.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Page {
    Fields,
    /// What can be chosen in a field, as it was when the page opened: the trains go on
    /// meanwhile, and a row must not change under the pointer.
    Values(Field, Vec<Option<Value>>),
}

/// The choice and the page that is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Roster {
    filter: Filter,
    page: Option<Page>,
    /// Whether the list was at its full height before the page, which always is.
    tall: bool,
}

impl Roster {
    /// Back to the trains; what is chosen stays.
    pub fn close(&mut self) {
        self.page = None;
    }

    /// Every train, the oldest first.
    pub fn by_age(&mut self) {
        self.filter = Filter::default();
        self.filter
            .choose(Field::Sort, Some(Value::By(Sort::Oldest)));
    }
}

/// A row of the trains' list or of its pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    /// The train at a place in the company's list.
    Train(usize),
    /// How many trains are shown: a click on it shows them.
    Show,
    /// The same over the narrowed list, where a click takes the choice back.
    Reset,
    Field(Field),
    Value(usize),
}

impl Row {
    fn control(self, chrome: &Chrome) -> Control {
        match self {
            Row::Train(index) => Control::Train(chrome.railway.trains[index].id),
            Row::Show => Control::ShowTrains,
            Row::Reset => Control::EveryTrain,
            Row::Field(field) => Control::SortBy(field),
            Row::Value(index) => Control::SortValue(index),
        }
    }
}

impl Chrome {
    /// The places in the company's list of the trains to show, in their order.
    fn picked(&self) -> Vec<usize> {
        self.roster.filter.pick(&self.facts(), self.railway.year)
    }

    fn facts(&self) -> Vec<&Train> {
        let trains = self.railway.trains.iter();
        trains.map(|train| &train.facts).collect()
    }

    fn train_rows(&self) -> Vec<Row> {
        let narrowed = !self.roster.filter.is_empty();
        let reset = narrowed.then_some(Row::Reset);
        match &self.roster.page {
            None if !narrowed => {
                let all = (0..self.railway.trains.len()).collect();
                self.trains_by_heading(all)
                    .into_iter()
                    .map(Row::Train)
                    .collect()
            }
            None => {
                let trains = self.trains_by_heading(self.picked());
                let trains = trains.into_iter().map(Row::Train);
                reset.into_iter().chain(trains).collect()
            }
            Some(Page::Fields) => {
                let facts = self.facts();
                let (filter, year) = (&self.roster.filter, self.railway.year);
                // One that has nothing to choose from is left out.
                let told = |field: &Field| filter.values(*field, &facts, year).len() > 1;
                let fields = Field::ALL.into_iter().filter(told).map(Row::Field);
                std::iter::once(Row::Show)
                    .chain(fields)
                    .chain(reset)
                    .collect()
            }
            Some(Page::Values(_, values)) => (0..values.len()).map(Row::Value).collect(),
        }
    }

    pub(super) fn trains_listed(&self) -> usize {
        self.train_rows().len()
    }

    /// The control of each row of the trains' list.
    pub(super) fn train_row_controls(&self) -> Vec<Control> {
        let rows = self.train_rows().into_iter();
        rows.map(|row| row.control(self)).collect()
    }

    /// The button that opens the page, over the list; none without a train.
    pub(super) fn sort_button(&self) -> Option<Placed> {
        if self.showing() != Pane::Trains || self.railway.trains.is_empty() {
            return None;
        }
        // Beside the close button's tab, and the list of industry's button there: it is no part
        // of the scrollbar.
        let control = Control::SortTrains(self.roster.page.is_none());
        let label = places::label(control).to_string();
        let aside = self.industry_button().map(|button| button.rect);
        let tab = self.close_tab()?;
        let x = aside.map_or(tab.right(), |rect| rect.right()) + self.art(8.0);
        let mark = self.art(30.0);
        Some(Placed {
            control,
            rect: Rect {
                x,
                y: tab.y + self.art(2.0),
                w: self.brass_width(&label, self.art(38.0)) + mark,
                h: self.art(38.0),
            },
            label,
        })
    }

    /// Opens the page, at the list's full height, or goes back to the trains.
    pub(super) fn sort_trains(&mut self, open: bool) {
        match (open, &self.roster.page) {
            (true, None) => (self.roster.tall, self.expanded) = (self.expanded, true),
            (false, Some(_)) => self.expanded = self.roster.tall,
            _ => {}
        }
        self.roster.page = open.then_some(Page::Fields);
        self.scrolled = 0;
    }

    pub(super) fn every_train(&mut self) {
        self.sort_trains(false);
        self.roster.filter = Filter::default();
    }

    /// Whether the page that sorts the trains is open in the list's place.
    pub(super) fn sorting(&self) -> bool {
        self.roster.page.is_some()
    }

    pub(super) fn sort_by(&mut self, field: Field) {
        let filter = &self.roster.filter;
        let values = filter.values(field, &self.facts(), self.railway.year);
        self.roster.page = Some(Page::Values(field, values));
        self.scrolled = 0;
    }

    pub(super) fn sort_value(&mut self, index: usize) {
        let Some(Page::Values(field, values)) = &self.roster.page else {
            return;
        };
        if let Some(value) = values.get(index) {
            self.roster.filter.choose(*field, value.clone());
        }
        self.sort_trains(true);
    }

    /// What the help strip says of the list as it is.
    pub(super) fn trains_help(&self) -> (&'static str, &'static str) {
        match self.roster.page {
            Some(Page::Fields) => (
                "Which trains to list",
                "Click a row to choose by it. The first row goes back to the trains.",
            ),
            Some(Page::Values(..)) => ("Which trains to list", "Click the one you want."),
            None => ("Your trains", "Click a row to look at that train."),
        }
    }

    /// What a row of the page says in the help strip: what exactly its figure is.
    pub(super) fn sort_help(&self, control: Control) -> Option<(&'static str, &'static str)> {
        let field = match (control, &self.roster.page) {
            (Control::SortBy(field), _) => field,
            (Control::SortValue(index), Some(Page::Values(field, values))) => {
                if let Some(Some(Value::By(sort))) = values.get(index) {
                    return Some((field_words(*field), sort_help(*sort)));
                }
                *field
            }
            _ => return None,
        };
        Some((field_words(field), field_help(field)))
    }

    /// `5 of 60 trains`.
    fn how_many(&self) -> String {
        trains_of(self.picked().len(), Some(self.railway.trains.len()))
    }

    /// Draws a row that is no train.
    pub(super) fn draw_sort_row(&self, frame: &mut Frame, control: Control, r: Rect, look: Look) {
        let filter = &self.roster.filter;
        let words = match control {
            Control::ShowTrains => [
                format!("Show {}", self.how_many()),
                "Go back to the list.".to_string(),
            ],
            Control::EveryTrain => {
                let chosen = Field::ALL
                    .into_iter()
                    .filter_map(|field| filter.chosen(field));
                let chosen: Vec<String> = chosen.map(value_words).collect();
                [
                    format!("{}: {}", self.how_many(), chosen.join(", ")),
                    "Click here to list every train again.".to_string(),
                ]
            }
            Control::SortBy(field) => [
                field_words(field).to_string(),
                filter
                    .chosen(field)
                    .map_or_else(|| any_words(field).to_string(), value_words),
            ],
            Control::SortValue(index) => {
                let Some(Page::Values(field, values)) = &self.roster.page else {
                    return;
                };
                let Some(value) = values.get(index) else {
                    return;
                };
                let name = value.as_ref();
                let name = name.map_or_else(|| any_words(*field).to_string(), value_words);
                let about = match value {
                    _ if *field != Field::Sort => {
                        let (facts, year) = (self.facts(), self.railway.year);
                        trains_of(
                            filter.count_with(*field, value.as_ref(), &facts, year),
                            None,
                        )
                    }
                    Some(Value::By(sort)) => sort_words(*sort).to_string(),
                    _ => "The order you bought them in".to_string(),
                };
                [name, about]
            }
            _ => return,
        };
        let look = Look {
            active: self.is_chosen(control),
            ..look
        };
        self.draw_row(frame, r, look, words);
    }

    /// Whether a row is what is chosen now.
    fn is_chosen(&self, control: Control) -> bool {
        let filter = &self.roster.filter;
        match (control, &self.roster.page) {
            (Control::SortBy(field), _) => filter.chosen(field).is_some(),
            (Control::SortValue(index), Some(Page::Values(field, values))) => values
                .get(index)
                .is_some_and(|value| value.as_ref() == filter.chosen(*field)),
            _ => false,
        }
    }

    /// Draws the button beside the list: three lines, each shorter than the one above. It is
    /// down while a page is open or a choice holds.
    pub(super) fn draw_sort_button(&self, frame: &mut Frame, placed: &Placed, look: Look) {
        let active = self.roster.page.is_some() || !self.roster.filter.is_empty();
        let bare = Placed {
            label: String::new(),
            ..placed.clone()
        };
        self.button(frame, &bare, Look { active, ..look });
        let r = placed.rect;
        let (mark, thick) = (self.art(22.0), self.art(4.0).max(1));
        let x = r.x + self.art(12.0);
        for line in 0..3 {
            let w = mark * (6 - 2 * line) / 6;
            let y = r.y + r.h * (3 + 2 * line) / 10 - thick / 2;
            text::rect(frame, x + (mark - w) / 2, y, w, thick, DARK);
        }
        let words = Rect {
            x: x + mark,
            w: r.right() - x - mark,
            ..r
        };
        self.on_plate(frame, &placed.label, words);
    }
}

fn trains_of(count: usize, all: Option<usize>) -> String {
    match (count, all) {
        (count, Some(all)) => format!("{count} of {all} trains"),
        (1, None) => "1 train".to_string(),
        (count, None) => format!("{count} trains"),
    }
}

fn field_words(field: Field) -> &'static str {
    match field {
        Field::Status => "What it is doing",
        Field::Cargo => "What it carries, or carried last",
        Field::Station => "A station it stops at",
        Field::Line => "The same stops as other trains",
        Field::Trip => "The revenue of its last trip",
        Field::Profit => "Its profit this year",
        Field::Locomotive => "Its locomotive",
        Field::Cars => "How many cars it has",
        Field::Number => "Its number",
        Field::Sort => "Which comes first",
    }
}

fn field_help(field: Field) -> &'static str {
    match field {
        Field::Status => "What it is doing at this moment.",
        Field::Cargo => "What is aboard now. If nothing is, what its last finished trip brought.",
        Field::Station => "Any of its stops, not only the next one.",
        Field::Line => "Trains that stop at all of these stations and no other, in any order.",
        Field::Trip => TRIP_HELP,
        Field::Profit => PROFIT_HELP,
        Field::Locomotive => "The locomotive that pulls it, or what drives that.",
        Field::Cars => "The cars behind its locomotive, full or empty.",
        Field::Number => "To find a train by its number: ten numbers at a time.",
        Field::Sort => "The order of the list. Trains that are alike stay by number.",
    }
}

const TRIP_HELP: &str =
    "The one trip it finished last, all its stops once: revenue, not profit, and no earlier trip.";

const PROFIT_HELP: &str =
    "This year's fares less fuel and locomotive maintenance charged to this train.";

fn sort_help(sort: Sort) -> &'static str {
    match sort {
        Sort::BestPaid | Sort::WorstPaid => TRIP_HELP,
        Sort::MostProfit | Sort::LeastProfit => PROFIT_HELP,
        Sort::Oldest | Sort::Newest => "The year you bought it. Those of one year stay by number.",
        Sort::Fullest | Sort::Emptiest => {
            "Loads aboard at this moment for each car. It is no average over time."
        }
    }
}

fn any_words(field: Field) -> &'static str {
    match field {
        Field::Status | Field::Cargo | Field::Trip | Field::Profit => "Anything",
        Field::Station | Field::Line | Field::Locomotive | Field::Cars | Field::Number => "Any",
        Field::Sort => "By number",
    }
}

fn value_words(value: &Value) -> String {
    match value {
        Value::Is(Status::Running) => "Running",
        Value::Is(Status::AtStop) => "At a stop",
        Value::Is(Status::Waiting) => "Waiting for the track to clear",
        Value::Is(Status::BrokenDown) => "Broken down",
        Value::Is(Status::NoStops) => "No stops yet",
        Value::New => "Bought this year",
        Value::Express => "Passengers, mail or troops",
        Value::Goods => "Freight of any kind",
        Value::Empty => "Nothing aboard now",
        Value::Paid => "It brought money",
        Value::Unpaid => "It brought nothing",
        Value::NoTrip => "No trip yet",
        Value::Profitable => "Profitable",
        Value::Unprofitable => "Unprofitable",
        Value::BreakEven => "Breaks even",
        Value::By(Sort::BestPaid) => "Most revenue first",
        Value::By(Sort::WorstPaid) => "Least revenue first",
        Value::By(Sort::Oldest) => "Oldest first",
        Value::By(Sort::Newest) => "Newest first",
        Value::By(Sort::Fullest) => "Fullest first",
        Value::By(Sort::Emptiest) => "Emptiest first",
        Value::By(Sort::MostProfit) => "Most profit first",
        Value::By(Sort::LeastProfit) => "Least profit first",
        Value::Power(Power::Steam) => "Steam",
        Value::Power(Power::Diesel) => "Diesel",
        Value::Power(Power::Electric) => "Electric",
        Value::Line(_, names) => return names.join(", "),
        Value::Cars(1) => "1 car",
        Value::Cars(cars) => return format!("{cars} cars"),
        // There is no train 0.
        Value::From(first) => {
            return format!("{} to {}", first.max(&1), first + NUMBERS - 1);
        }
        Value::Cargo(name) | Value::Station(_, name) | Value::Locomotive(name) => name,
    }
    .to_string()
}

fn sort_words(sort: Sort) -> &'static str {
    match sort {
        Sort::BestPaid | Sort::WorstPaid => "By the revenue of its last trip alone",
        Sort::MostProfit | Sort::LeastProfit => "By its profit this year",
        Sort::Oldest | Sort::Newest => "By the year you bought it",
        Sort::Fullest | Sort::Emptiest => "By the loads aboard now for each car",
    }
}
