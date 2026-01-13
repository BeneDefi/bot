use crate::config::{Config, CTF_EXCHANGE_ADDRESS, POLYGON_CHAIN_ID};
use crate::error::{BotError, BotResult};
use crate::types::{Order, OrderType, Side, SignatureType, SignedOrder};
use chrono::Utc;
use ethers::signers::{LocalWallet, Signer};
use ethers::types::{Address, U256};
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use sha3::{Digest, Keccak256};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::{debug, instrument};
use uuid::Uuid;

static NONCE_COUNTER: AtomicU64 = AtomicU64::new(0);

const ORDER_TYPEHASH: &str = "Order(uint256 salt,address maker,address signer,address taker,uint256 tokenId,uint256 makerAmount,uint256 takerAmount,uint256 expiration,uint256 nonce,uint256 feeRateBps,uint8 side,uint8 signatureType)";
const EIP712_DOMAIN_TYPEHASH: &str = "EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)";
const DOMAIN_NAME: &str = "Polymarket CTF Exchange";
const DOMAIN_VERSION: &str = "1";

pub struct OrderSigner {
    wallet: LocalWallet,
    maker_address: Address,
    exchange_address: Address,
    chain_id: u64,
    domain_separator: [u8; 32],
    signature_type: u8,
    funder_address: Option<Address>,
}

impl OrderSigner {
    pub fn new(config: &Config) -> BotResult<Self> {
        let private_key = config.private_key.trim_start_matches("0x");
        let wallet: LocalWallet = private_key
            .parse()
            .map_err(|e| BotError::Signing(format!("Invalid private key: {}", e)))?;

        let maker_address = wallet.address();
        let exchange_address = Address::from_str(CTF_EXCHANGE_ADDRESS)
            .map_err(|e| BotError::Signing(format!("Invalid exchange address: {}", e)))?;

        let funder_address = config
            .funder_address
            .as_ref()
            .and_then(|s| Address::from_str(s).ok());

        let domain_separator = Self::compute_domain_separator(exchange_address, POLYGON_CHAIN_ID);

        debug!(
            maker = %maker_address,
            exchange = %exchange_address,
            chain_id = POLYGON_CHAIN_ID,
            signature_type = config.get_signature_type(),
            "OrderSigner initialized"
        );

        Ok(Self {
            wallet,
            maker_address,
            exchange_address,
            chain_id: POLYGON_CHAIN_ID,
            domain_separator,
            signature_type: config.get_signature_type(),
            funder_address,
        })
    }

    fn compute_domain_separator(verifying_contract: Address, chain_id: u64) -> [u8; 32] {
        let type_hash = Keccak256::digest(EIP712_DOMAIN_TYPEHASH.as_bytes());
        let name_hash = Keccak256::digest(DOMAIN_NAME.as_bytes());
        let version_hash = Keccak256::digest(DOMAIN_VERSION.as_bytes());

        let mut encoded = Vec::with_capacity(160);
        encoded.extend_from_slice(&type_hash);
        encoded.extend_from_slice(&name_hash);
        encoded.extend_from_slice(&version_hash);

        let mut chain_id_bytes = [0u8; 32];
        U256::from(chain_id).to_big_endian(&mut chain_id_bytes);
        encoded.extend_from_slice(&chain_id_bytes);

        let mut address_bytes = [0u8; 32];
        address_bytes[12..].copy_from_slice(verifying_contract.as_bytes());
        encoded.extend_from_slice(&address_bytes);

        Keccak256::digest(&encoded).into()
    }

    fn generate_salt() -> U256 {
        let uuid = Uuid::new_v4();
        let bytes = uuid.as_bytes();
        U256::from_big_endian(bytes)
    }

    fn next_nonce() -> u64 {
        let base = Utc::now().timestamp_millis() as u64;
        let counter = NONCE_COUNTER.fetch_add(1, Ordering::SeqCst);
        base.wrapping_add(counter)
    }

    fn decimal_to_u256(d: Decimal, decimals: u32) -> U256 {
        let multiplier = Decimal::from(10u64.pow(decimals));
        let scaled = (d * multiplier).round();
        let as_string = scaled.to_string().replace('-', "");
        U256::from_dec_str(&as_string).unwrap_or(U256::zero())
    }

