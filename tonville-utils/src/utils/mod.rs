use rust_decimal::prelude::ToPrimitive;
pub mod curve;
pub mod sync;
use crate::types::{
    GodContractInMessage, TribeBuyShareInMessage, TribeEvent, TribeMintEvent,
    TribeSellShareInMessage,
};

pub fn decode_tribe_operation_events(raw_body: &str) -> TribeEvent {
    let boc = tonlib::cell::BagOfCells::parse_hex(raw_body).unwrap();
    let cell = boc.single_root().unwrap();
    let mut parser = cell.parser();

    let tribesman_address = parser
        .load_address()
        .expect("Failed to Load TribesMan Address From ExtOutMsg of Tribe");

    let amount = parser
        .load_coins()
        .expect("Failed to Load Amount From ExtOutMsg of Tribe")
        .to_u32()
        .expect("Cannot Represent Amount in u32");

    let price = parser
        .load_coins()
        .expect("Failed to Load Price  From ExtOutMsg of Tribe")
        .to_f64()
        .expect("Price cannot be represented as F64");

    let price_with_fee = parser
        .load_coins()
        .expect("Failed to Load Price With Fees  From ExtOutMsg of Tribe")
        .to_f64()
        .expect("Price With Fee cannot be represented as F64");

    let user_wallet_address = parser
        .load_address()
        .expect("Failed to Load Address On Burn Event");

    TribeEvent {
        amount,
        price,
        price_with_fee,
        tribesman_address,
        user_wallet_address,
    }
}

pub fn decode_tribe_mint_events(raw_body: &str) -> TribeMintEvent {
    let boc = tonlib::cell::BagOfCells::parse_hex(raw_body).expect(" ERROR: Raw Body Is not Hex");

    let cell = boc
        .single_root()
        .map_err(|e| {
            println!("ERROR: {}", e);
        })
        .unwrap();

    let mut parser = cell.parser();

    let chief_tribe_address = parser
        .load_address()
        .expect("Failed To Load User Tribe Address");

    let share_to_mint = parser
        .load_coins()
        .expect("Failed to Load Share to Mint")
        .to_u32()
        .expect("Cannot Represent Share to Mint in u32"); // Total Number of share for that user is minting for this tribe (It will be their own tribes share)

    TribeMintEvent {
        chief_tribe_address,
        share_to_mint,
    }
}

pub fn parse_god_contract_in_message(raw_body: &str) -> GodContractInMessage {
    let boc = tonlib::cell::BagOfCells::parse_hex(raw_body).unwrap();
    let cell = boc.single_root().unwrap();
    let mut parser = cell.parser();

    let op_code = parser
        .load_uint(32)
        .expect("Failed to Load OpCode")
        .to_u32()
        .expect("Failed to Convert to 32 bit");

    let query_id = parser
        .load_uint(64)
        .expect("Failed to Load QueryId")
        .to_u64()
        .expect("Failed to Convert to 32 bit");

    let to_address = parser.load_address().expect("Failed to Load Address");

    let mint_amount = parser
        .load_coins()
        .expect("Failed to Load Mint Amount")
        .to_u32()
        .expect("Failed to Convert to 32 bit");

    GodContractInMessage {
        op: op_code,
        query_id,
        to_address,
        mint_amount,
    }
}

pub fn parse_buy_share_in_message(raw_body: &str) -> TribeBuyShareInMessage {
    let boc = tonlib::cell::BagOfCells::parse_hex(raw_body).unwrap();
    let cell = boc.single_root().unwrap();
    let mut parser = cell.parser();

    let op_code = parser
        .load_uint(32)
        .expect("Failed to Load OpCode")
        .to_u32()
        .expect("Failed to Convert to 32 bit");

    let query_id = parser
        .load_uint(64)
        .expect("Failed to Load QueryId")
        .to_u64()
        .expect("Failed to Convert to 32 bit");

    let to_address = parser.load_address().expect("Failed to Load Address");

    let mint_amount = parser
        .load_coins()
        .expect("Failed to Load Mint Amount")
        .to_u32()
        .expect("Failed to Convert to 32 bit");

    let forward_ton_amount = parser
        .load_coins()
        .expect("Failed to Load Mint Amount")
        .to_u32()
        .expect("Failed to Convert to 32 bit");

    TribeBuyShareInMessage {
        forward_ton_amount,
        mint_amount,
        op_code,
        query_id,
        to_address,
    }
}

pub fn parse_sell_share_in_message(raw_body: &str) -> TribeSellShareInMessage {
    let boc = tonlib::cell::BagOfCells::parse_hex(raw_body).unwrap();
    let cell = boc.single_root().unwrap();
    let mut parser = cell.parser();

    let op_code = parser
        .load_uint(32)
        .expect("Failed to Load OpCode")
        .to_u32()
        .expect("Failed to Convert to 32 bit");

    let query_id = parser
        .load_uint(64)
        .expect("Failed to Load QueryId")
        .to_u64()
        .expect("Failed to Convert to 32 bit");

    let mint_amount = parser
        .load_coins()
        .expect("Failed to Load Mint Amount")
        .to_u32()
        .expect("Failed to Convert to 32 bit");

    let to_address = parser.load_address().expect("Failed to Load Address");

    let resposne_address = parser.load_address().expect("Failed to Load Address");

    TribeSellShareInMessage {
        mint_amount,
        op_code,
        query_id,
        resposne_address,
        to_address,
    }
}
