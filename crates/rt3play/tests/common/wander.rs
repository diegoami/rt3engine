//! Clicking through all that a window offers, for its tests and for the example that draws it.

use std::collections::BTreeMap;

use rt3play::chrome::{Chrome, Control, Rect};

/// The controls that a click in their middle reaches.
fn open(chrome: &Chrome) -> Vec<(Control, Rect)> {
    let all = chrome.controls().into_iter();
    let open = all.filter(|(control, rect)| {
        let (x, y) = rect.centre();
        chrome.control_at(x, y) == Some(*control)
    });
    open.collect()
}

/// The middle of the control whose kind was clicked least so far, by the names of the kinds.
/// Leaving the game, or taking up another, is no click for this.
pub fn least_known(chrome: &Chrome, known: &mut BTreeMap<String, usize>) -> Option<(f64, f64)> {
    let kind = |control: &Control| {
        let name = format!("{control:?}");
        let leaves = ["Quit", "Leave)", "Load", "Reopen", "Campaign"];
        let kind = name.chars().filter(|letter| !letter.is_ascii_digit());
        (!leaves.iter().any(|one| name.contains(one))).then(|| kind.collect::<String>())
    };
    let open = open(chrome).into_iter().filter_map(|(control, rect)| {
        let kind = kind(&control)?;
        Some((known.get(&kind).copied().unwrap_or(0), kind, rect.centre()))
    });
    let (_, kind, at) = open.min_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)))?;
    *known.entry(kind).or_default() += 1;
    Some(at)
}

/// The controls that lie on each other in part, though both can be clicked.
pub fn on_each_other(chrome: &Chrome) -> Vec<String> {
    let within = |a: &Rect, b: &Rect| {
        a.x >= b.x && a.y >= b.y && a.right() <= b.right() && a.bottom() <= b.bottom()
    };
    // The art's own buttons share an edge.
    let apart = |a: &Rect, b: &Rect| {
        a.right() <= b.x + 2
            || b.right() <= a.x + 2
            || a.bottom() <= b.y + 2
            || b.bottom() <= a.y + 2
    };
    // The log's and the ledger's panels, and its ribbon, lie beside and over any other, and the marks on a map
    // stand where the stations are.
    let free = ["Log", "Ledger", "LeaveCargo", "LeaveNew", "Map(", "AddStop"];
    let open = open(chrome).into_iter().filter(|(control, _)| {
        let name = format!("{control:?}");
        !free.iter().any(|free| name.starts_with(free))
    });
    let open: Vec<(Control, Rect)> = open.collect();
    let mut found = Vec::new();
    for (nth, (one, a)) in open.iter().enumerate() {
        for (other, b) in &open[nth + 1..] {
            if !apart(a, b) && !within(a, b) && !within(b, a) {
                found.push(format!("on each other: {one:?} {a:?}, {other:?} {b:?}"));
            }
        }
    }
    found
}

/// The sheets that are open now, by their names, and where: one at a time is meant to be.
pub fn sheets(chrome: &Chrome) -> Vec<(&'static str, Rect)> {
    let all = [
        (
            "briefing",
            chrome.briefing_open().then(|| chrome.briefing_rect()),
        ),
        ("outcome", chrome.result_rect()),
        ("bank", chrome.bank_rect()),
        ("cargo or ledger", chrome.cargo_desk_rect()),
        ("industry", chrome.industry_rect()),
        ("rights", chrome.rights_rect()),
        ("train's question", chrome.retire_rect()),
        ("name", chrome.name_rect()),
        ("founding", chrome.founding_rect()),
        ("news", chrome.news_rect()),
        ("something new", chrome.novelty_rect()),
        ("question to take down", chrome.take_rect()),
        ("file menu", chrome.file_rect()),
    ];
    let open = all.into_iter();
    open.filter_map(|(name, rect)| Some((name, rect?)))
        .collect()
}
