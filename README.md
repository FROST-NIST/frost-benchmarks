# FROST benchmarks

We provide two different benchmarks. The first one ("Non-interactive") measures
only performance, and calls the FROST primitives directly, without simulating a
protocol run and not taking communication into consideration. For details, check
[its documentation](./non-interactive/README.md).

The second one ("Interactive") provides several measurements and does simulate a
protocol run using socket communication. For details, check [its
documentation](./interactive/README.txt).
