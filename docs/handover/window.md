# Handover: the window, the start screen and the import of saves

As of 2026-12-28, branch `claude/track-b-newplayer`, on the joint branch at e802fa7d.

- **Green:** the ledger's new pages (Overview, Haulage, Companies), every figure they share held against the original: [ledger-v1.md](../evidence/ledger-v1.md).
- **Green:** the chair of another company by a vote: [mergers-v1.md](../evidence/mergers-v1.md#a-vote-for-a-chair). All eleven gates ran on 92ba1274; evidence had one drift, a file the joint branch had remade already.
- **Green:** the campaign's page: [campaign-v1.md](../evidence/campaign-v1.md). *Go West!* was played there from its first day to gold (October 1848) by mouse. That map has no level, so no game on *Easy* was played; the other 15 were not played there to an end from their first day.
- **Green, gates not run:** 2f11e34c, by which a click on the words over the map goes to the town they name. Its own window tests pass.
- **Open:** the draft of a line does not say "of it a bridge for $..."; it waits for the bridge over dry valleys (`claude/track-c-fidelity`, 6938177b).
- **Open in the ledger:** a company's largest shareholders, a share's figures of now, the mean speed on the first page.
- **Open, asked of the running original:** whether the trains of a company one takes over keep their stops. Here they do, and earned less than half in a year on one save.
- **Open:** a group for Rome once stood at Naples for over a year; nobody has looked at whether travellers wait too long. Resigning without a new chair is left out on purpose ([why](../evidence/manual-against-engine-v1.md)).
- **Trap:** what was paid for track and stations lies in the list that Undo uses (`cleared`). Whoever moves a company settles its books first (`settle_books`), or its worth is wrong.
- **Trap:** the numbers of stations and towers follow the company (`Session.numbers`, `Guest.numbers`), not the player. A game counts for the campaign by the file `<game>.campaign` beside it alone.
