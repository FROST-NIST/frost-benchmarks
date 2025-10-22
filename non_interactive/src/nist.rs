pub type Ed448 = ZcashFrost<nist_frost_ed448::Ed448Shake256>;
pub type Ed25519 = ZcashFrost<nist_frost_ed25519::Ed25519Sha512>;

pub struct ZcashFrost<C: nist_frost::Ciphersuite>(core::marker::PhantomData<C>);

impl<C: nist_frost::Ciphersuite> super::Frost for ZcashFrost<C> {
    type KeyShare = nist_frost::keys::KeyPackage<C>;
    type SignerId = nist_frost::Identifier<C>;
    type PublicKey = nist_frost::VerifyingKey<C>;
    type PublicKeyInfo = nist_frost::keys::PublicKeyPackage<C>;

    type Commitment = nist_frost::round1::SigningCommitments<C>;
    type Nonce = nist_frost::round1::SigningNonces<C>;

    type SigShare = nist_frost::round2::SignatureShare<C>;
    type Signature = nist_frost::Signature<C>;

    type Error = ZcashError<C>;

    fn generate_shares(
        rng: &mut (impl rand_core::RngCore + rand_core::CryptoRng),
        t: u16,
        n: u16,
    ) -> Result<(Self::PublicKeyInfo, Vec<Self::KeyShare>), Self::Error> {
        let (shares, public_package) = nist_frost::keys::generate_with_dealer(
            n,
            t,
            nist_frost::keys::IdentifierList::Default,
            rng,
        )?;
        let shares = shares
            .into_iter()
            .map(|(signer_id, secret_share)| {
                Ok(nist_frost::keys::KeyPackage::new(
                    signer_id,
                    *secret_share.signing_share(),
                    *public_package
                        .verifying_shares()
                        .get(&signer_id)
                        .ok_or(ZcashError::SignerVerifyingShareNotInList)?,
                    *public_package.verifying_key(),
                    t,
                ))
            })
            .collect::<Result<_, ZcashError<C>>>()?;
        Ok((public_package, shares))
    }

    fn get_signer_id(key_share: &Self::KeyShare) -> Self::SignerId {
        *key_share.identifier()
    }
    fn get_public_key(public_key_info: &Self::PublicKeyInfo) -> Self::PublicKey {
        *public_key_info.verifying_key()
    }

    fn commit(
        rng: &mut (impl rand_core::RngCore + rand_core::CryptoRng),
        key_share: &Self::KeyShare,
    ) -> Result<(Self::Nonce, Self::Commitment), Self::Error> {
        Ok(nist_frost::round1::commit(key_share.signing_share(), rng))
    }

    fn sign(
        key_share: &Self::KeyShare,
        participants: &[Self::SignerId],
        commitments: &[Self::Commitment],
        own_nonce: Self::Nonce,
        msg: &[u8],
    ) -> Result<Self::SigShare, Self::Error> {
        let commitments = participants
            .iter()
            .zip(commitments)
            .map(|(signer_id, commitment)| (*signer_id, *commitment))
            .collect();
        let signing_package = nist_frost::SigningPackage::new(commitments, msg);
        let sig_share = nist_frost::round2::sign(&signing_package, &own_nonce, &key_share)?;
        Ok(sig_share)
    }

    fn aggregate(
        public_key_info: &Self::PublicKeyInfo,
        participants: &[Self::SignerId],
        commitments: &[Self::Commitment],
        sig_shares: &[Self::SigShare],
        msg: &[u8],
    ) -> Result<Self::Signature, Self::Error> {
        let commitments = participants
            .iter()
            .zip(commitments)
            .map(|(signer_id, commitment)| (*signer_id, *commitment))
            .collect();
        let signing_package = nist_frost::SigningPackage::new(commitments, msg);

        let sig_shares = participants
            .iter()
            .copied()
            .zip(sig_shares.iter().copied())
            .collect();

        let sig_share = nist_frost::aggregate_custom(&signing_package, &sig_shares, public_key_info, nist_frost::CheaterDetection::AllCheaters)?;
        Ok(sig_share)
    }

    fn verify(
        public_key: &Self::PublicKey,
        signature: &Self::Signature,
        msg: &[u8],
    ) -> Result<(), Self::Error> {
        public_key.verify(msg, signature)?;
        Ok(())
    }
}

#[derive(Debug)]
pub enum ZcashError<C: nist_frost::Ciphersuite> {
    Error(nist_frost::Error<C>),
    SignerVerifyingShareNotInList,
}

impl<C: nist_frost::Ciphersuite> From<nist_frost::Error<C>> for ZcashError<C> {
    fn from(err: nist_frost::Error<C>) -> Self {
        ZcashError::Error(err)
    }
}
