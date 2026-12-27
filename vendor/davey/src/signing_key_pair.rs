use p256::ecdsa::SigningKey;
use rand::rngs::OsRng;
use zeroize::Zeroize;

#[derive(Clone, PartialEq, Eq)]
pub struct SigningKeyPair {
  pub private: Vec<u8>,
  pub public: Vec<u8>,
}

impl SigningKeyPair {
  pub fn generate() -> Self {
    let signing_key = SigningKey::random(&mut OsRng);
    let mut private = signing_key.to_bytes();

    let key_pair = SigningKeyPair {
      private: private.to_vec(),
      public: signing_key
        .verifying_key()
        .to_encoded_point(false)
        .to_bytes()
        .to_vec(),
    };
    private.as_mut_slice().zeroize();

    key_pair
  }
}

impl Drop for SigningKeyPair {
  fn drop(&mut self) {
    self.private.zeroize();
  }
}
