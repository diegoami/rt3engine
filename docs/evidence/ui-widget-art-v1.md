# How a window's control finds its picture and its help (U1)

Status: read from the owner's installation and compared with the private
gallery, 2026-12-22. Readers: `rt3_kit::win::Widget::images`,
`rt3_kit::imb::ImageBag::{texture_rect, screen_size}`,
`rt3play::skin`. This closes the open question of
[ui-assets-v1.md](ui-assets-v1.md) ("how a widget picks an image *within* a
bag"). No image, crop or string of the original is stored here.

## The chain

```text
Game.win        control 2012, rectangle as fractions of a 4:3 screen,
                bag GameWindow.imb, images 12 and 13, tooltip id 2876
GameWindow.imb  image 12: x y w h in the texture GameWindow, drawn for a
                screen 1600 pixels wide
GameWindow_A.dds, _B, …   the texture and its halvings
RT3.lng         string 2876: a line that names the control, then what it does
```

**Images within a bag.** The kind's own block starts at byte 95, after the
common block. All positions count the bag's images from 0, in file order:

| kind | up, or the one picture | down |
|---|---|---|
| `0x1` push button | `u16` at 95 | `u16` at 97 |
| `0x4` picture | `u16` at 95 | none |
| `0x20` choice | `u32` at 107 | `u32` at 103 |

**How it was checked.** All 976 widgets of these kinds that name a bag, in the
46 layouts, name positions their bag has. The bags' own comments are an
independent witness: 321 of these widgets are buttons or choices whose image
the bag labels *up* or *down* (or *dn*), and in all 321 the two positions
agree with the labels
(`win::tests::the_shipped_widgets_name_images_their_bags_label_up_and_down`).

**Sizes.** A widget whose rectangle has no width and height draws its image at
the image's own size; the others give the size. An image's size is in pixels
of the bag's target screen (1600 × 1200), so at 800 × 600 it is halved, which
is the `_B` file unscaled.

**The scale modifiers.** A `…Scaled` image's four numbers are pixels of the
target screen, not of the texture: divided by `HorizontalScaleModifier` and
`VerticalScaleModifier` they lie in the texture. The bag of the station pane
shows it: its body is 959 wide on the screen, and its modifier's comment
derives 0.94 as `959/1024`, the texture's width.

**Fonts.** `Arial_<size>_<screen width>` bags hold 256 glyphs in character
order. The help strip's lettering is `Arial_26_800` at 800 × 600: same
letterforms, by eye. The pen moves by the glyph's width. The face index in a
text widget's block is not decoded.

## The three hammer buttons against the original

Capture 69 at 800 × 600, its client area starting at (3, 29) of the picture.
Each button's rectangle from `Game.win` is read from the capture and
correlated with each hammer's *up* picture as `rt3play` draws it:

| in the capture at | 2011 track | 2012 station | 2013 train |
|---|---:|---:|---:|
| 2011's place | **0.914** | 0.663 | 0.561 |
| 2012's place | 0.502 | **0.930** | 0.605 |
| 2013's place | 0.432 | 0.497 | **0.918** |

So the place, the picture and the role agree for all three. In that capture
the pointer rests on 2012 and the help strip shows string 2876.

## Observed states, and what is unresolved

- *Up*: captures 69 and 72. *Down* while its panel is open is not what the
  original does: in 72 the station button is up while the station pane is
  open. Whether *Down* is drawn while the mouse is held is inferred from its
  name; no capture holds a press.
- A hovered button is slightly brighter in 69 than in 72. No second image
  exists for it, so it is a tint whose amount is not decoded.
- A chosen picture-kind control (a station size, single track) is lighter
  with a pale edge (71, 72). Its block holds 9 at byte 97, not decoded.
- Rotate and zoom (2043 to 2046, over picture 2042) share the visibility
  word `0x07f9` at byte 5 and are in no play capture, so when the original
  shows them is open.

## Reproduce

```sh
export RT3_HOME=...               # the installation
cargo test -p rt3-kit --lib the_shipped_widgets_name_images
cargo test -p rt3play --test skin_art
# the comparison with the gallery, which wants raw pictures:
python3 tools/artifacts.py pull oracle/ui-reference
convert .cache/oracle/ui-reference/rt3-1.05-2026-12-18/69-go-west-ready.png "$DIR/69-go-west-ready.ppm"
RT3_UI_CAPTURES_PPM="$DIR" cargo test -p rt3play --test skin_art -- --nocapture
```
