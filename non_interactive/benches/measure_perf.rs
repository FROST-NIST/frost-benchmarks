use core::iter;

use frost_benchmarks::{self as frost, Frost};
use rand_core::{CryptoRng, RngCore};

fn round1_commit(c: &mut criterion::Criterion) {
    let mut rng = rand_dev::DevRng::new();
    let commit_rng = rng.fork();
    let keygen_rng = rng;

    let mut g = c.benchmark_group("commit/ed448");
    g.bench_function("nist", |b| {
        let (_, shares) =
            frost::nist::Ed448::generate_shares(&mut keygen_rng.clone(), 2, 3).unwrap();
        let share = &shares[0];
        b.iter(|| {
            let mut rng = commit_rng.clone();
            frost::nist::Ed448::commit(&mut rng, share).unwrap();
        });
    });
    drop(g);

    let mut g = c.benchmark_group("commit/ed25519");
    g.bench_function("nist", |b| {
        let (_, shares) =
            frost::nist::Ed25519::generate_shares(&mut keygen_rng.clone(), 2, 3).unwrap();
        let share = &shares[0];
        b.iter(|| {
            let mut rng = commit_rng.clone();
            frost::nist::Ed25519::commit(&mut rng, share).unwrap();
        });
    });
    drop(g);
}

fn params() -> Vec<(u16, u16)> {
    iter::once(2)
        .chain((5..=120).step_by(5))
        .chain(iter::once(128))
        .chain((150..=1000).step_by(50))
        .chain(iter::once(1024))
        .map(|t| (t, 1024))
        .collect()
}

fn round2_sign(c: &mut criterion::Criterion) {
    let mut rng = rand_dev::DevRng::new();

    let mut msg = [0u8; 100];
    rng.fill_bytes(&mut msg);

    let params = params();

    for &(t, n) in &params {
        let mut g = c.benchmark_group(format!("sign/ed448/t{t}n{n}"));
        round2_sign_inner::<frost::nist::Ed448>(&mut g, &mut rng, "nist", t, n, &msg);
    }
    for &(t, n) in &params {
        let mut g = c.benchmark_group(format!("sign/ed25519/t{t}n{n}"));
        round2_sign_inner::<frost::nist::Ed25519>(&mut g, &mut rng, "nist", t, n, &msg);
    }
}

fn round2_sign_inner<F: Frost>(
    g: &mut criterion::BenchmarkGroup<impl criterion::measurement::Measurement>,
    rng: &mut (impl RngCore + CryptoRng),
    protocol_name: &str,
    t: u16,
    n: u16,
    msg: &[u8],
) {
    let (_, key_shares) = F::generate_shares(rng, t, n).unwrap();
    g.bench_function(protocol_name, |b| {
        b.iter_batched(
            || {
                let signers_indexes = rand::seq::index::sample(rng, n.into(), t.into());
                let signers_identities = signers_indexes
                    .iter()
                    .map(|i| F::get_signer_id(&key_shares[i]))
                    .collect::<Vec<_>>();

                // Round 1 - Commit
                let (nonces, commitments): (Vec<_>, Vec<_>) = signers_indexes
                    .iter()
                    .map(|i| F::commit(rng, &key_shares[i]).unwrap())
                    .unzip();

                (
                    signers_indexes.into_vec()[0],
                    signers_identities,
                    commitments,
                    nonces[0].clone(),
                )
            },
            |(i, signers_identities, commitments, my_nonce)| {
                F::sign(
                    &key_shares[i],
                    &signers_identities,
                    &commitments,
                    my_nonce,
                    &msg,
                )
                .unwrap()
            },
            criterion::BatchSize::SmallInput,
        )
    });
}

fn aggregate(c: &mut criterion::Criterion) {
    let mut rng = rand_dev::DevRng::new();

    let mut msg = [0u8; 100];
    rng.fill_bytes(&mut msg);

    let params = params();

    for &(t, n) in &params {
        let mut g = c.benchmark_group(format!("aggregate/ed448/t{t}n{n}"));
        aggregate_inner::<frost::nist::Ed448>(&mut g, &mut rng, "nist", t, n, &msg, false);
        aggregate_inner::<frost::nist::Ed448>(&mut g, &mut rng, "nist-deviant", t, n, &msg, true);
    }
    for &(t, n) in &params {
        let mut g = c.benchmark_group(format!("aggregate/ed25519/t{t}n{n}"));
        aggregate_inner::<frost::nist::Ed25519>(&mut g, &mut rng, "nist", t, n, &msg, false);
        aggregate_inner::<frost::nist::Ed25519>(&mut g, &mut rng, "nist-deviant", t, n, &msg, true);
    }
}

fn aggregate_inner<F: Frost>(
    g: &mut criterion::BenchmarkGroup<impl criterion::measurement::Measurement>,
    rng: &mut (impl RngCore + CryptoRng),
    protocol_name: &str,
    t: u16,
    n: u16,
    msg: &[u8],
    deviate: bool,
) {
    let (public_key_info, key_shares) = F::generate_shares(rng, t, n).unwrap();
    g.bench_function(protocol_name, |b| {
        b.iter_batched(
            || {
                let signers_indexes = rand::seq::index::sample(rng, n.into(), t.into());
                let signers_identities = signers_indexes
                    .iter()
                    .map(|i| F::get_signer_id(&key_shares[i]))
                    .collect::<Vec<_>>();

                // Round 1 - Commit
                let (nonces, mut commitments): (Vec<_>, Vec<_>) = signers_indexes
                    .iter()
                    .map(|i| F::commit(rng, &key_shares[i]).unwrap())
                    .unzip();

                // Round 2 - Sign
                let mut sig_shares = signers_indexes
                    .iter()
                    .zip(nonces)
                    .map(|(i, my_nonce)| {
                        F::sign(
                            &key_shares[i],
                            &signers_identities,
                            &commitments,
                            my_nonce,
                            msg,
                        )
                        .unwrap()
                    })
                    .collect::<Vec<_>>();

                if deviate {
                    let i = signers_indexes.index(0);
                    let (my_nonce, comm) = F::commit(rng, &key_shares[i]).unwrap();
                    commitments[0] = comm;
                    sig_shares[0] = F::sign(
                        &key_shares[i],
                        &signers_identities,
                        &commitments,
                        my_nonce,
                        msg,
                    ).unwrap();
                }

                (signers_identities, commitments, sig_shares)
            },
            |(signers_identities, commitments, sig_shares)| {
                F::aggregate(
                    &public_key_info,
                    &signers_identities,
                    &commitments,
                    &sig_shares,
                    msg,
                )
            },
            criterion::BatchSize::SmallInput,
        )
    });
}

criterion::criterion_group!(frost_benches, round1_commit, round2_sign, aggregate);
criterion::criterion_main!(frost_benches);