    fn compute_order_hash(&self, order: &OrderStruct) -> [u8; 32] {
        let type_hash = Keccak256::digest(ORDER_TYPEHASH.as_bytes());

        let mut encoded = Vec::with_capacity(416);
        encoded.extend_from_slice(&type_hash);

        let mut salt_bytes = [0u8; 32];
        order.salt.to_big_endian(&mut salt_bytes);
        encoded.extend_from_slice(&salt_bytes);

        let mut maker_bytes = [0u8; 32];
        maker_bytes[12..].copy_from_slice(order.maker.as_bytes());
        encoded.extend_from_slice(&maker_bytes);

        let mut signer_bytes = [0u8; 32];
        signer_bytes[12..].copy_from_slice(order.signer.as_bytes());
        encoded.extend_from_slice(&signer_bytes);

        let mut taker_bytes = [0u8; 32];
        taker_bytes[12..].copy_from_slice(order.taker.as_bytes());
        encoded.extend_from_slice(&taker_bytes);

        let mut token_id_bytes = [0u8; 32];
        order.token_id.to_big_endian(&mut token_id_bytes);
        encoded.extend_from_slice(&token_id_bytes);

        let mut maker_amount_bytes = [0u8; 32];
        order.maker_amount.to_big_endian(&mut maker_amount_bytes);
        encoded.extend_from_slice(&maker_amount_bytes);

        let mut taker_amount_bytes = [0u8; 32];
        order.taker_amount.to_big_endian(&mut taker_amount_bytes);
        encoded.extend_from_slice(&taker_amount_bytes);

        let mut expiration_bytes = [0u8; 32];
        order.expiration.to_big_endian(&mut expiration_bytes);
        encoded.extend_from_slice(&expiration_bytes);

        let mut nonce_bytes = [0u8; 32];
        order.nonce.to_big_endian(&mut nonce_bytes);
        encoded.extend_from_slice(&nonce_bytes);

        let mut fee_rate_bytes = [0u8; 32];
        order.fee_rate_bps.to_big_endian(&mut fee_rate_bytes);
        encoded.extend_from_slice(&fee_rate_bytes);

        let mut side_bytes = [0u8; 32];
        side_bytes[31] = order.side;
        encoded.extend_from_slice(&side_bytes);

        let mut sig_type_bytes = [0u8; 32];
        sig_type_bytes[31] = order.signature_type;
        encoded.extend_from_slice(&sig_type_bytes);

        Keccak256::digest(&encoded).into()
    }

    fn compute_typed_data_hash(&self, struct_hash: [u8; 32]) -> [u8; 32] {
        let mut encoded = Vec::with_capacity(66);
        encoded.extend_from_slice(&[0x19, 0x01]);
        encoded.extend_from_slice(&self.domain_separator);
        encoded.extend_from_slice(&struct_hash);
        Keccak256::digest(&encoded).into()
    }

    #[instrument(skip(self), fields(token_id = %order.token_id, side = %order.side, size = %order.size))]
    pub async fn sign_order(&self, order: &Order) -> BotResult<SignedOrder> {
        let salt = Self::generate_salt();
        let nonce = Self::next_nonce();

        let token_id = U256::from_dec_str(&order.token_id)
            .map_err(|e| BotError::Signing(format!("Invalid token_id: {}", e)))?;

        let maker_address = self.funder_address.unwrap_or(self.maker_address);

        let (maker_amount, taker_amount) = match order.side {
            Side::Buy => {
                let usdc_amount = Self::decimal_to_u256(order.size * order.price, 6);
                let token_amount = Self::decimal_to_u256(order.size, 6);
                (usdc_amount, token_amount)
            }
            Side::Sell => {
                let token_amount = Self::decimal_to_u256(order.size, 6);
                let usdc_amount = Self::decimal_to_u256(order.size * order.price, 6);
                (token_amount, usdc_amount)
            }
        };

        let expiration = if order.expiration > 0 {
            U256::from(order.expiration)
        } else {
            U256::from(Utc::now().timestamp() + 86400)
        };

        let order_struct = OrderStruct {
            salt,
            maker: maker_address,
            signer: self.maker_address,
            taker: Address::zero(),
            token_id,
            maker_amount,
            taker_amount,
            expiration,
            nonce: U256::from(nonce),
            fee_rate_bps: U256::from(order.fee_rate_bps),
            side: match order.side {
                Side::Buy => 0,
                Side::Sell => 1,
            },
            signature_type: self.signature_type,
        };

        let struct_hash = self.compute_order_hash(&order_struct);
        let typed_data_hash = self.compute_typed_data_hash(struct_hash);

        let signature = self
            .wallet
            .sign_hash(typed_data_hash.into())
            .map_err(|e| BotError::Signing(format!("Failed to sign order: {}", e)))?;

        let sig_bytes = signature.to_vec();
        let signature_hex = format!("0x{}", hex::encode(&sig_bytes));

        debug!(
            order_hash = %hex::encode(struct_hash),
            maker = %maker_address,
            signer = %self.maker_address,
            "Order signed successfully"
        );

        Ok(SignedOrder {
            order: order.clone(),
            signature: signature_hex,
            maker: format!("{:?}", maker_address),
        })
    }

    pub fn create_order(
        &self,
        token_id: String,
        price: Decimal,
        size: Decimal,
        side: Side,
        order_type: OrderType,
        expiration_secs: Option<i64>,
    ) -> Order {
        Order {
            token_id,
            price,
            size,
            side,
            order_type,
            expiration: expiration_secs.unwrap_or(Utc::now().timestamp() + 300),
            nonce: Self::next_nonce(),
            fee_rate_bps: 0,
            signature_type: if self.signature_type == 0 {
                SignatureType::Eoa
            } else {
                SignatureType::PolyProxy
            },
        }
    }

