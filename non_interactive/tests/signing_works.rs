#[generic_tests::define(attrs(test_case::case))]
mod generic {
    use frost_benchmarks::{self as frost, Frost};

    use rand::{Rng, RngCore};

    #[test_case::case(2, 3; "t2n3")]
    #[test_case::case(3, 3; "t3n3")]
    #[test_case::case(3, 5; "t3n5")]
    #[test_case::case(5, 5; "t5n5")]
    fn sign<F: Frost>(t: u16, n: u16) {
        let mut rng = rand_dev::DevRng::new();

        let (public_key_info, key_shares) = F::generate_shares(&mut rng, t, n).unwrap();
        let public_key = F::get_public_key(&public_key_info);

        // Choose `t` random signers
        let signers_indexes = rand::seq::index::sample(&mut rng, n.into(), t.into());
        let signers_identities = signers_indexes
            .iter()
            .map(|i| F::get_signer_id(&key_shares[i]))
            .collect::<Vec<_>>();

        // Round 1 - Commit Nonces
        let (nonces, commitments): (Vec<_>, Vec<_>) = signers_indexes
            .iter()
            .map(|i| F::commit(&mut rng, &key_shares[i]).unwrap())
            .unzip();

        // Round 2 - Sign
        let msg_len = rng.gen_range(20..=100);
        let mut msg = vec![0u8; msg_len];
        rng.fill_bytes(&mut msg);
        let msg = &msg;

        let sig_shares = signers_indexes
            .iter()
            .zip(nonces)
            .map(|(i, nonce)| {
                F::sign(
                    &key_shares[i],
                    &signers_identities,
                    &commitments,
                    nonce,
                    msg,
                )
            })
            .collect::<Result<Vec<_>, _>>()
            .unwrap();

        let sig = F::aggregate(
            &public_key_info,
            &signers_identities,
            &commitments,
            &sig_shares,
            msg,
        )
        .unwrap();

        F::verify(&public_key, &sig, msg).unwrap();
    }

    #[instantiate_tests(<frost::nist::Ed448>)]
    mod nist_ed448 {}
    #[instantiate_tests(<frost::nist::Ed25519>)]
    mod nist_ed25519 {}
}
