# The original's buttons, and ours (v1)

2026-12-30, on the owner's choice of 2026-12-30 between three pictures (the original's, ours, and these). Looked at in the installation's art of 1.05 and in private pictures of the running original (the main menu, the window for a train, a train's details, the file menu, dialogs). Claim level: seen, unless something else is said.
Code: `crates/rt3play/src/skin/brass.rs`, used by the game (`chrome/paint.rs`, `button`) and by the start screen (`launch.rs`, `draw_button`).

## What the original has

| What | Where in the installation |
|---|---|
| A plate of brass with round corners, raised and sunk | `BuildingDetail.imb` 0 and 1, 150 x 56; the same brass in `FileOpt.imb`, `TrainBuy.imb` and `DefaultDialog.win` |
| The words on it: Copperplate, small capitals, dark | the fonts `Copp_20`, `Copp_25`, `Copp_30` |
| The start screen's plates | `Setup_Buttons.imb`, 512 x 98: 3 at rest, 1 pressed |
| The words on those: letters that stand out of the brass | the font `Arial3D_44` |
| The buttons of a train's window, each a picture on such a plate without words | `TrainDetail.imb`: an eye (121, go to the train), a camera with a lock (123, follow), a locomotive and a barrel (125, retire), one locomotive for another (127), a stamp (118, copy), boxes (18, its cargo) |

A button under the pointer is a little lighter, a pressed one is the sunk plate, and one that is not to be had is darker.

## What ours do

- **One drawing for all buttons** of the bar, the panels, the sheets, the menu and the start screen. The plate is made as wide as the button is, and its round ends stay as they are. The recorder's symbols stand on the same plates. Without an installation the same shape is drawn plainly.
- **States:** at rest; lighter under the pointer; sunk while it is pressed; sunk and pale while it is chosen; dark while it is not available.
- **Words** in the larger capitals where they have room, in the smaller ones where not. Every button is as wide as its words need, or its row gives it what it needs. *Declared:* a car that has no picture of its cargo shows as many letters as it has room for, and the pointer says the rest.
- **The start screen:** the letters stand out on buttons as large as the original's alone (*Play ...*, *Continue*, *Go on from this save*). On smaller ones they could hardly be read, and the capitals stand there.
- **The train's panel** has the original's picture beside the word where it has one and both have room. *Rename*, *New stops* and *All trains* have no such button in the original: there the word stands alone. The original has no words there at all; the owner chose to keep them. The pictures are painted on the plates: ours are what is dark in them.
- **The hint in the bar** goes to smaller letters, and then to a second line, where the buttons leave it too little room.
- Not in this family, for they have the original's own art: the tools, the lists' buttons, the clock's lamps, the arrows of a scrollbar, and the painted buttons of the track and station panels.
- Headings that sort, and the tabs of the ledger and of the industry list, are words as in the original's ledger, not plates.

## How it is held

**2026-12-30, a fault that all of this passed over.** For some hours of that day every sheet of the game had parts of the train window's art in place of its wooden frame, by a constant that was renamed all through a file. The tests measured words and places, and none looked at a picture. Since then the clicking test compares each sheet's frame with the installation's own picture, holds that one sheet stands at a time and that no words are cut anywhere, and `nothing_shows_through_a_sheet` looks through the felt. **It still cannot see that something looks wrong:** whoever changes what is drawn has to look at it.

`tests/window_buttons.rs` clicks through the game at 640 x 480, 800 x 600, 1024 x 768, 1366 x 768, 1707 x 960 and 2560 x 1440, what was clicked least first, with the original's letters and without, and fails where a word has no room on its button or a button lies on another. `tests/launcher.rs` does the same for the start screen with the names of all scenarios.
Every other test of the window that draws it fails on such a word too (`Skin::cramped`). *Known:* without an installation, in a window 640 wide, the second line of some buttons of the start screen ends in dots, and a square button that would have a picture shows as much of its word as it has room for.
That clicking found a crash of the game, too: *All*, for a wire over all track, in a game that has no track yet. It now says that there is none.

To look at them without a screen: the examples `window` (with `wander:<clicks>`) and `start`.
