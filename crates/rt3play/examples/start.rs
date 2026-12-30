//! Draws the start screen after clicks, without a screen: for looking at its pages at any size.
//!
//! ```sh
//! cargo run --release -p rt3play --example start -- <saves> <width>x<height> <folder> <name>=<target>,<target>...
//! ```
//!
//! A target is one as the program names it (`Another`, `Offer(3)`, `Campaign`), and must be
//! shown. A word that has no room on its button is printed. The pictures show the original's
//! art: they are private and are never committed.

use std::path::PathBuf;
use std::rc::Rc;

use rt3play::launch::{Launcher, Shelf};
use rt3play::skin::Skin;
use rt3play::{PointerState, Poll};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [saves, size, folder, shots @ ..] = args.as_slice() else {
        return Err("start <saves> <width>x<height> <folder> <name>=<target>,...".into());
    };
    let home = PathBuf::from(std::env::var_os("RT3_HOME").ok_or("RT3_HOME is not set")?);
    let number = |text: &str| text.parse::<u32>().map_err(|e| format!("{text}: {e}"));
    let (width, height) = size.split_once('x').ok_or("a size is <width>x<height>")?;
    let size = (number(width)?, number(height)?);
    let skin = Rc::new(Skin::load(&home)?);
    let shelf = Shelf::new(PathBuf::from(saves), "the saves folder".to_string());
    let mut launcher = Launcher::new(size, Rc::clone(&skin), Some(shelf), Ok(home));
    for shot in shots {
        let (name, steps) = shot.split_once('=').ok_or("a picture is <name>=...")?;
        for step in steps.split(',').filter(|step| !step.is_empty()) {
            let all = launcher.targets();
            let mut all = all.iter();
            let found = all.find(|one| format!("{:?}", one.target) == step);
            let (x, y) = found.ok_or(format!("no {step} is shown"))?.rect.centre();
            for primary in [false, true, false] {
                let pointer = PointerState {
                    position: Some((x as f32, y as f32)),
                    primary,
                    ..PointerState::default()
                };
                launcher.route(&Poll {
                    pointer,
                    ..Poll::default()
                });
            }
        }
        let file = PathBuf::from(folder).join(format!("{name}.png"));
        std::fs::write(&file, raster2d::png(&launcher.draw())).map_err(|e| e.to_string())?;
    }
    for words in skin.cramped() {
        println!("no room: {words}");
    }
    Ok(())
}
