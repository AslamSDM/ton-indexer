use tonlib::address::TonAddress;

pub struct TribeEvent {
    pub tribesman_address: TonAddress,
    pub amount: u32,
    pub price: f64,
    pub price_with_fee: f64,
    pub user_wallet_address: TonAddress,
}

pub struct TribeMintEvent {
    pub chief_tribe_address: TonAddress,
    pub share_to_mint: u32,
}

pub struct GodContractInMessage {
    pub query_id: u64,
    pub op: u32,
    pub to_address: TonAddress,
    pub mint_amount: u32,
}

pub struct TribeBuyShareInMessage {
    pub query_id: u64,
    pub op_code: u32,
    pub to_address: TonAddress,
    pub mint_amount: u32,
    pub forward_ton_amount: u32,
}

pub struct TribeSellShareInMessage {
    pub query_id: u64,
    pub op_code: u32,
    pub mint_amount: u32,
    pub to_address: TonAddress,
    pub resposne_address: TonAddress,
}
