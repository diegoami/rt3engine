//! What there was not before, as a window tells it (#764): the ledger of a year, a locomotive that came on sale, a
//! kind of industry that stands for the first time, and industry that works in another way
//! from a year on. The original has a window for the first two, and switches for them
//! (`RT3.lng`, 699 to 712, 231, 1925 to 1928); that recipes change it does not say.

use engine::track::WorldPoint;

/// What it is about, and so what its window leads to.
#[derive(Debug, Clone, PartialEq)]
pub enum About {
    /// A locomotive, by its name in the catalogue.
    Engine(String),
    /// The first industry of its kind, by its number.
    Industry { works: usize, at: WorldPoint },
    /// Industry that works otherwise.
    Recipes,
    /// A train of the company's that set a record of speed, by its number.
    Record(usize),
    /// The books of a year are closed.
    Year(i32),
}

/// A painting of the installation's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Painting {
    /// By the locomotive's name in the catalogue.
    Engine(String),
    /// By the building's model.
    Building(String),
}

/// One of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Novelty {
    pub about: About,
    pub title: String,
    pub painting: Option<Painting>,
    /// What is said of it, a paragraph each.
    pub words: Vec<String>,
    /// A locomotive's figures beside those of the best the company has: what it is, the new
    /// one's, the other's. The first row names the two. Without an own one the last is empty.
    pub figures: Vec<[String; 3]>,
    /// How many trains of the company's are pulled by something slower.
    pub slower: usize,
    /// It in a line, where that is not its words: each locomotive that came on sale at once
    /// and what it costs, or the record.
    pub on_sale: String,
}

impl Novelty {
    /// In a line, for where its window is not wanted.
    pub fn line(&self) -> String {
        match &self.about {
            About::Engine(_) => format!("New locomotive: {}", self.on_sale),
            About::Record(_) => self.on_sale.clone(),
            _ => self.words.join(" "),
        }
    }
}
