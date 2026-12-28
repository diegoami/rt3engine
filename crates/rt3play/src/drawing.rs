//! Who draws the 3D view: the graphics card by itself where there is a real one, else the
//! processor (decision 0010, `docs/evidence/gpu3d-v1.md`). The player may change over, in
//! the launcher and with a key, and that is remembered beside the saves.
//!
//! Trying a card runs its driver, and a bad one can end the program. So a try is written
//! down until its first picture is there. A start that finds one that never came to that
//! takes the processor and says so.

use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::launch::Shelf;
use crate::on_card::Meter;
use crate::SessionHost;

/// Who draws the 3D view, as the player asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// The graphics card where there is a real one, else the processor.
    Auto,
    Cpu,
    /// The same as by itself, also after a try that did not end well.
    Gpu,
    /// The graphics card's way, by a program that acts as a card if need be:
    /// slow, for tests and trials.
    Software,
}

impl std::str::FromStr for Renderer {
    type Err = String;

    fn from_str(name: &str) -> Result<Renderer, String> {
        match name {
            "auto" => Ok(Renderer::Auto),
            "cpu" => Ok(Renderer::Cpu),
            "gpu" => Ok(Renderer::Gpu),
            "software" => Ok(Renderer::Software),
            _ => Err("--renderer is auto, cpu or gpu".to_string()),
        }
    }
}

impl Renderer {
    /// Gives `host` a card to draw on, where one is asked for and it has none, and says in
    /// a line who draws.
    pub fn draw(self, host: &mut SessionHost) -> String {
        let which = match self {
            Renderer::Cpu => return "the 3D view is drawn by the processor, as asked".into(),
            Renderer::Auto | Renderer::Gpu => gpu3d::Which::Real,
            Renderer::Software => gpu3d::Which::Any,
        };
        if let Some(name) = host.card_name() {
            return format!("the 3D view is drawn on {name}");
        }
        match gpu3d::Card::find(which) {
            Ok(card) => {
                let line = format!("the 3D view is drawn on {}", card.name());
                host.draw_on(card);
                line
            }
            Err(why) => format!("the 3D view is drawn by the processor: {why}"),
        }
    }
}

/// The files beside the saves: who is to draw, and a try of the card that has not come to
/// a picture yet.
pub const REMEMBERED: &str = "drawing.txt";
pub const TRIED: &str = "drawing-tried.txt";

/// What is remembered beside the saves; nothing, where there is no folder for them.
#[derive(Debug, Clone, Default)]
pub struct Remembered {
    dir: Option<PathBuf>,
}

impl Remembered {
    pub fn beside(shelf: Option<&Shelf>) -> Remembered {
        Remembered {
            dir: shelf.map(|shelf| shelf.dir().to_path_buf()),
        }
    }

    /// Who was chosen to draw.
    pub fn renderer(&self) -> Option<Renderer> {
        let text = fs::read_to_string(self.dir.as_ref()?.join(REMEMBERED)).ok()?;
        match text.trim() {
            "cpu" => Some(Renderer::Cpu),
            "auto" => Some(Renderer::Auto),
            _ => None,
        }
    }

    /// Remembers whether the processor is to draw. A choice takes back what is known of a
    /// try. That it cannot be written is no failure of the game.
    pub fn keep(&self, processor: bool) {
        self.write(REMEMBERED, if processor { "cpu\n" } else { "auto\n" });
        self.ended();
    }

    fn write(&self, name: &str, text: &str) {
        if let Some(dir) = &self.dir {
            let _ = fs::create_dir_all(dir).and_then(|()| fs::write(dir.join(name), text));
        }
    }

    fn began(&self) {
        self.write(TRIED, "The graphics card is being tried.\n");
    }

    fn ended(&self) {
        if let Some(dir) = &self.dir {
            let _ = fs::remove_file(dir.join(TRIED));
        }
    }

    /// Whether a try never came to a picture.
    fn unended(&self) -> bool {
        (self.dir.as_ref()).is_some_and(|dir| dir.join(TRIED).exists())
    }
}

/// So many pictures one after the other, each this long in the middle of them, are slow.
const SLOW_PICTURES: usize = 30;
const SLOW: Duration = Duration::from_millis(100);

