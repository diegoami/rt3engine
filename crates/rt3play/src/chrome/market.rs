//! The stock market as the original shows it (#764): over the pane one company closely, with
//! what its shares stand for, who has most of them and the years as curves; in the pane's place
//! the player's own money, and a row for each company with *Buy*, *Sell* and *View*. A click
//! deals at once, with the shift key five times.

use raster2d::Frame;

use super::paint::{self, FELT, INK, MUTED, NOTE, REFUSED, WOOD, WOOD_EDGE};
use super::*;
use crate::host::{count, dollars, money, MANY};
use crate::railway::{BankPage, MarketRow, MarketView, SHARE_FIGURES};
use crate::text;

/// The curves on the felt, as [`SHARE_FIGURES`].
const INKS: [Rgb; 5] = [
    [40, 224, 40],
    [240, 216, 96],
    [120, 200, 255],
    [255, 150, 190],
    [255, 160, 64],
];
const GRID: Rgb = [138, 160, 148];
/// So many lines the grid has over its lowest.
const STEPS: i64 = 4;
/// What a row's columns have room for at the least, and its links.
const LEAST: [&str; 3] = ["$88", "88K", "$888K"];
const LINKS: [&str; 4] = ["Buy", "Sell", "View", "More"];

/// The parts of the window.
struct Parts {
    /// One company closely.
    upper: Rect,
    /// The player's money.
    purse: Rect,
    /// The companies.
    rows: Rect,
}

/// The columns of a row.
struct Columns {
    emblem: Rect,
    name: Rect,
    /// Price, shares and worth.
    figures: [Rect; 3],
    links: [Rect; 3],
}

impl Chrome {
    /// Which company the market shows closely, while it is open: the player's for `None`.
    pub(super) fn market_of(&self) -> Option<Option<u32>> {
        match self.wants_bank() {
            (Some(BankPage::Exchange), None) => Some(None),
            (Some(BankPage::Stock(company)), None) => Some(Some(company)),
            _ => None,
        }
    }

    fn market(&self) -> Option<&MarketView> {
        self.market_of()?;
        self.railway.exchange.as_ref()
    }

    /// Whether the shift key is held: a click deals five times then.
    pub fn hold_many(&mut self, many: bool) {
        self.many = many;
    }

    pub(super) fn times(&self) -> usize {
        if self.many {
            MANY
        } else {
            1
        }
    }

    /// Where the market stands: from the bar over the world down to the pane's foot.
    pub(super) fn market_rect(&self) -> Rect {
        let (pane, pad) = (self.pane(), self.art(8.0));
        let top = self.viewport.y + self.art(10.0);
        Rect {
            x: pane.x - pad,
            y: top,
            w: pane.w + 2 * pad,
            h: pane.bottom() + pad - top,
        }
    }

    fn market_parts(&self) -> Parts {
        let (all, pane) = (self.market_rect(), self.pane());
        let line = self.line_of(Face::Body);
        // Room for the player's money in five lines, on a small window more than the pane has.
        let low = pane.h.max(6 * line + self.art(16.0));
        let bar = self.art(10.0);
        let pad = self.art(8.0);
        let bottom = all.bottom() - pad;
        let lower = Rect {
            x: all.x + pad,
            y: bottom - low,
            w: all.w - 2 * pad,
            h: low,
        };
        let words = self.width_of(Face::Body, "Can spend") + self.width_of(Face::Body, "-$8,888K");
        let purse = Rect {
            w: (words + self.art(36.0)).max(lower.w * 26 / 100),
            ..lower
        };
        Parts {
            upper: Rect {
                x: lower.x,
                y: all.y + pad,
                w: lower.w,
                h: lower.y - bar - all.y - pad,
            },
            rows: Rect {
                x: purse.right() + bar,
                w: lower.right() - purse.right() - bar,
                ..lower
            },
            purse,
        }
    }

    fn line_of(&self, face: Face) -> i64 {
        self.skin.line(&self.board, face)
    }

    fn width_of(&self, face: Face, words: &str) -> i64 {
        self.skin.width(&self.board, face, words)
    }

    /// How far words stand from the side of a felt: its picture has a wooden edge, as wide as
    /// it is stretched.
    fn felt_pad(&self, r: Rect) -> i64 {
        r.w * 22 / 1_000 + self.art(8.0)
    }

    fn market_row_height(&self) -> i64 {
        self.line_of(Face::Body) + self.art(14.0)
    }

