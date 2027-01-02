//! The map's news and choices in the window (#397): what was said as cards, and the
//! answer to a choice.

use std::cell::RefCell;
use std::rc::Rc;

use engine::session::{Said, SessionOrder};

use rt3ctl::diary::Entry;

use super::standing::takeover;
use super::{ActionError, SessionHost};
use crate::log::Log;
use crate::news::{self, Card, News};

/// The cards as they were last written, and what they were written from.
#[derive(Debug, Default)]
pub(super) struct Written {
    said: RefCell<Vec<Said>>,
    cards: RefCell<Rc<Vec<Card>>>,
    /// The status lines, and the tick and the orders they were read at.
    status: RefCell<((u64, usize), Vec<String>)>,
    /// How many cards the game was opened with.
    pub read: usize,
}

impl Written {
    /// The cards are to be written anew.
    pub fn forget_words(&mut self) {
        self.said.get_mut().clear();
        *self.cards.get_mut() = Rc::default();
        *self.status.get_mut() = Default::default();
    }
}

impl SessionHost {
    /// How much of the news a game that is opened has shown before: all of it, but
    /// for a choice that is open. A new game's has not been shown.
    pub(super) fn news_read(&mut self) {
        let session = &self.session;
        let fresh = session.tick() == 0 && session.orders().is_empty();
        let asks = usize::from(session.asked().is_some());
        self.written.read = match fresh {
            true => 0,
            // What was said as the game began is one more.
            false => session.news().len() + usize::from(session.railways().is_some()) - asks,
        };
    }

    /// The news so far. The status lines are read only when they are shown.
    pub fn news(&self, status: bool) -> News {
        let session = &self.session;
        if !session.has_events() {
            return News::default();
        }
        let skin = self.skin.as_deref();
        // The railway the game begins with is told before what the map says.
        let first = usize::from(session.railways().is_some());
        if first > self.written.cards.borrow().len() {
            let mut cards = self.written.cards.borrow_mut();
            Rc::make_mut(&mut cards).extend(takeover(session));
        }
        let (now, mut before) = (session.news(), self.written.said.borrow_mut());
        if now != before.as_slice() {
            let same = now.iter().zip(before.iter());
            let same = same.take_while(|(now, before)| now == before).count();
            let mut cards = self.written.cards.borrow_mut();
            let all = Rc::make_mut(&mut cards);
            all.truncate(first + same);
            all.extend(
                now[same..]
                    .iter()
                    .map(|said| news::card(said, session, skin, &|one| self.chairman(one))),
            );
            *before = now.to_vec();
        }
        let mut lines = Vec::new();
        if status {
            let key = (session.tick(), session.orders().len());
            let mut kept = self.written.status.borrow_mut();
            if kept.0 != key || kept.1.is_empty() {
                *kept = (key, news::status(session, skin));
            }
            lines.clone_from(&kept.1);
        }
        News {
            kept: true,
            cards: Rc::clone(&self.written.cards.borrow()),
            read: self.written.read,
            asks: session.asked().is_some(),
            status: lines,
            lasting: match status {
                true => crate::lasting::page(session),
                false => Vec::new(),
            },
        }
    }

    /// The place of the first of the map's news among the cards.
    pub(crate) fn first_card(&self) -> usize {
        usize::from(self.session.railways().is_some())
    }

    /// Reads what happened since it was asked last.
    pub fn read_log(&mut self) {
        let mut log = self.log.borrow_mut();
        log.read(&self.session);
        log.word_news(|index| {
            let cards = self.news(false).cards;
            let card = cards.get(self.first_card() + index)?;
            let what = card.line();
            // A newspaper's words are under its headline, and others go on after their first line.
            let why = match card.title {
                Some(_) => card.words.clone(),
                None => card.words.trim_start().strip_prefix(&what)?.to_string(),
            };
            let mut told = String::new();
            for line in why.lines().map(str::trim).filter(|line| !line.is_empty()) {
                // A paragraph may end without a stop.
                if told.ends_with(char::is_alphanumeric) {
                    told.push('.');
                }
                if !told.is_empty() {
                    told.push(' ');
                }
                told.push_str(line);
            }
            let why = told;
            Some((what, why, card.kind == news::Kind::Message))
        });
    }

    /// Writes what the bot beside the player says, and did not order, into the log. The session
    /// does not know of it: a game that is opened again does not have it there.
    pub fn say_in_log(&self, words: &str) {
        self.log.borrow_mut().say(&self.session, words);
    }

    /// Says who gave the orders, for the log.
    pub fn tell_hands(&self, hands: rt3ctl::whose::Hands) {
        self.log.borrow_mut().tell_hands(hands);
    }

    /// What happened, as far as it was read.
    pub fn log(&self) -> Rc<RefCell<Log>> {
        Rc::clone(&self.log)
    }

    /// Goes on with what was read of this game as it was worked out, and with the reasons that
    /// the bot wrote down for it.
    pub(crate) fn go_on_with_log(&mut self, log: Log, diary: &[Entry]) {
        self.log = Rc::new(RefCell::new(log));
        self.read_log();
        for entry in diary {
            self.explain(entry);
        }
    }

    pub(crate) fn explain(&self, entry: &Entry) {
        self.log.borrow_mut().explain(entry, &self.session);
    }

    /// Answers the choice that is open, by the place of the answer.
    pub fn answer(&mut self, answer: usize) -> Result<(), ActionError> {
        let Some(event) = self.session.asked().map(|asked| asked.event.id) else {
            return Ok(());
        };
        self.flush()?;
        self.apply(SessionOrder::AnswerChoice {
            event,
            answer: answer + 1,
        })?;
        self.core.forget_refusal();
        self.read_industries();
        Ok(())
    }
}
