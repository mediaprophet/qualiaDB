use bip32::{DerivationPath as Bip32Path, XPrv, XPub};
use bs58;
use ripemd::Ripemd160;
use sha2::Sha256;
use sha3::Keccak256;
use std::str::FromStr;

#[derive(Debug, Clone)]
pub struct DerivationPath(pub String);

#[derive(Debug, Clone)]
pub struct AddressPayload {
    pub network: String,
    pub address: String,
    pub path: String,
    pub pubkey_hash: String,
}

pub struct HdWallet {
    master_key: XPrv,
}

impl HdWallet {
    /// Constructs from seed.
    pub fn from_seed(seed_bytes: &[u8]) -> Result<Self, String> {
        let master_key = XPrv::new(seed_bytes).map_err(|e| e.to_string())?;
        Ok(Self { master_key })
    }

    /// Derives an address.
    pub fn derive_address(&self, network: &str, path: &str) -> Result<AddressPayload, String> {
        let derivation_path = Bip32Path::from_str(path).map_err(|e| e.to_string())?;
        let mut child_xprv = self.master_key.clone();
        for child in derivation_path.iter() {
            child_xprv = child_xprv.derive_child(child).map_err(|e| e.to_string())?;
        }
        let public_key = child_xprv.public_key();

        let address = match network {
            "BTC" => Self::derive_btc_address(&public_key),
            "XEC" => Self::derive_xec_address(&public_key),
            "ETH" => Self::derive_eth_address(&public_key),
            // Nym: never emit fabricated n1… locators (Planned until real bind).
            "NYM" => {
                return Err(
                    "Nym locator not derived — Planned until claim+bind (no fabricated n1…)".into(),
                );
            }
            _ => return Err(format!("Unsupported network: {}", network)),
        };

        let pubkey_bytes = public_key.to_bytes();
        let sha256_hash = <Sha256 as sha2::Digest>::digest(&pubkey_bytes);
        let ripemd160_hash = <Ripemd160 as ripemd::Digest>::digest(&sha256_hash);
        let pubkey_hash = hex::encode(&ripemd160_hash);

        Ok(AddressPayload {
            network: network.to_string(),
            address,
            path: path.to_string(),
            pubkey_hash,
        })
    }

    fn derive_btc_address(pubkey: &XPub) -> String {
        let pubkey_bytes = pubkey.to_bytes();
        let sha256_hash = <Sha256 as sha2::Digest>::digest(&pubkey_bytes);
        let ripemd160_hash = <Ripemd160 as ripemd::Digest>::digest(&sha256_hash);

        let mut payload = vec![0x00]; // Mainnet pubkey hash version byte
        payload.extend_from_slice(&ripemd160_hash);

        let checksum_hash1 = <Sha256 as sha2::Digest>::digest(&payload);
        let checksum_hash2 = <Sha256 as sha2::Digest>::digest(&checksum_hash1);

        payload.extend_from_slice(&checksum_hash2[0..4]);

        bs58::encode(payload).into_string()
    }

    fn derive_xec_address(pubkey: &XPub) -> String {
        // We will output a base58 legacy address format with an ecash prefix
        let btc_addr = Self::derive_btc_address(pubkey);
        format!("ecash:{}", btc_addr)
    }

    fn derive_eth_address(pubkey: &XPub) -> String {
        let pk = pubkey.public_key();
        let uncompressed = pk.to_encoded_point(false);
        let pub_bytes = &uncompressed.as_bytes()[1..];

        let keccak_hash = <Keccak256 as sha3::Digest>::digest(pub_bytes);
        let addr_bytes = &keccak_hash[12..];

        format!("0x{}", hex::encode(addr_bytes))
    }