    /// The room of the companies' rows, the first that shows, how many show and how many there
    /// are.
    pub(super) fn market_room(&self) -> Option<(Rect, usize, usize, usize)> {
        let all = self.market()?.rows.len();
        let rows = self.market_parts().rows;
        let fit = (rows.h / self.market_row_height()).max(1) as usize;
        let shown = all.min(fit);
        // The bar stands inside the pane.
        let room = match shown < all {
            true => Rect {
                w: rows.w - self.art(48.0),
                ..rows
            },
            false => rows,
        };
        Some((room, self.bank.first.min(all - shown), shown, all))
    }

    /// The rows that show, each with its place.
    fn market_rows(&self) -> Vec<(&MarketRow, Rect)> {
        let (Some((room, first, shown, _)), Some(view)) = (self.market_room(), self.market())
        else {
            return Vec::new();
        };
        let h = self.market_row_height();
        let rows = view.rows.iter().skip(first).take(shown).enumerate();
        rows.map(|(nth, row)| {
            let place = Rect {
                y: room.y + nth as i64 * h,
                h,
                ..room
            };
            (row, place)
        })
        .collect()
    }

    /// The columns: the figures and the links as wide as they need, the name what is left.
    fn market_columns(&self, row: Rect) -> Columns {
        let gap = self.art(12.0);
        let pad = self.felt_pad(row);
        let mut end = row.right() - pad;
        let mut place = |w: i64| {
            let rect = Rect {
                x: end - w,
                w,
                ..row
            };
            end -= w + gap;
            rect
        };
        let [buy, sell, view, more] = LINKS.map(|words| self.width_of(Face::Body, words));
        // What cannot be bought stands in brackets, as there.
        let brackets = self.width_of(Face::Body, "()");
        let view = place(view.max(more));
        let links = [place(sell + brackets), place(buy + brackets)];
        // As wide as what stands in them in any row, so that nothing moves as they are rolled.
        let rows = self.market().map_or(&[][..], |view| view.rows.as_slice());
        let figures: Vec<[String; 3]> = rows.iter().map(Chrome::market_figures).collect();
        let [price, held, worth] = [0, 1, 2].map(|nth| {
            let words = figures.iter().map(|all| all[nth].as_str());
            let wide = words.map(|words| self.width_of(Face::Body, words)).max();
            wide.unwrap_or(0).max(self.width_of(Face::Body, LEAST[nth]))
        });
        let figures = [place(worth), place(held), place(price)];
        let emblem = Rect {
            x: row.x + pad,
            y: row.y + self.art(2.0),
            w: row.h - self.art(4.0),
            h: row.h - self.art(4.0),
        };
        let name = emblem.right() + self.art(8.0);
        let [worth, held, price] = figures;
        let [sell, buy] = links;
        Columns {
            emblem,
            name: Rect {
                x: name,
                w: (price.x - gap - name).max(0),
                ..row
            },
            figures: [price, held, worth],
            links: [buy, sell, view],
        }
    }

    /// The places of a share's figures in the upper part, each with its box.
    fn share_figures(&self) -> [Rect; 5] {
        let upper = self.market_parts().upper;
        let (line, pad) = (self.line_of(Face::Body), self.felt_pad(upper));
        let top = upper.y + self.crest_height();
        let nth = [0, 1, 2, 3, 4];
        nth.map(|nth| Rect {
            x: upper.x + pad,
            y: top + nth * (line + self.art(4.0)),
            w: upper.w * 50 / 100 - pad,
            h: line + self.art(4.0),
        })
    }

    /// How deep the company's name stands over them.
    fn crest_height(&self) -> i64 {
        self.line_of(Face::Large).max(self.art(48.0)) + self.art(10.0)
    }

