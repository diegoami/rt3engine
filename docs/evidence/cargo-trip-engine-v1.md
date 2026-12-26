# Bath to Gloucester in the engine and original

For [#440](https://github.com/diegoami/rt3engine/issues/440). The original trip,
quiet control and minute observations are in [cargo-trip-v1.md](cargo-trip-v1.md).

## Declared before the runs

Import the original `a-built.gms` and `b-built.gms` at the minute before buying the train.
Import `control-built.gms` the same way and leave it without a train. The three saves already
have the 33 pieces and two stations. Use seed 7. Buy a Planet and assign Bath and Gloucester
at tick zero, with the original's eight available car slots. Let the route continue past
delivery and the 1 March settlement. Sample every engine tick with no further orders.

| Check | What would refute agreement |
| --- | --- |
| Starting clock, stock and prices | A different saved minute or station cell, or a difference in the original's nine-cell stocks and prices outside 0.0001 load or $16 |
| Choice and loading | A different cargo or number of loads. At the paused purchase, the origin's nine cells must lose the car's load to within 0.0001 |
| Transit and delivery | A departure or arrival outside the original's observed range plus one engine tick. Compare kept value each day on the same part of the trip |
| Accounting | Freight revenue, loads, cash after other ledger lines, and the receiving cell disagree over the delivery tick. Use $0.02 and 0.0001 load for receipts and allow the original's 0.1-load cell tolerance |
| Quiet control | Any train, load carried, or freight revenue. Its cells are allowed to change through trade and production |

The engine advances by 1,344 game minutes per tick. Its Easy factor of 1.37 is already known to
differ from the original's Normal factor of 1.13. Compare observed dollars and report the factor's
contribution separately. The comparison will also report the loading and unloading intervals and
the ledgers across the two month boundaries, including fuel and upkeep. Missing in-transit or
sub-tick state is reported where it affects a conclusion. No gameplay or checkpoint rule changes
belong to this comparison.
