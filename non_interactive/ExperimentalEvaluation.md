# M4: Non Interactive Benchmarks

## Experimental setting
Non Interactive benchmarks show how much of computational resources is consumed by
each signer participating in FROST protocol running the reference implementation.
It can be seen as performance bottom line: actual performance will also include
network delays which are different per specific transport layer and the way FROST
is used (e.g. one may have all the signers running the whole protocol from nonce
commitment to signature aggregation, while in other setups signers commit nonces
ahead of time, and the final signature is reconstructed at third party which achieves
better performance).

All non-interactive measurements were done on two machines for comparison:
* AWS EC2 c5.xlarge instance which has 4 vCPU of Intel(R) Xeon(R) Platinum 8124M CPU @ 3.00GHz, 8 GiB of RAM, and NVMe-based SSD.
* Apple MacBook Pro with an M1 Pro chip, and 32 GiB of RAM

In Non Interactive benchmarks, we were simulating FROST protocol execution and measuring
performance of each individual round for each supported curve and various values of
threshold (for signing and signature aggregation rounds; nonce commitment round performance
is independent of threshold value). Then, performance was statistically analyzed by
[criterion] benchmarking library which removed outliers from the results and estimated a
mean performance of each round.

[criterion]: https://github.com/bheisler/criterion.rs

Then we aggregated all the data on the graphs so it's visually easier to understand the
results.

## Measured Performance

### Round 1 - Nonce Commitment

Nonce commitment round performance is only affected by choice of curve. In our benchmarks,
it's **819μs** for Ed448, and **70.8μs** for Ed25519 curve.

![Nonce Commitment Perf](./results/commit.svg)

### Round 2 - Signing

Benchmarks were done for each supported curve, with threshold value ranging from t=2 to t=1024:

| t    | hardware  | ed25519           | ed448             |
| ---  | --------  | -------           | -----             |
| 2    | c5.xlarge | 126.8μs ± 1.1μs   | 815.2μs ± 128.5ns |
| 2    | Mac M1    | 82.5μs ± 120.9ns  | 465.8μs ± 1.4μs   |
| 10   | c5.xlarge | 319.4μs ± 2.7μs   | 1.8ms ± 766.7ns   |
| 10   | Mac M1    | 205.5μs ± 289.0ns | 982.2μs ± 1.3μs   |
| 100  | c5.xlarge | 2.4ms ± 1.5μs     | 12.4ms ± 5.6μs    |
| 100  | Mac M1    | 2.0ms ± 25.7μs    | 6.9ms ± 11.2μs    |
| 1024 | c5.xlarge | 23.7ms ± 12.7μs   | 124.7ms ± 49.6μs  |
| 1024 | Mac M1    | 16.8ms ± 94.1μs   | 72.0ms ± 491.2μs  |

![Signing Round Perf max t=10](./results/sign_nist_all_curves_t10.svg)
![Signing Round Perf max t=100](./results/sign_nist_all_curves_t100.svg)
![Signing Round Perf max t=1024](./results/sign_nist_all_curves_t1024.svg)

### Signature Aggregation
Benchmarks were done for each supported curve, with threshold value ranging from t=2 to t=1024:

| t    | hardware  | ed25519           | ed448            |
| ---  | --------  | -------           | -----            |
| 2    | c5.xlarge | 248.8μs ± 629.1ns | 1.8ms ± 571.6ns  |
| 2    | Mac M1    | 166.4μs ± 194.8ns | 1.0ms ± 1.2μs    |
| 10   | c5.xlarge | 436.1μs ± 249.0ns | 2.8ms ± 1.3μs    |
| 10   | Mac M1    | 288.2μs ± 671.7ns | 1.5ms ± 2.2μs    |
| 100  | c5.xlarge | 2.4ms ± 1.6μs     | 13.6ms ± 4.0μs   |
| 100  | Mac M1    | 1.9ms ± 59.2μs    | 7.8ms ± 58.8μs   |
| 1024 | c5.xlarge | 24.1ms ± 13.4μs   | 127.5ms ± 82.7μs |
| 1024 | Mac M1    | 19.9ms ± 244.7μs  | 72.2ms ± 451.0μs |

![Aggregation Perf max t=10](./results/aggregate_nist_all_curves_t10.svg)
![Aggregation Perf max t=100](./results/aggregate_nist_all_curves_t100.svg)
![Aggregation Perf max t=1024](./results/aggregate_nist_all_curves_t1024.svg)

## Analysis

Experiments show that computational complexity grows linearly with threshold value.
The curve is smooth, without any "bumps", which suggests that performance can be
easily interpolated with high confidence.

Benchmarks also highlight that performance is bound to choice of curve and its
efficiency. FROST on Ed448 curve is significantly slower than on Ed25519 curve.
