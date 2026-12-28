# Running on another company's track (v1)

2026-12-28. Asked because no company in this game can join its track to another's (`Refusal::OthersTrack`). **In the original anybody can.** This page says what it does there and what it would take here. Nothing of it is built.

**Seen** in the running original 1.05: *Germantown*, January to August 1860, a game of 120 months in which four other companies have lines and the player has a company without track. **Read** in the program where an address stands.

## The original

| Question | Answer | How it is known |
|---|---|---|
| **May I join another company's track?** | Yes, at its middle, by a drag like any other. No question, no message, no fee. The other track is red while track is laid | seen: 48 pieces from the line of *Madison & Dubuque* for $133K, the price of the track |
| **May my train run on it?** | Yes. Two stations of mine that only their track joins made a valid route, and the train ran it | seen |
| **May it stop at their station?** | Their station can be put on the route. The train was not bought | seen as far as that |
| **May I put a station on their track?** | No (`RT3.lng` 2903), nor bulldoze it (422) | read |
| **What does it cost?** | A share of what each trip brings, by how much of the way was theirs. Nothing for building, no rent by the month | read (`0x004abf00`), seen |
| **How is the share counted?** | Every vehicle of the train adds its way to the owner of the piece it is on (`0x004b0f47`, `0x004a6e70`), for three owners at the most. On arrival each gets revenue × their way / all the way, and the train's company the rest | read |
| **Does it come out so?** | One trip brought $12,522.53. *Madison & Dubuque* got $3,677.25 of it, under *misc. revenue*: **29.37 %**. By the length of the pieces between the two stations 1,224 of 4,189 units are theirs: **29.23 %** | seen |
| **Who gives way?** | The train that is not on its own company's track, whatever its priority is (`0x004b2580`) | read; the manual says so |
| **Breakdowns** | on the track of another company half as likely, and none on that of another human player (`0x004afdb0`) | read |
| **Do the other companies do it?** | **Never seen.** In 127 saves with track of two companies or more, and on the four maps that have such, no piece is joined to another company's, no train stands on another's track and none has another's station among its stops | counted; the same count finds the two joints made here |

**So it does not explain Germantown after five years,** where the companies here build more than the original's: there too no line is shared, at any month.

## What it would take here

Every company here has a network of its own, and trains of two companies never meet. That is what would change.

1. **Laying.** `check_others` lets an end lie on another's track. The joint belongs to both networks: a piece of theirs gets a branch. Undo, the bulldozer and a company's end have to heed it.
2. **Ways.** A train's way is looked for over all track that hangs together, with the owner of each stretch.
3. **Meeting.** All companies' trains on one stretch are weighed against each other, with the last place for one that is a guest (this was to be `trains` 10).
4. **Money.** The share as above, on a line of the books that is there already (*misc. revenue*), and rule B of [rules-106-v1.md](rules-106-v1.md) with it.
5. **Another's stations as stops.** What is loaded there, and who has its passengers, was not looked at in the original.
6. **What hangs on it:** mergers and bankruptcy, rights in territories, `standing.rs` where a save has such joints (`JointWithAnother` drops them now), goals that ask for a connection (**whether another's track counts for them is not known, and matters most for play**), kept games by a version of their own.
7. **The window:** a drag may begin and end on red track; the route's map shows it; the ledger tells what others were paid and paid.
8. **The bot** could reach a town over a stranger's line for the price of two short branches. That is the largest effect on play that is to be expected, and it would change every scripted win.
9. **The other companies** need nothing: they do not do it. They would only be paid.

It is a change of the kind that several trains was, through engine, window and bot. Points 1 to 4 belong together; 5 and 8 can follow.
