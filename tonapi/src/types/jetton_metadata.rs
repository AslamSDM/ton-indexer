use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JettonMetadata {
    pub mintable: bool,
    pub total_supply: String,
    pub admin: Admin,
    pub metadata: Metadata,
    pub verification: String,
    pub holders_count: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Admin {
    pub address: String,
    pub name: Option<String>,
    pub is_scam: bool,
    pub icon: Option<String>,
    pub is_wallet: bool,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub address: String,
    pub name: String,
    pub symbol: String,
    pub decimals: String,
    pub image: String,
    pub description: Option<String>,
    pub social: Option<Vec<Vec<String>>>,
    pub websites: Option<Vec<Vec<String>>>,
    pub catalogs: Option<Vec<Vec<String>>>,
}