    /// The market's buttons: *Buy*, *Sell* and *View* of each row, the box of each curve, and
    /// the way out.
    pub(super) fn market_buttons(&self) -> Vec<Placed> {
        let upper = self.market_parts().upper;
        let h = self.crest_height() - self.art(14.0);
        let w = self.brass_width("Close", h).max(self.art(110.0));
        let placed = |control, rect, label: &str| Placed {
            control,
            rect,
            label: label.to_string(),
        };
        let close = Rect {
            x: upper.right() - w - self.art(8.0),
            y: upper.y + self.art(6.0),
            w,
            h,
        };
        let mut all = vec![placed(Control::CloseBank, close, "Close")];
        let Some(view) = self.market() else {
            return all;
        };
        for (nth, rect) in self.share_figures().into_iter().enumerate() {
            all.push(placed(Control::ShareCurve(nth), rect, SHARE_FIGURES[nth]));
        }
        for (row, rect) in self.market_rows() {
            let [buy, sell, look] = self.market_columns(rect).links;
            let company = row.company;
            for (buys, rect, able) in [(true, buy, row.buys), (false, sell, row.sells)] {
                let word = if buys { LINKS[0] } else { LINKS[1] };
                let words = match able {
                    true => word.to_string(),
                    false => format!("({word})"),
                };
                all.push(placed(Control::Trade { company, buys }, rect, &words));
            }
            // The one that is looked at leads on to its own books.
            let (page, words) = match company != view.shown {
                true => (
                    company.map_or(BankPage::Exchange, BankPage::Stock),
                    LINKS[2],
                ),
                false => (company.map_or(BankPage::Company, BankPage::Other), LINKS[3]),
            };
            all.push(placed(Control::TurnTo(page), look, words));
        }
        all.extend(self.arrows(self.scrollbar(Roll::Bank), Control::BankScroll));
        all
    }

    /// Whether a control is one of the market's that are words and no plates.
    fn is_a_link(control: Control) -> bool {
        matches!(
            control,
            Control::Trade { .. } | Control::TurnTo(_) | Control::ShareCurve(_)
        )
    }

    pub(super) fn draw_market(&self, frame: &mut Frame, state: &ChromeState) {
        let Some(view) = self.market() else {
            return;
        };
        let parts = self.market_parts();
        let all = self.market_rect();
        paint::fill(frame, all, WOOD);
        paint::edge(frame, all, WOOD_EDGE);
        for part in [parts.upper, parts.purse, parts.rows] {
            self.draw_felt(frame, part);
        }
        self.draw_shares(frame, view, parts.upper);
        self.draw_purse(frame, view, parts.purse);
        for (row, rect) in self.market_rows() {
            self.draw_market_row(frame, view, row, rect);
        }
        self.draw_bar(frame, Roll::Bank);
        for placed in self.market_buttons() {
            match placed.control {
                // Drawn with the figures.
                Control::ShareCurve(_) => {}
                control if Chrome::is_a_link(control) => self.draw_link(frame, &placed),
                _ => self.draw_control(frame, &placed, state),
            }
        }
    }

    fn draw_felt(&self, frame: &mut Frame, r: Rect) {
        if !self.felt(frame, r) {
            paint::fill(frame, r, FELT);
        }
        paint::edge(frame, r, WOOD_EDGE);
    }

    fn put(&self, frame: &mut Frame, words: &str, at: (i64, i64), ink: Rgb, end: i64) {
        let face = Face::Body;
        self.skin
            .write(frame, &self.board, face, words, at, ink, end);
    }

    /// Words that end at the right of their place.
    fn put_right(&self, frame: &mut Frame, words: &str, r: Rect, ink: Rgb) {
        let x = r.right() - self.width_of(Face::Body, words);
        let y = r.y + (r.h - self.line_of(Face::Body)) / 2;
        self.put(frame, words, (x.max(r.x), y), ink, r.right() + 1);
    }

    /// Golden words with a line under them, brighter under the pointer.
    fn draw_link(&self, frame: &mut Frame, placed: &Placed) {
        let on = self.hover == Some(placed.control);
        let barred = placed.label.starts_with('(');
        let ink = match (on, barred) {
            (true, _) => INK,
            (_, true) => MUTED,
            _ => NOTE,
        };
        self.put_right(frame, &placed.label, placed.rect, ink);
        let w = self.width_of(Face::Body, &placed.label);
        let line = self.line_of(Face::Body);
        let under = Rect {
            x: placed.rect.right() - w,
            y: placed.rect.y + (placed.rect.h + line) / 2 - self.art(3.0),
            w,
            h: self.art(1.5).max(1),
        };
        paint::fill(frame, under, ink);
    }

    fn draw_emblem(&self, frame: &mut Frame, company: Option<u32>, r: Rect) {
        let at = (r.x, r.y);
        self.skin.image(
            frame,
            &self.board,
            self.emblem_of(company),
            at,
            Some((r.w, r.h)),
        );
    }

    /// The price of a share, how many the player has, and what those are worth.
    fn market_figures(row: &MarketRow) -> [String; 3] {
        let held = match row.held {
            0 => "-".to_string(),
            held if held % 1_000 == 0 => format!("{}K", held / 1_000),
            held => count(held),
        };
        let worth = match row.held {
            0 => String::new(),
            held => money((held * row.price) as f64),
        };
        [format!("${}", row.price), held, worth]
    }

