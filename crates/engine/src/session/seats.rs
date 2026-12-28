//! A map on which the player chooses whose company they run (`docs/evidence/seven-maps-v1.md`):
//! *State of Germany* alone. Three companies stand there with a chairman each, alike but for the
//! countries in which they may build. The map asks at the start; *human control* seats the
//! player, and the two others are ended by its events. Nothing was theirs.

use std::fmt::Write;

use super::Session;
use crate::rules::{Party, Subject};

/// A company the player may choose, and who runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    pub company: u32,
    pub player: u32,
    pub name: String,
    /// In which territories it may build, by their ids.
    pub access: Vec<bool>,
}

#[derive(Debug, Clone)]
pub(super) struct Seats {
    seats: Vec<Seat>,
    chosen: Option<usize>,
}

impl Session {
    /// Lets the player choose a company as the map asks for it, a boot input: with its
    /// territories, before any order, or `None`. The first is theirs till then.
    pub fn with_seats(mut self, seats: Vec<Seat>) -> Option<Session> {
        self.land.as_ref()?;
        if !self.orders.is_empty() || self.tick != 0 || seats.len() < 2 {
            return None;
        }
        self.seats = Some(Box::new(Seats {
            seats,
            chosen: None,
        }));
        self.boot_digest.take();
        self.seat_the_first();
        if self.scenario.is_some() {
            self.start_rules();
        }
        Some(self)
    }

    /// The company the player chose on a map that asks for it.
    pub fn seat(&self) -> Option<&Seat> {
        let seats = self.seats.as_ref()?;
        seats.seats.get(seats.chosen?)
    }

    /// Whether the map lets the player choose a company.
    pub(super) fn has_seats(&self) -> bool {
        self.seats.is_some()
    }

    /// Those who are there till one was chosen: companies, or their chairmen.
    pub(super) fn seated(&self, of: fn(&Seat) -> u32) -> Option<Vec<Party>> {
        let seats = self.seats.as_ref().filter(|seats| seats.chosen.is_none())?;
        let all = seats.seats.iter().enumerate();
        Some(
            all.map(|(at, seat)| Party {
                id: of(seat) as i32,
                human: at == 0,
            })
            .collect(),
        )
    }

    pub(super) fn seat_the_first(&mut self) {
        if let Some(seats) = &mut self.seats {
            seats.chosen = None;
            let access = seats.seats[0].access.clone();
            self.may_build_in(access);
        }
    }

    /// The player takes the seat of the player an event is about.
    pub(super) fn take_seat(&mut self, subject: Subject) {
        let Some((seats, player)) = self.seats.as_mut().zip(subject.player) else {
            return;
        };
        let at = |seat: &Seat| seat.player as i32 == player.id;
        let Some(at) = seats.seats.iter().position(at) else {
            return;
        };
        seats.chosen = Some(at);
        let access = seats.seats[at].access.clone();
        let whose: Vec<(u32, u32)> = seats
            .seats
            .iter()
            .map(|one| (one.company, one.player))
            .collect();
        self.may_build_in(access);
        // The one is the player's now. The others end with nothing: they built nothing.
        if let Some(rivals) = &mut self.rivals {
            let seat = |company: u32| whose.iter().any(|one| one.0 == company);
            let runs = |player: i32| whose.iter().any(|one| one.1 as i32 == player);
            for (company, _) in &whose {
                rivals.stakes.forget(*company);
            }
            rivals.all.retain(|one| !seat(one.id));
            rivals.lone.retain(|one| !runs(one.id));
            rivals.railways.retain(|one| !seat(one.company));
            rivals.count_holders();
        }
    }

    fn may_build_in(&mut self, access: Vec<bool>) {
        if let Some(land) = &mut self.land {
            let all = land.access.iter_mut().zip(access);
            all.for_each(|(held, may)| *held = may);
        }
    }

    pub(super) fn write_seats(&self, boot: bool, out: &mut String) {
        let Some(seats) = &self.seats else { return };
        if !boot {
            return writeln!(out, "seat {:?}", seats.chosen).unwrap();
        }
        for seat in &seats.seats {
            let access: String = seat
                .access
                .iter()
                .map(|may| if *may { '1' } else { '0' })
                .collect();
            let name = super::escape(&seat.name);
            writeln!(out, "seat {} {} {name} {access}", seat.company, seat.player).unwrap();
        }
    }
}
