//! Reapply the timed orders through the same durable store as the client.
use super::*;
use crate::session_cmd::{Action, SessionCommand, SessionStore};

pub(super) fn save(job: &Job, play: &Play, dir: &Path) -> Result<(), String> {
    let checkpoint = dir.join("session.json");
    let log = dir.join("orders.jsonl");
    let path = Some(job.source.root().to_owned());
    let command = SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: path.clone(),
        json: false,
        action: Action::InitMap {
            map: play.map.clone(),
            months: job.cfg.months,
            seed: play.seed,
            costs: true,
            computer_players: job.cfg.computers,
        },
    };
    session_cmd::dispatch(command, job.choice.clone(), false).map_err(err)?;
    let mut opened =
        SessionStore::open_as(checkpoint, log, path, job.choice.clone()).map_err(err)?;
    let (session, store) = (&mut opened.session, &mut opened.store);
    for (i, timed) in play.orders().iter().enumerate() {
        session.step_ticks(
            timed
                .at_tick
                .checked_sub(session.tick())
                .ok_or("unordered replay")?,
        );
        if session.tick() != timed.at_tick {
            return Err(format!("clock stopped before order {}", i + 1));
        }
        store.save(session).map_err(err)?;
        session
            .apply(timed.order.clone())
            .map_err(|why| format!("order {} refused: {}", i + 1, why.name()))?;
        store.commit(session, &timed.order).map_err(err)?;
    }
    session.step_ticks(play.session.tick() - session.tick());
    store.save(session).map_err(err)
}

pub(super) fn verify(job: &Job, dir: &Path, result: &Value) -> Result<(), String> {
    let opened = SessionStore::open_as(
        dir.join("session.json"),
        dir.join("orders.jsonl"),
        Some(job.source.root().to_owned()),
        job.choice.clone(),
    )
    .map_err(err)?;
    let actual = finish(&opened.session, job.cfg.ordinary)?;
    if actual != result["finish"] {
        return Err("replay diverged from the played game".into());
    }
    Ok(())
}