    fn draw_market_row(&self, frame: &mut Frame, view: &MarketView, row: &MarketRow, r: Rect) {
        if row.company == view.shown {
            paint::wash(frame, r, paint::CHOSEN_EDGE, 40);
        }
        let columns = self.market_columns(r);
        self.draw_emblem(frame, row.company, columns.emblem);
        let y = r.y + (r.h - self.line_of(Face::Body)) / 2;
        let name = columns.name;
        // Where there is no room for a name the emblem has to do, as there.
        if name.w > self.art(90.0) {
            let words = crate::host::shortened(&row.name);
            let words = self
                .skin
                .cut_short(&self.board, Face::Body, &words, name.w)
                .into_owned();
            self.put(frame, &words, (name.x, y), INK, name.right());
        }
        let figures = Chrome::market_figures(row);
        for (words, place) in figures.iter().zip(columns.figures) {
            let ink = if words.starts_with('-') && words.len() > 1 {
                REFUSED
            } else {
                INK
            };
            self.put_right(frame, words, place, ink);
        }
    }

    /// The player's own money.
    fn draw_purse(&self, frame: &mut Frame, view: &MarketView, r: Rect) {
        let (line, pad) = (self.line_of(Face::Body), self.art(16.0));
        let total = view.cash + view.stock;
        let lines = [
            ("Cash", view.cash),
            ("Shares", view.stock),
            ("Together", total),
            ("Can spend", view.power),
        ];
        // The player's portrait over it, as high as the lines leave room for.
        let step = line + self.art(2.0);
        let top = Rect {
            x: r.x + pad,
            y: r.y + pad / 2,
            w: r.w - 2 * pad,
            h: (r.h - lines.len() as i64 * step - 2 * pad).max(line),
        };
        let wide = self.draw_face(frame, view.face, top);
        let beside = Rect {
            x: top.x + wide,
            w: top.w - wide,
            ..top
        };
        let title = (self.skin).wrap(&self.board, Face::Body, "Your own money", beside.w);
        for (nth, words) in title.iter().enumerate() {
            let row = Rect {
                y: beside.y + (beside.h - title.len() as i64 * line) / 2 + nth as i64 * line,
                h: line,
                ..beside
            };
            self.centred(frame, Face::Body, words, row, NOTE);
        }
        let mut y = top.bottom() + pad / 2;
        for (nth, (what, sum)) in lines.into_iter().enumerate() {
            let row = Rect {
                x: r.x + pad,
                y,
                w: r.w - 2 * pad,
                h: line,
            };
            if nth == 2 {
                text::rect(frame, row.x + row.w / 2, y, row.w / 2, 1, INK);
            }
            self.put(frame, what, (row.x, y), INK, row.right());
            let ink = if sum < 0 { REFUSED } else { INK };
            self.put_right(frame, &money(sum as f64), row, ink);
            y += step;
        }
    }