    pub fn maker_address(&self) -> Address {
        self.funder_address.unwrap_or(self.maker_address)
    }

    pub fn signer_address(&self) -> Address {
        self.maker_address
    }

    pub fn exchange_address(&self) -> Address {
        self.exchange_address
    }

    pub fn chain_id(&self) -> u64 {
        self.chain_id
    }
}

struct OrderStruct {
    salt: U256,
    maker: Address,
    signer: Address,
    taker: Address,
    token_id: U256,
    maker_amount: U256,
    taker_amount: U256,
    expiration: U256,
    nonce: U256,
    fee_rate_bps: U256,
    side: u8,
    signature_type: u8,
}

pub struct L1AuthSigner {
    wallet: LocalWallet,
    address: Address,
}

impl L1AuthSigner {
    pub fn new(config: &Config) -> BotResult<Self> {
        let private_key = config.private_key.trim_start_matches("0x");
        let wallet: LocalWallet = private_key
            .parse()
            .map_err(|e| BotError::Signing(format!("Invalid private key: {}", e)))?;

        let address = wallet.address();

        Ok(Self { wallet, address })
    }

    pub async fn sign_l1_auth(&self, timestamp: i64, nonce: u64) -> BotResult<(String, String)> {
        let domain_type = "EIP712Domain(string name,string version,uint256 chainId)";
        let auth_type = "ClobAuth(address address,uint256 timestamp,uint256 nonce,string message)";

        let domain_type_hash = Keccak256::digest(domain_type.as_bytes());
        let name_hash = Keccak256::digest("ClobAuthDomain".as_bytes());
        let version_hash = Keccak256::digest("1".as_bytes());

        let mut domain_encoded = Vec::with_capacity(128);
        domain_encoded.extend_from_slice(&domain_type_hash);
        domain_encoded.extend_from_slice(&name_hash);
        domain_encoded.extend_from_slice(&version_hash);
        let mut chain_id_bytes = [0u8; 32];
        U256::from(POLYGON_CHAIN_ID).to_big_endian(&mut chain_id_bytes);
        domain_encoded.extend_from_slice(&chain_id_bytes);

        let domain_separator: [u8; 32] = Keccak256::digest(&domain_encoded).into();

        let message = "This message attests that I control the given wallet";
        let message_hash = Keccak256::digest(message.as_bytes());

        let auth_type_hash = Keccak256::digest(auth_type.as_bytes());

        let mut struct_encoded = Vec::with_capacity(160);
        struct_encoded.extend_from_slice(&auth_type_hash);
        let mut addr_bytes = [0u8; 32];
        addr_bytes[12..].copy_from_slice(self.address.as_bytes());
        struct_encoded.extend_from_slice(&addr_bytes);
        let mut ts_bytes = [0u8; 32];
        U256::from(timestamp).to_big_endian(&mut ts_bytes);
        struct_encoded.extend_from_slice(&ts_bytes);
        let mut nonce_bytes = [0u8; 32];
        U256::from(nonce).to_big_endian(&mut nonce_bytes);
        struct_encoded.extend_from_slice(&nonce_bytes);
        struct_encoded.extend_from_slice(&message_hash);

        let struct_hash: [u8; 32] = Keccak256::digest(&struct_encoded).into();

        let mut typed_data = Vec::with_capacity(66);
        typed_data.extend_from_slice(&[0x19, 0x01]);
        typed_data.extend_from_slice(&domain_separator);
        typed_data.extend_from_slice(&struct_hash);

        let hash: [u8; 32] = Keccak256::digest(&typed_data).into();

        let signature = self
            .wallet
            .sign_hash(hash.into())
            .map_err(|e| BotError::Signing(format!("Failed to sign L1 auth: {}", e)))?;

        let sig_hex = format!("0x{}", hex::encode(signature.to_vec()));
        let address_hex = format!("{:?}", self.address);

        Ok((sig_hex, address_hex))
    }

    pub fn address(&self) -> Address {
        self.address
    }
}

pub struct L2AuthSigner {
    api_key: String,
    api_secret: String,
    api_passphrase: String,
}

impl L2AuthSigner {
    pub fn new(config: &Config) -> Option<Self> {
        if config.has_api_credentials() {
            Some(Self {
                api_key: config.api_key.clone(),
                api_secret: config.api_secret.clone(),
                api_passphrase: config.api_passphrase.clone(),
            })
        } else {
            None
        }
    }

    pub fn sign_request(&self, timestamp: &str, method: &str, path: &str, body: &str) -> String {
        use hmac::{Hmac, Mac};
        use sha2::Sha256;

        let message = format!("{}{}{}{}", timestamp, method, path, body);
        let secret_bytes = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            &self.api_secret,
        )
        .unwrap_or_default();

        let mut mac =
            Hmac::<Sha256>::new_from_slice(&secret_bytes).expect("HMAC can take key of any size");
        mac.update(message.as_bytes());

        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, mac.finalize().into_bytes())
    }

    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    pub fn passphrase(&self) -> &str {
        &self.api_passphrase
    }
}
