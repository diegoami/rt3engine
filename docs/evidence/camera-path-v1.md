# The path of the original's camera

Date: 2026-12-27. Issue #677. Code: `crates/raster3d/src/lens.rs`, `SessionHost::zoom_through_lens`.

## Measured

RT3 1.05 under Wine, 1024 x 768, a saved game of China with the view on Qingdao. After each step of the wheel the eye and its
direction were read from the program's own view matrix, once it stood still. A right drag was measured the same way.

- **The camera has one slider.** It turns about a point on the ground, and how far down it looks follows from how far off it is. The wheel moves
  it along that path. A right drag up or down moves it along the same path: it does not tilt it by itself. A right drag of 200 pixels across
  turned it 47.6 degrees.
- The ground point is worked out from pairs of places: 88.6 units high, and the same within 25 units from the lowest to the highest place.
- It stops 36 units from the point, 30 units over the ground, and 33,700 units from it. From end to end there are 14 steps of the wheel.
- The wheel's place on the screen did not matter: the point in the middle stayed.
- The angle of view is the same everywhere.

| eye over the sea | down, degrees | from the point, units |
| ---: | ---: | ---: |
| 119.1 | 5.7 | 36 |
| 134.4 | 19.1 | 140 |
| 301.2 | 27.4 | 462 |
| 653.7 | 34.5 | 998 |
| 1,811.6 | 45.3 | 2,424 |
| 4,076.8 | 56.1 | 4,805 |
| 12,124.1 | 76.0 | 12,400 |
| 33,618.9 | 84.3 | 33,700 |

Not measured: the *free* camera that *Scroll Lock* switches to, another map, and steps while the first is still moving.

## In rt3play, on the graphics card

The distance, the tilt and the two ends are the original's, between the measured places in even steps of the distance's logarithm.
`the_camera_goes_the_way_of_the_originals` holds the eight places to 0.7 degrees and 3 % of the height.

Declared, and other than the original:

- A step of the wheel is 1.4 times the distance; the original's are 1.33 to 1.7 times. There are 21 steps from end to end at 800 x 600.
- The wheel keeps the ground **under the pointer** in its place, as our other views do. Over the sky or the far country it keeps the middle.
- *R*, *F* and a right drag up or down still tilt the camera, by as much as their presets differ from the usual one. The usual one is the original's path.

The view that the processor draws has its own zooms and tilts as before.
