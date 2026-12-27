# What the original's own windows tell a player (v1)

2026-12-27. Asked for because the scripted player reads who wants to go where and with what fare, and the minutes and the fuel of every locomotive over lines that are not laid. Whether that is fair depends on what a person sees in the original.

**Looked at in the running original 1.05,** in games held in January and May of 1877 (*Crossing the Alps*, without a station, with one alone, and with a line and a train) and of March 1993 (*Poland*, whose company has six stations and three trains), and read in its language file and manual. The pictures are private. Claim level: seen, unless *read* is said.

## Passengers and mail

| Where | What it tells |
|---|---|
| **A station as a preview,** before it is placed | Its reach on the ground, the buildings in it, whether it connects the town, its cost. **Nothing of passengers, mail or goods** |
| **The list of stations** | One sum of goods and one of express for each |
| **A station's sheet** | Each cargo's loads, and for goods the price. For passengers and mail the loads alone. **They are those that can travel by the railway as it stands.** The station alone at Milan said 0.0 while some 25 groups waited in its reach |
| **The pointer on passengers or mail there** | Two lists, those who come and those who go: **the other stations by name, the mean profit of a load to each, and how many loads would go there.** At Warsaw four stations for passengers, $8,000 to $12,000 a load and 0.8 loads each; two for mail. No town, no building, nobody who has no station to go to. At a station without a line both lists are empty |
| **The pointer on goods there** | The stations of the company where it is dearer or cheaper, each with its price, the difference and what lies there |
| **The overview of a cargo** | On the map, what can be delivered. In words two sums for the whole map: in *Poland* 8 loads of passengers can be delivered with the stations and track there are, and **475 more are not shown, for want of a way to where they want to go** |

So a person learns that people want to travel, and how many over the whole map, but **not where to, until a railway joins both places.** The tutorial says as much: each has a goal of its own, and more of them travel the larger the network is (*read*).

## Goods

**All of it is told before any line stands,** at every place of the map.

| Where | What it tells |
|---|---|
| **The map of a cargo,** from the first day and without a company's line | The price by colour, red, yellow and green, boxes where loads lie, a red triangle over a building that makes it and a green one over a building that wants it ([cargo-map-v1.md](cargo-map-v1.md)). **And in numbers under the pointer, at any place: the price there and how much lies there,** for instance meat at Milan $276,000 and 0.7 loads |
| **A station's sheet, without a line** | Every cargo: the loads in reach and the price of one, of what is offered and of what is not. There is no list of what is wanted: the price says it |
| **The pointer on a cargo there** | The company's other stations with their price. With one station, none |
| **A station as a preview** | Nothing of goods; but the map of a cargo can be looked at first |
| **The same map for passengers and mail** | "0.0", with the remark that the pay hangs on the way and the speed, until a railway joins two places |

## A locomotive, a line and a train

| Where | What it tells |
|---|---|
| **Buying or replacing a locomotive** | In numbers: the price, the yearly upkeep, and **the top speed for 1 to 8 cars on grades of 0, 2, 4 and 6 %**, for freight, express or both. In words of a scale: fuel economy, acceleration, reliability, looks |
| **The route there** | The stops by name and on a small map. **No length, no time, no fuel, no earnings to be expected** |
| **The choice of cars** | The names of the cargoes, bright where something waits. No numbers |
| **A train's sheet, once it runs** | Revenue, upkeep, fuel and profit of this year and since it was bought; its age; gauges of oil, water and sand. The speed now, and what each car is worth if delivered (*read*). **Nothing per trip and no travel time** |
| **The track grade view** | The grade of each piece of track that is laid |

A person can work out a time for themselves, from the speeds in that table and the grades of the laid track. The game gives neither the time nor the fuel of a trip, before or after.

## What is told of the rules (*read*, in the language file and the manual)

| Question | What is told |
|---|---|
| How long do passengers and mail wait? | That they disappear in time, and that a post office doubles it for mail. **No number of weeks** |
| How fast do goods spoil? | That what is paid hangs on the distance and the speed, and that express wants it fast. **No rate, for no cargo** |
| How does upkeep grow with age? | That it grows, and that it is threefold without oil. **No rate** |
| What does fuel hang on? | On the locomotive's economy, the way and the weight, multiplied. **No figure** |
| Track and stations | 5 % of what they cost a year. A number |
| An industry | Its revenue, material, labour and profit of the last three years, its loads, the year it was built and its price: all in numbers, on a click, whoever has it |