    /// One company closely.
    fn draw_shares(&self, frame: &mut Frame, view: &MarketView, r: Rect) {
        let (line, pad) = (self.line_of(Face::Body), self.felt_pad(r));
        let head = self.crest_height() - self.art(10.0);
        let emblem = Rect {
            x: r.x + pad,
            y: r.y + self.art(6.0),
            w: head,
            h: head,
        };
        self.draw_emblem(frame, view.shown, emblem);
        let close = self.market_buttons()[0].rect;
        let left = emblem.right() + pad;
        let title = self
            .skin
            .cut_short(&self.board, Face::Large, &view.title, close.x - pad - left)
            .into_owned();
        let y = emblem.y + (head - self.line_of(Face::Large)) / 2;
        let face = Face::Large;
        self.skin
            .write(frame, &self.board, face, &title, (left, y), NOTE, close.x);

        let places = self.share_figures();
        for (nth, place) in places.into_iter().enumerate() {
            let side = line - self.art(4.0);
            let tick = Rect {
                x: place.right() - side,
                y: place.y + (place.h - side) / 2,
                w: side,
                h: side,
            };
            let on = self.bank.curves[nth];
            let hover = self.hover == Some(Control::ShareCurve(nth));
            paint::edge(frame, tick, if hover { INK } else { GRID });
            if on {
                let inner = Rect {
                    x: tick.x + side / 4,
                    y: tick.y + side / 4,
                    w: side - 2 * (side / 4),
                    h: side - 2 * (side / 4),
                };
                paint::fill(frame, inner, INKS[nth]);
            }
            let what = match (nth, view.year) {
                (2 | 3, Some(year)) => format!("{}, {year}", SHARE_FIGURES[nth]),
                (2 | 3, None) => format!("{} so far", SHARE_FIGURES[nth]),
                _ => SHARE_FIGURES[nth].to_string(),
            };
            let ink = if hover { NOTE } else { INK };
            let at = (place.x, place.y + self.art(2.0));
            self.put(frame, &what, at, ink, tick.x);
            let sum = view.figures[nth];
            let words = match nth {
                0 => format!("${sum:.0}"),
                _ => dollars(sum),
            };
            let room = Rect {
                w: tick.x - self.art(12.0) - place.x,
                ..place
            };
            let ink = if sum < 0.0 { REFUSED } else { ink };
            self.put_right(frame, &words, room, ink);
        }
        self.draw_holders(frame, view, r, places);
        let below = places[4].bottom() + self.art(10.0);
        let room = Rect {
            x: r.x + pad,
            y: below,
            w: r.w - 2 * pad,
            h: r.bottom() - self.art(8.0) - below,
        };
        if view.words.is_empty() {
            self.draw_share_curves(frame, view, room);
            return;
        }
        // What is to be said stands over the curves.
        let ink = if view.presses { REFUSED } else { NOTE };
        let words = self.skin.wrap(&self.board, Face::Body, &view.words, room.w);
        let deep = words.len() as i64 * line + self.art(6.0);
        for (nth, words) in words.iter().enumerate() {
            let at = (room.x, room.y + nth as i64 * line);
            self.put(frame, words, at, ink, room.right());
        }
        let room = Rect {
            y: room.y + deep,
            h: room.h - deep,
            ..room
        };
        self.draw_share_curves(frame, view, room);
    }

    /// Those who have most of its shares, beside the figures.
    fn draw_holders(&self, frame: &mut Frame, view: &MarketView, r: Rect, places: [Rect; 5]) {
        let pad = self.felt_pad(r);
        let left = places[0].right() + 2 * pad;
        let place = |nth: usize| Rect {
            x: left,
            w: r.right() - pad - left,
            ..places[nth]
        };
        let head = place(0);
        let at = self.art(2.0);
        self.put(frame, "Has most", (left, head.y + at), NOTE, head.right());
        self.put_right(frame, "Shares", head, NOTE);
        // The last line is the public's; those who find no place are told together.
        let room = 3;
        let few = view.holders.len() <= room;
        let named = if few { room } else { room - 1 };
        let mut lines: Vec<(String, i64)> = view.holders.iter().take(named).cloned().collect();
        let mut faces: Vec<u8> = view.faces.iter().take(named).copied().collect();
        // The others and the public are a shadow, as there.
        faces.resize(room + 1, 0);
        let rest = view.holders.iter().skip(named);
        if !few {
            lines.push(("Others".to_string(), rest.map(|(_, held)| held).sum()));
        }
        lines.push(("The public".to_string(), view.public));
        for (nth, (name, held)) in lines.into_iter().enumerate() {
            let mut row = place(nth + 1);
            let wide = self.draw_face(frame, faces[nth], row);
            let beside = wide + self.art(8.0).min(wide);
            (row.x, row.w) = (row.x + beside, row.w - beside);
            let held = count(held);
            let end = row.right() - self.width_of(Face::Body, &held) - pad;
            let name = self
                .skin
                .cut_short(&self.board, Face::Body, &name, end - row.x)
                .into_owned();
            self.put(frame, &name, (row.x, row.y + at), INK, end);
            self.put_right(frame, &held, row, INK);
        }
    }

