# M4: Interactive benchmarks

## Experimental setting

Interactive benchmarks measure computational resources consumed by multiple
parties when running the FROST protocol reference implementation. The parties
are: `t` parties which carry out the protocol, and the coordinator which sends
control messages to each party and relays the messages between them. All
parties connect to the coordinator and exchange messages in a simple JSON-based
protocol implemnted over a TCP connection.
Interactive benchmark results are presented in sections `Perf1`, `Perf3`, and
`Perf4`.

Non Interactive benchmarks show how much of computational resources is consumed by
each signer participating in FROST protocol running the reference implementation.
It can be seen as performance bottom line: actual performance will also include
network delays which are different per specific transport layer and the way FROST
is used (e.g. one may have all the signers running the whole protocol from nonce
commitment to signature aggregation, while in other setups signers commit nonces
ahead of time, and the final signature is reconstructed at third party which achieves
better performance).
Non-interactive benchmark results are presented in section `Perf2`.

All measurements were done on two machines for comparison:
* AWS EC2 c5.xlarge instance which has 4 vCPU of Intel(R) Xeon(R) Platinum 8124M CPU @ 3.00GHz, 8 GiB of RAM, and NVMe-based SSD.
* Apple MacBook Pro with an M1 Pro chip, and 32 GiB of RAM

In interactive benchmarks, all parties are ran on a single machine, and
networking time is simulated. That is, either the coordinator or each party
adds a fixed delay before sending its message to simulate the time in flight
for the message. In each benchmark only one side of the conversation adds
network delay; this way, this delay can be considered a "ping", or a delay of
the round trip - a delay of the packet in flight is thus `ping / 2`.

In Non Interactive benchmarks, we were simulating FROST protocol execution and measuring
performance of each individual round for each supported curve and various values of
threshold (for signing and signature aggregation rounds; nonce commitment round performance
is independent of threshold value). Then, performance was statistically analyzed by
[criterion] benchmarking library which removed outliers from the results and estimated a
mean performance of each round.

[criterion]: https://bheisler.github.io/criterion.rs/book/criterion_rs.html

All interactive measurements are parameterized by `t` - amount of parties
participating in signing.
Non interactive benchmarks are parameterized by `t` for signing and signature aggregation rounds, and by curve for everything. The curve choice is between Ed25519 and Ed448.
Some interactive protocols are parameterized by ping - simulated network delay
added before sending a message.

## Measurements

### Perf1. Memory complexity

We measure maximum memory allocated by each party during the protocol. This
measurement is averaged out over each party over 5 runs.

![Memory complexity on mac](./interactive/max-memory-mac.svg)
![Memory complexity on ec2](./interactive/max-memory-ec2.svg)

### Perf2. Processing time

#### Round 1 - Nonce Commitment

Nonce commitment round performance is only affected by choice of curve. In our benchmarks,
it's **819μs** for Ed448, and **70.8μs** for Ed25519 curve.

![Nonce Commitment Perf](./non_interactive/results/commit.svg)

#### Round 2 - Signing

Benchmarks were done for each supported curve, with threshold value ranging from t=2 to t=1024:

The performance scales linearly:
* For Ed448 curve, from **864.3μs** for t=2, to **13.1ms** for t=100
* For Ed25519 curve, from **198.8μs** for t=2, to **2.4ms** for t=100

<table>
  <thead><tr><th>t</th><th>hardware</th><th>ed25519</th><th>ed448</th></tr></thead>
  <tbody>
    <tr><td rowspan=2>2</td><td>c5.xlarge</td><td>126.8μs ± 1.1μs</td><td>815.2μs ± 128.5ns</td></tr>
    <tr><td>Mac M1</td><td>82.5μs ± 120.9ns</td><td>465.8μs ± 1.4μs</td></tr>
    <tr><td rowspan=2>10</td><td>c5.xlarge</td><td>319.4μs ± 2.7μs</td><td>1.8ms ± 766.7ns</td></tr>
    <tr><td>Mac M1</td><td>205.5μs ± 289.0ns</td><td>982.2μs ± 1.3μs</td></tr>
    <tr><td rowspan=2>100</td><td>c5.xlarge</td><td>2.4ms ± 1.5μs</td><td>12.4ms ± 5.6μs</td></tr>
    <tr><td>Mac M1</td><td>2.0ms ± 25.7μs</td><td>6.9ms ± 11.2μs</td></tr>
    <tr><td rowspan=2>1024</td><td>c5.xlarge</td><td>23.7ms ± 12.7μs</td><td>124.7ms ± 49.6μs</td></tr>
    <tr><td>Mac M1</td><td>16.8ms ± 94.1μs</td><td>72.0ms ± 491.2μs</td></tr>
  </tbody>