    /// Derive a fresh single-use receive (`change = 0`) or change (`change = 1`) address at `index`
    /// under BIP44 (`BTC` coin `0`, `ETH` coin `60`, `XEC` coin `899`), keeping raw `secp256k1`
    /// public keys hidden behind `HASH160` / `Keccak256` until first outbound spend.
    pub fn derive_non_reused_address(
        &self,
        network: &str,
        account: u32,
        is_change: bool,
        index: u32,
    ) -> Result<AddressPayload, String> {
        let coin_type = match network {
            "BTC" => 0,
            "ETH" => 60,
            "XEC" => 899,
            _ => return Err(format!("Unsupported network for BIP44 rotation: {network}")),
        };
        let chain = if is_change { 1 } else { 0 };
        let path = format!("m/44'/{coin_type}'/{account}'/{chain}/{index}");
        self.derive_address(network, &path)
    }
}

/// Quantum-defensive HD address allocator enforcing strict zero address reuse on `BTC`/`XEC`/`ETH`
/// so a `secp256k1` public key is never exposed on-chain prior to spending from that UTXO/account.
pub struct NonReusingHdSession {
    wallet: HdWallet,
    next_receive_idx: std::collections::HashMap<String, u32>,
    next_change_idx: std::collections::HashMap<String, u32>,
    retired_addresses: std::collections::HashSet<String>,
}

impl NonReusingHdSession {
    pub fn new(wallet: HdWallet) -> Self {
        Self {
            wallet,
            next_receive_idx: std::collections::HashMap::new(),
            next_change_idx: std::collections::HashMap::new(),
            retired_addresses: std::collections::HashSet::new(),
        }
    }

    /// Allocate the next fresh, never-reused receive address for `network` and `account`.
    pub fn next_receive_address(
        &mut self,
        network: &str,
        account: u32,
    ) -> Result<AddressPayload, String> {
        let key = format!("{network}:{account}");
        let idx = self.next_receive_idx.entry(key).or_insert(0);
        let payload = self.wallet.derive_non_reused_address(network, account, false, *idx)?;
        *idx = idx.checked_add(1).ok_or("HD receive index exhausted")?;
        if !self.retired_addresses.insert(payload.address.clone()) {
            return Err("address reuse detected and blocked".to_string());
        }
        Ok(payload)
    }

    /// Allocate the next fresh change sweep address so spending an input sweeps residual value
    /// to a brand-new `HASH160` / `Keccak256` commitment.
    pub fn next_change_address(
        &mut self,
        network: &str,
        account: u32,
    ) -> Result<AddressPayload, String> {
        let key = format!("{network}:{account}");
        let idx = self.next_change_idx.entry(key).or_insert(0);
        let payload = self.wallet.derive_non_reused_address(network, account, true, *idx)?;
        *idx = idx.checked_add(1).ok_or("HD change index exhausted")?;
        if !self.retired_addresses.insert(payload.address.clone()) {
            return Err("change address reuse detected and blocked".to_string());
        }
        Ok(payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_derivation() {
        // A known seed for deterministic testing
        let seed = [0u8; 64];
        let wallet = HdWallet::from_seed(&seed).unwrap();

        let btc = wallet.derive_address("BTC", "m/44'/0'/0'/0/0").unwrap();
        assert_eq!(btc.network, "BTC");
        assert!(!btc.address.is_empty());

        let eth = wallet.derive_address("ETH", "m/44'/60'/0'/0/0").unwrap();
        assert_eq!(eth.network, "ETH");
        assert!(eth.address.starts_with("0x"));

        let xec = wallet.derive_address("XEC", "m/44'/899'/0'/0/0").unwrap();
        assert_eq!(xec.network, "XEC");
        assert!(xec.address.starts_with("ecash:"));

        let nym_err = wallet.derive_address("NYM", "m/44'/118'/0'/0/0");
        assert!(nym_err.is_err(), "NYM must not fabricate n1… locators");
        let msg = nym_err.unwrap_err();
        assert!(
            msg.contains("n1") || msg.contains("Planned"),
            "honest Planned error: {msg}"
        );
    }
}