    /// The years as curves over a grid of dollars, with the price up to now.
    fn draw_share_curves(&self, frame: &mut Frame, view: &MarketView, r: Rect) {
        let small = self.line_of(Face::Small);
        let chosen: Vec<usize> = (0..5).filter(|nth| self.bank.curves[*nth]).collect();
        let sums = |nth: usize| {
            let past = view.years.iter().map(move |(_, share)| share[nth]);
            past.chain((nth == 0).then_some(view.figures[0]))
        };
        let all = chosen.iter().flat_map(|nth| sums(*nth));
        let (low, high) = all.fold((0.0_f64, 1.0_f64), |(low, high), one| {
            (low.min(one), high.max(one))
        });
        // Steps of whole dollars that a reader can count in.
        let step = round_step((high - low) / STEPS as f64);
        let low = (low / step).floor() * step;
        let steps = ((high - low) / step).ceil().max(1.0) as i64;
        let high = low + steps as f64 * step;
        let labels = (0..=steps).map(|nth| dollars_short(low + nth as f64 * step));
        let labels: Vec<String> = labels.collect();
        let wide = labels.iter().map(|words| self.width_of(Face::Small, words));
        let left = wide.max().unwrap_or(0) + self.art(8.0);
        let room = Rect {
            x: r.x + left,
            y: r.y + small / 2,
            w: r.w - left - self.art(6.0),
            h: r.h - small / 2 - small - self.art(6.0),
        };
        if room.h < 2 * small || room.w < 20 {
            return;
        }
        let y_of = |sum: f64| {
            let part = (high - sum) / (high - low);
            room.y + (part * (room.h - 1) as f64).round() as i64
        };
        for (nth, words) in labels.iter().enumerate() {
            let y = y_of(low + nth as f64 * step);
            text::rect(frame, room.x, y, room.w, 1, GRID);
            let w = self.width_of(Face::Small, words);
            let at = (room.x - self.art(6.0) - w, y - small / 2);
            let ink = INK;
            self.skin
                .write(frame, &self.board, Face::Small, words, at, ink, room.x);
        }
        // The years that are over, each at its end, and the running one up to its own.
        let count = view.years.len();
        let places = count.max(1) as f64;
        let x_of = |at: f64| room.x + (at / places * (room.w - 1) as f64).round() as i64;
        for x in [room.x, room.right() - 1] {
            text::rect(frame, x, room.y, 1, room.h, GRID);
        }
        let mut free = i64::MIN;
        for (nth, (year, _)) in view.years.iter().enumerate() {
            let x = x_of(nth as f64);
            text::rect(frame, x, room.bottom(), 1, self.art(4.0).max(2), GRID);
            let words = year.to_string();
            let w = self.width_of(Face::Small, &words);
            let at = (x - w / 2).clamp(room.x - w / 2, r.right() - w);
            if at > free {
                let y = room.bottom() + self.art(4.0);
                let to = (at, y);
                self.skin
                    .write(frame, &self.board, Face::Small, &words, to, INK, r.right());
                free = at + w + self.art(8.0);
            }
        }
        for nth in chosen {
            let past = view.years.iter().enumerate();
            let mut points: Vec<(i64, i64)> = past
                .map(|(at, (_, share))| (x_of(at as f64), y_of(share[nth])))
                .collect();
            if nth == 0 && count > 0 {
                let now = (count - 1) as f64 + view.gone;
                points.push((x_of(now), y_of(view.figures[0])));
            }
            for two in points.windows(2) {
                for down in 0..self.art(2.5).max(1) {
                    let [from, to] = [two[0], two[1]].map(|(x, y)| (x, y + down));
                    paint::line(frame, r, from, to, INKS[nth]);
                }
            }
        }
        if count == 0 {
            let words = "The curves begin when the first year is over.";
            // Between two lines of the grid.
            let over = Rect {
                y: y_of(low + step),
                h: y_of(low) - y_of(low + step),
                ..room
            };
            self.centred(frame, Face::Body, words, over, MUTED);
        }
    }

    pub(super) fn turn_curve(&mut self, nth: usize) {
        if let Some(on) = self.bank.curves.get_mut(nth) {
            *on = !*on;
        }
    }
}

/// A step of 1, 2, 5 or ten times that, no less than what is asked for.
fn round_step(least: f64) -> f64 {
    let ten = 10.0_f64.powf(least.max(0.25).log10().floor());
    let steps = [1.0, 2.0, 5.0, 10.0].map(|by| by * ten);
    let fit = steps.into_iter().find(|step| *step >= least.max(0.25));
    fit.unwrap_or(10.0 * ten)
}

fn dollars_short(sum: f64) -> String {
    let sign = if sum < 0.0 { "-" } else { "" };
    let sum = sum.abs();
    match (sum - sum.round()).abs() < 0.001 {
        true => format!("{sign}${sum:.0}"),
        false => format!("{sign}${sum:.2}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_goes_by_steps_that_can_be_counted_in() {
        for (least, step) in [
            (0.1, 0.5),
            (0.9, 1.0),
            (1.1, 2.0),
            (12.0, 20.0),
            (21.0, 50.0),
        ] {
            assert!((round_step(least) - step).abs() < 1e-9, "{least}");
        }
        assert_eq!(dollars_short(-0.5), "-$0.50");
        assert_eq!(dollars_short(15.0), "$15");
    }
}