</table>

![Signing Round Perf max t=10](./non_interactive/results/sign_nist_all_curves_t10.svg)
![Signing Round Perf max t=100](./non_interactive/results/sign_nist_all_curves_t100.svg)
![Signing Round Perf max t=1024](./non_interactive/results/sign_nist_all_curves_t1024.svg)

#### Signature Aggregation
Benchmarks were done for each supported curve, with threshold value ranging from t=2 to t=1024:

The performance scales linearly:
* For Ed448 curve, from **1.9ms** for t=2, to **14.3ms** for t=100
* For Ed25519 curve, from **222μs** for t=2, to **2.5ms** for t=100

<table>
  <thead><tr><th>t</th><th>hardware</th><th>ed25519</th><th>ed448</th></tr></thead>
  <tbody>
    <tr><td rowspan=2>2</td><td>c5.xlarge</td><td>248.8μs ± 629.1ns</td><td>1.8ms ± 571.6ns</td></tr>
    <tr><td>Mac M1</td><td>166.4μs ± 194.8ns</td><td>1.0ms ± 1.2μs</td></tr>
    <tr><td rowspan=2>10</td><td>c5.xlarge</td><td>436.1μs ± 249.0ns</td><td>2.8ms ± 1.3μs</td></tr>
    <tr><td>Mac M1</td><td>288.2μs ± 671.7ns</td><td>1.5ms ± 2.2μs</td></tr>
    <tr><td rowspan=2>100</td><td>c5.xlarge</td><td>2.4ms ± 1.6μs</td><td>13.6ms ± 4.0μs</td></tr>
    <tr><td>Mac M1</td><td>1.9ms ± 59.2μs</td><td>7.8ms ± 58.8μs</td></tr>
    <tr><td rowspan=2>1024</td><td>c5.xlarge</td><td>24.1ms ± 13.4μs</td><td>127.5ms ± 82.7μs</td></tr>
    <tr><td>Mac M1</td><td>19.9ms ± 244.7μs</td><td>72.2ms ± 451.0μs</td></tr>
  </tbody>
</table>

![Aggregation Perf max t=10](./non_interactive/results/aggregate_nist_all_curves_t10.svg)
![Aggregation Perf max t=100](./non_interactive/results/aggregate_nist_all_curves_t100.svg)
![Aggregation Perf max t=1024](./non_interactive/results/aggregate_nist_all_curves_t1024.svg)

### Perf3. Communication complexity

Each party measures the amount of bytes it sent during the protocol, and the
amount of bytes it received. This measurement is summed over each party and
averaged over 5 runs.

![Communication complexity on mac](./interactive/network-size-mac.svg)
![Communication complexity on ec2](./interactive/network-size-ec2.svg)

### Perf4. Networking time

This was measured in two different ways: add simulated network delay to the
coordinator and measure the time to complete the protocol on each party, or add
simulated network delay to the parties and measure the time to complete the
protocol on the coordinator. In each case, the measurements were averaged out
over five runs, and with multiple parties measuring, they were averaged over
each party. The results measured by the parties suffered from having too much
noise at higher __n__ values, but are included here for completeness.

![Networking time](./interactive/party-measurements-mac.svg)
![Networking time](./interactive/party-measurements-ec2.svg)
![Networking time](./interactive/coordinator-measurements-mac.svg)
![Networking time](./interactive/coordinator-measurements-ec2.svg)

### Perf5. Round complexity

Round complexity is fixed.

## Analysis

Experiments measuring memory usage show the patterns of an underlying system
allocating memory at powers of two. However beyond that we can note that memory
usage grows linearly.

Communication complexity measurements show that data size sent is constant,
which is expected since each party only broadcasts a message of fixed length.
It is then expected that the traffic each party receives is linear in the
amount of parties participating, each one receives a fixed-size message from
every party.

Computational complexity grows linearly with threshold value.
The curve is smooth, without any "bumps", which suggests that performance can be
easily interpolated with high confidence.

Networking time measurements show them to be linear, which is expected from a
protocol with fixed-round structure. They also show that the networking time
dominates computation time for small amount of parties, and for a large amount
of parties, we start noticing the effect of all the parties running on one
machine: as they start to compete for processor time, we start observing
impredictable performance of rounds, which dominates simulated network time.

Benchmarks also highlight that performance is bound to choice of curve and its
efficiency. FROST on Ed448 curve is significantly slower than on Ed25519 curve.