/// Who draws the world of a window's game.
pub struct Drawing {
    renderer: Renderer,
    remembered: Remembered,
    /// A card has its first picture still to draw.
    tried: bool,
    /// The last pictures of the card, and whether it was said that they are slow.
    pictures: VecDeque<Duration>,
    said: bool,
    meter: Meter,
}

impl Drawing {
    /// As the player asked at the start, else as it is remembered, else by itself.
    pub fn new(asked: Option<Renderer>, remembered: Remembered, frame_times: bool) -> Drawing {
        let renderer = asked.or_else(|| remembered.renderer());
        Drawing {
            renderer: renderer.unwrap_or(Renderer::Auto),
            remembered,
            tried: false,
            pictures: VecDeque::new(),
            said: false,
            meter: Meter::new(frame_times),
        }
    }

    /// Takes the card, if there is one to be taken, and says in a line who draws.
    pub fn begin(&mut self, host: &mut SessionHost) -> String {
        if self.renderer == Renderer::Cpu || host.card_name().is_some() {
            return self.renderer.draw(host);
        }
        if self.renderer == Renderer::Auto && self.remembered.unended() {
            return "the 3D view is drawn by the processor: the last start with the graphics card \
                    did not come to a picture. F8 tries it again"
                .to_string();
        }
        self.remembered.began();
        let line = self.renderer.draw(host);
        self.tried = host.card_name().is_some();
        if !self.tried {
            self.remembered.ended();
        }
        line
    }

    /// Changes over between the card and the processor, remembers it, and says so.
    pub fn change(&mut self, host: &mut SessionHost) -> String {
        self.pictures.clear();
        if host.card_name().is_some() {
            host.draw_by_processor();
            (self.renderer, self.tried) = (Renderer::Cpu, false);
            self.remembered.keep(true);
            return "The processor draws the world now. F8 goes back to the graphics card."
                .to_string();
        }
        if self.renderer != Renderer::Software {
            self.renderer = Renderer::Gpu;
        }
        self.remembered.keep(false);
        let line = self.begin(host);
        match host.card_name() {
            Some(_) => "The graphics card draws the world now. F8 goes back.".to_string(),
            None => {
                eprintln!("rt3play: {line}");
                "There is no graphics card to draw the world on.".to_string()
            }
        }
    }

    /// Shows how long the pictures take, or takes that away.
    pub fn toggle_times(&mut self, host: &mut SessionHost) {
        self.meter.toggle(host);
    }

    /// What of this shows: a picture that differs by it alone is drawn.
    pub fn shown(&self, host: &SessionHost) -> [bool; 3] {
        let [wanted, there] = self.meter.shown();
        [wanted, there, host.card_name().is_some()]
    }

    /// After a picture, with when it was begun, when its world was done, and how long the
    /// one before it took to be `shown`: what there is to tell the player.
    pub fn drawn(
        &mut self,
        host: &mut SessionHost,
        began: Instant,
        world: Instant,
        shown: Duration,
    ) -> Option<String> {
        self.meter.drawn(host, [began, world], shown);
        self.after(host, world - began)
    }

    /// The same for a world that took so long.
    pub fn after(&mut self, host: &mut SessionHost, took: Duration) -> Option<String> {
        if std::mem::take(&mut self.tried) {
            self.remembered.ended();
        }
        if let Some(why) = host.card_failure() {
            eprintln!("rt3play: the 3D view is drawn by the processor from here on: {why}");
            return Some(
                "The graphics card failed. The processor draws the world from here on.".into(),
            );
        }
        host.card_name()?;
        if self.pictures.len() == SLOW_PICTURES {
            self.pictures.pop_front();
        }
        self.pictures.push_back(took);
        if self.said || self.pictures.len() < SLOW_PICTURES {
            return None;
        }
        let mut all: Vec<Duration> = self.pictures.iter().copied().collect();
        all.sort();
        let middle = all[SLOW_PICTURES / 2];
        (middle > SLOW).then(|| {
            self.said = true;
            format!(
                "The graphics card is slow here: {} ms a picture. F8 has the processor draw.",
                middle.as_millis()
            )
        })
    }
}
