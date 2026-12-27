//! The buttons of the map of a cargo (#684), at the original's place for it: all cargoes
//! first, then each by name, five beside each other. The map itself lies on the world
//! ([`crate::host`]).

use rt3_kit::typed::plain_name;

use super::*;

/// Names beside each other, as in the original.
const COLUMNS: usize = 5;

impl Chrome {
    /// The cargo whose map is open: `None` for no map, and `Some(None)` for that of all.
    pub fn mapped(&self) -> Option<Option<&str>> {
        (self.showing() == Pane::CargoMap).then(|| {
            let name = self.cargo_map.as_ref()?;
            let known = self.railway.cargo_names.contains(name);
            known.then_some(name.as_str())
        })
    }

    /// Chooses a cargo by its place among the names; the one that is chosen goes back to all.
    pub(super) fn map_cargo(&mut self, index: Option<usize>) {
        let name = index.and_then(|index| self.railway.cargo_names.get(index).cloned());
        self.cargo_map = name.filter(|name| self.cargo_map.as_ref() != Some(name));
    }

    pub(super) fn is_mapped(&self, index: Option<usize>) -> bool {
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
        let rows = (names.len() + 1).div_ceil(COLUMNS).max(1) as i64;
        let (edge, gap) = (self.art(10.0), self.art(4.0));
        // The close button's tab hangs over the pane's upper edge.
        let top = pane.y + self.art(26.0);
        let room = pane.bottom() - edge - top;
        let h = (room / rows).min(self.art(46.0));
        let w = (pane.w - 2 * edge) / COLUMNS as i64;
        let all = std::iter::once((None, "All".to_string()));
        let each = names.iter().enumerate();
        let each = each.map(|(index, name)| (Some(index), plain_name(name).to_string()));
        all.chain(each)
            .enumerate()
            .map(|(nth, (index, label))| Placed {
                control: Control::MapCargo(index),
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
}
