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

All non-interactive measurements were done on AWS EC2 c5.xlarge instance which has
4 vCPU of Intel(R) Xeon(R) Platinum 8124M CPU @ 3.00GHz, 8 GiB of RAM, and NVMe-based SSD.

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

Benchmarks were done for each supported curve, with threshold value ranging from t=2 to t=100,
with each experiment we increased threshold value at most by 5.

The performance scales linearly:

|        | ed25519 | ed448   |
|--------|---------|---------|
| t=2    | 126.8μs | 815.2μs |
| t=10   | 319.4μs | 1.8ms   |
| t=100  | 2.4ms   | 12.4ms  |
| t=1024 | 23.7ms  | 124.7ms |

![Signing Round Perf max t=10](./results/sign_nist_all_curves_fixed_n10.svg)
![Signing Round Perf max t=100](./results/sign_nist_all_curves_fixed_n100.svg)
![Signing Round Perf max t=1024](./results/sign_nist_all_curves_fixed_n1024.svg)

### Signature Aggregation
Benchmarks were done for each supported curve, with threshold value ranging from t=2 to t=100,
with each experiment we increased threshold value at most by 5.

The performance scales linearly:

|        | ed25519 | ed448   |
|--------|---------|---------|
| t=2    | 248.8μs | 1.8ms   |
| t=10   | 436.1μs | 2.8ms   |
| t=100  | 2.4ms   | 13.6ms  |
| t=1024 | 24.1ms  | 127.5ms |

![Aggregation Perf](./results/aggregate_nist_all_curves_fixed_n10.svg)
![Aggregation Perf](./results/aggregate_nist_all_curves_fixed_n100.svg)
![Aggregation Perf](./results/aggregate_nist_all_curves_fixed_n1024.svg)

## Analysis

Experiments show that computational complexity grows linearly with threshold value.
The curve is smooth, without any "bumps", which suggests that performance can be
easily interpolated with high confidence.

Benchmarks also highlight that performance is bound to choice of curve and its
efficiency. FROST on Ed448 curve is significantly slower than on Ed25519 curve.
