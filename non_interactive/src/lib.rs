pub mod nist;

pub trait Frost {
    type KeyShare;
    type SignerId;
    type PublicKey;
    type PublicKeyInfo;

    type Commitment;
    type Nonce: Clone;

    type SigShare;
    type Signature;

    type Error: core::fmt::Debug;

    /// Generates a set of `t`-out-of-`n` key shares via trusted dealer
    ///
    /// Outputs exactly `n` shares
    fn generate_shares(
        rng: &mut (impl rand_core::RngCore + rand_core::CryptoRng),
        t: u16,
        n: u16,
    ) -> Result<(Self::PublicKeyInfo, Vec<Self::KeyShare>), Self::Error>;
    fn get_signer_id(key_share: &Self::KeyShare) -> Self::SignerId;
    fn get_public_key(public_key_info: &Self::PublicKeyInfo) -> Self::PublicKey;

    fn commit(
        rng: &mut (impl rand_core::RngCore + rand_core::CryptoRng),
        key_share: &Self::KeyShare,
    ) -> Result<(Self::Nonce, Self::Commitment), Self::Error>;
    fn sign(
        key_share: &Self::KeyShare,
        participants: &[Self::SignerId],
        commitments: &[Self::Commitment],
        own_nonce: Self::Nonce,
        msg: &[u8],
    ) -> Result<Self::SigShare, Self::Error>;
    fn aggregate(
        public_key_info: &Self::PublicKeyInfo,
        participants: &[Self::SignerId],
        commitments: &[Self::Commitment],
        sig_shares: &[Self::SigShare],
        msg: &[u8],
    ) -> Result<Self::Signature, Self::Error>;

    fn verify(
        public_key: &Self::PublicKey,
        signature: &Self::Signature,
        msg: &[u8],
    ) -> Result<(), Self::Error>;
}
