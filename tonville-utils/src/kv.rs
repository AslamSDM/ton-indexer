use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct TransactionStatus {
    pub status: bool,
    pub query_id: u64,
    pub transaction_type: String,
    pub chief_address: String,
}

pub enum RedisKeys {
    TribeMint,
    TribeBuy,
    TribeSell,
    TribeLatestLT,
}

impl fmt::Display for RedisKeys {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            RedisKeys::TribeMint => write!(f, "TRIBE_MINT"),
            RedisKeys::TribeBuy => write!(f, "TRIBE_BUY"),
            RedisKeys::TribeSell => write!(f, "TRIBE_SELL"),
            RedisKeys::TribeLatestLT => write!(f, "TRIBE_LATEST_LT"),
        }
    }
}
