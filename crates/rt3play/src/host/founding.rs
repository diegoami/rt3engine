//! How the player's company is founded (#764): what the window for it proposes, and what comes
//! of what they choose there. The rule is the engine's (`docs/evidence/found-a-company-v1.md`).

use engine::session::{Refusal, SessionOrder};
use rt3_kit::companies::Range;

use super::{count, money, words, ActionError, SessionHost};
use crate::railway::{Draft, FoundingView};

/// The first of the original's proposed names in `RT3.lng`, and how many there are.
const PROPOSED: i64 = 534;
const NAMES: u64 = 40;

impl SessionHost {
    /// Whether the player can say now how their company is founded.
    pub fn may_found(&self) -> bool {
        self.session.own_money_to_found_with().is_some()
    }

    /// What the window stands at as it opens: all the money there is, as the original has it, a
    /// name out of its forty, and the first emblem.
    pub fn propose_founding(&self) -> Option<Draft> {
        let own = self.session.own_money_to_found_with()?.most;
        Some(Draft {
            own,
            outside: Range::outside_for(own, self.session.reputation()).most,
            name: self.proposed_name(0).unwrap_or_default(),
            emblem: 0,
            names: 0,
        })
    }

    /// One of the proposed names, each game beginning at another. None without the
    /// installation's words.
    pub fn proposed_name(&self, nth: u64) -> Option<String> {
        let at = (self.session.seed() % NAMES + nth) % NAMES;
        let skin = self.skin.as_ref()?;
        let name = skin.string(PROPOSED + at as i64)?;
        Some(name.trim().to_string())
    }

    /// Reads for the window what a draft comes to.
    pub fn read_founding(&mut self, draft: Option<&Draft>) {
        self.drafted = draft.cloned();
    }

    pub(super) fn founding_view(&self) -> Option<FoundingView> {
        let draft = self.drafted.as_ref()?;
        let own = self.session.own_money_to_found_with()?;
        let checked =
            (self.session).check_founding((draft.own, draft.outside), &draft.name, draft.emblem);
        let (words, stands) = match checked {
            Ok((founding, _)) => {
                let part = founding.founders as f64 / founding.shares.max(1) as f64 * 100.0;
                let words = format!(
                    "It begins with {} in cash. Of its {} shares {} are yours, {part:.0}%.",
                    money(founding.cash as f64),
                    count(founding.shares),
                    count(founding.founders),
                );
                (words, true)
            }
            Err(refusal) => {
                let (why, remedy) = words::refusal(&Refusal::Founding(refusal));
                (format!("{why}. {remedy}").trim_end().to_string(), false)
            }
        };
        Some(FoundingView {
            reputation: self.session.reputation(),
            own,
            outside: Range::outside_for(draft.own, self.session.reputation()),
            words,
            stands,
        })
    }

    /// Founds it so. The game begins once more with that company.
    pub fn found_company(&mut self, draft: &Draft) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::FoundCompany {
            own: draft.own,
            outside: draft.outside,
            name: draft.name.trim().to_string(),
            emblem: draft.emblem,
        })?;
        self.known = None;
        self.written.forget_words();
        self.read_industries();
        Ok(())
    }

    /// What the player's company is called: the name they gave it, that of the one they took
    /// over, or else that it is theirs.
    pub(crate) fn own_name(&self) -> String {
        if self.session.company_lost().is_some() {
            return "Your old company".to_string();
        }
        crate::news::own_name(&self.session)
            .unwrap_or("Your company")
            .to_string()
    }
}
