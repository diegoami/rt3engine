# How the 41 scenarios start with costs (v1)

2026-12-30, #750. [scenario-starts-v1.tsv](scenario-starts-v1.tsv) has a line for each scenario of the start screen, begun there with costs at the level that is offered: the date, the company's cash in dollars, the level, what is to be done, the medals, and the year in which it is lost. `every_scenario_starts_with_costs_as_the_table_has_it_and_no_briefing_is_cut` (`crates/rt3play/tests/other_scenarios.rs`) begins all 41 and holds them against it. It skips itself without `RT3_HOME`.

The table is the program's own answer:

    RT3_STARTS_TABLE=<file> cargo test --release -p rt3play --test other_scenarios every_scenario_starts

It was looked through by hand. **`compared` is *yes* for eight maps** of which we have saves of the original's first day (39 saves): their date, cash and level are the same there, and so are the player's own purse, worth, shares and their price, which the table does not have. The goals were compared with nothing but the events of the maps.

**To know when reading it:**

- *Go West!* has no level, and its own fares: it keeps the rules of v0.11.0.
- *Eastern Canada*, *Rhodes Unfinished*, *Poland*, *Japan Trembles*, *Greenland Growing* and *War Effort* begin with a railway that stands or with money of their own, so their sums are not round.
- *Germany*, *Mexico* and *Southern Pacific* are lost by the year and something else, and *Alternate USA* by a year that never comes: no year is told.
- **The goal of *Alternate USA* is told too shortly.** Its loads count for each year anew and raise the company's standing with nine countries by a point; gold is for ten points in all of them. The two amounts of milk to Arizona, and of livestock to Pacifica, are the usual one and one that counts from 1937 to 1944 alone. **Open.**
