//! The names of the map of a cargo (#684, #693), at the original's place for it and laid out as
//! there: all cargoes alone in the middle of the first row, then each by name, five beside each
//! other, with its picture after the name. The map itself lies on the world ([`crate::host`]).

use raster2d::Frame;
use rt3_kit::typed::plain_name;

use super::paint::Look;
use super::*;

/// Names beside each other, as in the original.
const COLUMNS: usize = 5;

impl Chrome {
    /// The cargo whose map is open: `None` for no map, and `Some(None)` for that of all.
    pub fn mapped(&self) -> Option<Option<&str>> {
        let cargoes = self.showing() == Pane::CargoMap && self.overlook.is_none();
        cargoes.then(|| {
            let name = self.cargo_map.as_ref()?;
            let known = self.railway.cargo_names.contains(name);
            known.then_some(name.as_str())
        })
    }

    /// The other overview that is open in place of a cargo's map.
    pub fn overlooked(&self) -> Option<Overlook> {
        self.overlook.filter(|_| self.showing() == Pane::CargoMap)
    }

    /// The four others beside *All*, as in the original's list of them. *Holdings* is that of
    /// the player's company first, and then of the next each time.
    fn overlooks(&self) -> [(usize, Overlook, String); 4] {
        let companies = &self.railway.holders;
        let shown = match self.overlook {
            Some(Overlook::Holdings(of)) => companies.iter().position(|one| one.0 == of),
            _ => None,
        };
        let next = shown.map_or(0, |nth| (nth + 1) % companies.len().max(1));
        let next = companies.get(next).and_then(|one| one.0);
        [
            (0, Overlook::Grade, "Track grade".to_string()),
            (1, Overlook::Traffic, "Traffic".to_string()),
            (3, Overlook::Holdings(next), "Holdings".to_string()),
            (4, Overlook::Profit, "Profit".to_string()),
        ]
    }

    /// Chooses a cargo by its place among the names; the one that is chosen goes back to all.
    pub(super) fn map_cargo(&mut self, index: Option<usize>) {
        self.overlook = None;
        let name = index.and_then(|index| self.railway.cargo_names.get(index).cloned());
        self.cargo_map = name.filter(|name| self.cargo_map.as_ref() != Some(name));
    }

    pub(super) fn is_mapped(&self, index: Option<usize>) -> bool {
        if self.overlook.is_some() {
            return false;
        }
        let chosen = self.mapped().flatten();
        match index {
            None => chosen.is_none(),
            Some(index) => {
                let name = self.railway.cargo_names.get(index);
                name.is_some_and(|name| chosen == Some(name))
            }
        }
    }

    pub(super) fn map_buttons(&self) -> Vec<Placed> {
        let pane = self.pane();
        let names = &self.railway.cargo_names;
        let rows = 1 + names.len().div_ceil(COLUMNS) as i64;
        let (edge, gap) = (self.art(10.0), self.art(4.0));
        // The close button's tab hangs over the pane's upper edge, beside the first row.
        let top = pane.y + self.art(6.0);
        let room = pane.bottom() - edge - top;
        let h = (room / rows).min(self.art(46.0));
        let w = (pane.w - 2 * edge) / COLUMNS as i64;
        let all = std::iter::once((None, "All".to_string()));
        let each = names.iter().enumerate();
        let each = each.map(|(index, name)| (Some(index), plain_name(name).to_string()));
        // The first stands over the middle one of the second row.
        let places = std::iter::once(COLUMNS / 2).chain(COLUMNS..);
        let cargoes = places.zip(all.chain(each));
        let cargoes = cargoes.map(|(nth, (index, label))| (nth, Control::MapCargo(index), label));
        let others = self.overlooks().into_iter();
        let others = others.map(|(nth, what, label)| (nth, Control::Overlook(what), label));
        cargoes
            .chain(others)
            .map(|(nth, control, label)| Placed {
                control,
                rect: Rect {
                    x: pane.x + edge + (nth % COLUMNS) as i64 * w,
                    y: top + (nth / COLUMNS) as i64 * h,
                    w: w - gap,
                    h: h - gap,
                },
                label,
            })
            .collect()
    }

    /// One of the names, on the felt: its picture after it, as in the original, and the one
    /// that is chosen in a frame.
    pub(super) fn draw_map_name(&self, frame: &mut Frame, placed: &Placed, look: Look) {
        let index = match placed.control {
            Control::MapCargo(index) => index,
            Control::Overlook(_) => None,
            _ => return,
        };
        let r = placed.rect;
        if look.active {
            paint::darken(frame, r);
            paint::edge(frame, r, paint::CHOSEN_EDGE);
        }
        let name = index.and_then(|index| self.railway.cargo_names.get(index));
        let name = name.map(String::as_str);
        let line = self.skin.line(&self.board, Face::Body);
        let y = r.y + (r.h - line) / 2;
        // The other overviews have no picture.
        let cargo = matches!(placed.control, Control::MapCargo(_));
        let picture = if cargo {
            self.skin.cargo_width(&self.board, name)
        } else {
            0
        };
        let end = r.right() - self.art(6.0) - picture;
        if cargo {
            self.skin.cargo(frame, &self.board, name, (end, y), line);
        }
        // A long name stands in smaller letters.
        let room = r.w - self.art(12.0) - picture;
        let fits = self.skin.width(&self.board, Face::Body, &placed.label) <= room;
        let face = if fits { Face::Body } else { Face::Small };
        let words = self.skin.width(&self.board, face, &placed.label);
        let end = end - self.art(4.0);
        let at = ((end - words).max(r.x + self.art(2.0)), y);
        let ink = if look.hovered {
            paint::NOTE
        } else {
            paint::INK
        };
        self.skin
            .write(frame, &self.board, face, &placed.label, at, ink, end);
    }
}
