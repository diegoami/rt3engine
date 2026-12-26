# Vanilla 1.05 experiment performance

Build at `820c0f4f3648bf525cbfb6475eec941d703206f3` on an AMD EPYC 9V74 cloud host with a four-CPU quota and 16 GiB memory limit. The installation was restored and verified through the configured Drive remote. The runs used the vanilla 1.05 data profile, paid construction and seed 7 for fixed-start tests. The host also ran build and validation work. CPU time is the process user and system time combined. Peak RSS is the process high-water mark.

## Fixed starts

The release CLI repeated each configuration three times. Britain finished with gold. Germantown used a ten-year personal-net-worth competition against four default rivals. The median and nearest-rank p95 below are seconds per game. With three observations the p95 is the slowest sample.

| Workload | Mode | Median | p95 | Years/s end to end | CPU seconds for 3 | Peak RSS MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Britain | search | 3.55 | 3.61 | 0.469 | 9.64 | 75.1 |
| Britain | recorded | 10.68 | 10.82 | 0.156 | 24.20 | 110.6 |
| Germantown | search | 24.46 | 30.72 | 0.409 | 56.69 | 125.5 |
| Germantown | recorded | 61.88 | 72.74 | 0.162 | 181.62 | 189.7 |

Recording and search matched the date, orders and final state on both maps. The benchmark total covers loading, strategy, simulation and requested saving and verification. It excludes common process startup and profile resolution. Simulation alone advanced 2.75 years per second in Britain and 0.81 in Germantown in the search trials.

| Workload | Mode | Load median / p95 | Strategy median / p95 | Simulate median / p95 | Save median / p95 | Verify median / p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Britain | search | 0.20 / 0.95 | 2.24 / 2.56 | 0.61 / 0.79 | 0.00 / 0.00 | 0.00 / 0.00 |
| Britain | recorded | 0.19 / 0.79 | 2.43 / 2.49 | 0.71 / 0.81 | 4.72 / 4.96 | 2.45 / 2.54 |
| Germantown | search | 0.57 / 3.12 | 11.89 / 13.95 | 12.35 / 13.55 | 0.00 / 0.00 | 0.00 / 0.00 |
| Germantown | recorded | 0.45 / 3.20 | 9.68 / 10.56 | 9.64 / 11.12 | 26.57 / 28.58 | 15.49 / 19.19 |

## Parallel scaling

All batches played the same eight Britain starts (seeds 7–14). Each worker count used an empty output directory. The wall time includes common profile resolution and publication. A 24-hour figure projects this sustained batch pace for the same workload. It is an estimate based on this measurement. Eight workers oversubscribed the four-CPU allocation.

| Workers | Wall seconds | CPU seconds | Peak RSS MiB | Games/hour | Speedup | Estimated games in 24 h |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 27.52 | 27.66 | 84.8 | 1046.5 | 1.00× | 25,117 |
| 2 | 17.67 | 31.18 | 130.5 | 1629.7 | 1.56× | 39,112 |
| 4 | 13.24 | 29.78 | 223.2 | 2174.4 | 2.08× | 52,186 |
| 8 | 19.26 | 30.98 | 383.2 | 1495.4 | 1.43× | 35,889 |

All eight final state digests matched at every worker count. Use the fixed-start table for complete-game latency and the parallel table for capacity on this short workload. Campaign performance also depends on map size, deadline and fleet activity.

## Whole-game Chicago measurements

Each row is one complete, verified recording under the concurrent campaign and test workload. The starts used the seeds and rules shown in their walkthroughs. They describe the cost of recording long wins under load. CPU seconds combine user and system time.

| Workload | Source | Wall seconds | CPU seconds | Peak RSS MiB | Years/s end to end | Simulation years/s | Strategy seconds | Save seconds | Verify seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Chicago prewar, seed 14 | `820c0f4f` | 365.96 | 114.83 | 210.7 | 0.033 | 0.291 | 119.32 | 119.96 | 70.07 |
| Chicago Normal, seed 8 | `9dfe9d79` | 1725.65 | 363.27 | 211.0 | 0.009 | 0.205 | 1293.24 | 191.49 | 140.46 |
| Chicago Normal with rivals 7, seed 8 | `5cad4ef1` | 1435.17 | 360.86 | 212.0 | 0.011 | 0.214 | 1074.68 | 167.51 | 99.09 |

Both Normal recordings advanced 16.08 game years and applied 989 orders. The prewar recording advanced 12.08 years and applied 912 orders. The smaller repeated benchmarks and four-worker scaling above provide the throughput estimates. [Chicago Normal walkthrough](walkthroughs/chicago-normal-gold.md) [Chicago prewar walkthrough](walkthroughs/chicago-prewar-gold.md)

## Reproduce

```sh
RT3_EXPERIMENT_COMMIT="$(git rev-parse HEAD)" cargo build --locked --release -p rt3ctl
ctl=target/release/rt3ctl
"$ctl" experiment bench --scenario Britain --seed 7 --controller objective --repeat 3
"$ctl" experiment bench --scenario Germantown --seed 7 --controller objective --ordinary-years 10 --repeat 3
"$ctl" experiment batch --scenario Britain --seed 7,8,9,10,11,12,13,14 \
  --controller objective --workers 4 --output .cache/experiments/scale-four
```

Add `--record --output DIR` to either benchmark for the recorded workload. Use separate empty directories for the scaling runs. See the [experiment guide](experiments.md) for recording and resume.
