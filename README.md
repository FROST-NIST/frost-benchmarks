# FROST benchmarks

To run the benchmarks, use the provided `run-all.sh` script. This will execute
all benchmarking scripts, and tell you the result file locations when it
finishes. Warning: it may take more than a day to run all measurements.

## Structure

We provide two different benchmarks. The first one ("Non-interactive") measures
only performance, and calls the FROST primitives directly, without simulating a
protocol run and not taking communication into consideration. For details, check
[its documentation](./non-interactive/README.md).

The second one ("Interactive") provides several measurements and does simulate a
protocol run using socket communication. For details, check [its
documentation](./interactive/README.txt).
