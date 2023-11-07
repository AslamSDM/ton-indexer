use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub hash: String,
    pub lt: i64,
    pub account: Account,
    pub success: bool,
    pub utime: i64,
    #[serde(rename = "orig_status")]
    pub orig_status: String,
    #[serde(rename = "end_status")]
    pub end_status: String,
    #[serde(rename = "total_fees")]
    pub total_fees: i64,
    #[serde(rename = "end_balance")]
    pub end_balance: i64,
    #[serde(rename = "transaction_type")]
    pub transaction_type: String,
    #[serde(rename = "state_update_old")]
    pub state_update_old: String,
    #[serde(rename = "state_update_new")]
    pub state_update_new: String,
    #[serde(rename = "in_msg")]
    pub in_msg: InMsg,
    #[serde(rename = "out_msgs")]
    pub out_msgs: Vec<OutMsg>,
    pub block: String,
    #[serde(rename = "prev_trans_hash")]
    pub prev_trans_hash: Option<String>,
    #[serde(rename = "prev_trans_lt")]
    pub prev_trans_lt: Option<i64>,
    #[serde(rename = "compute_phase")]
    pub compute_phase: ComputePhase,
    #[serde(rename = "storage_phase")]
    pub storage_phase: Option<StoragePhase>,
    #[serde(rename = "credit_phase")]
    pub credit_phase: CreditPhase,
    #[serde(rename = "action_phase")]
    pub action_phase: Option<ActionPhase>,
    pub aborted: bool,
    pub destroyed: bool,
    pub raw: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub address: String,
    #[serde(rename = "is_scam")]
    pub is_scam: bool,
    #[serde(rename = "is_wallet")]
    pub is_wallet: bool,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InMsg {
    #[serde(rename = "msg_type")]
    pub msg_type: MsgType,
    #[serde(rename = "created_lt")]
    pub created_lt: i64,
    #[serde(rename = "ihr_disabled")]
    pub ihr_disabled: bool,
    pub bounce: bool,
    pub bounced: bool,
    pub value: i64,
    #[serde(rename = "fwd_fee")]
    pub fwd_fee: i64,
    #[serde(rename = "ihr_fee")]
    pub ihr_fee: i64,
    pub destination: Destination,
    pub source: Source,
    #[serde(rename = "import_fee")]
    pub import_fee: i64,
    #[serde(rename = "created_at")]
    pub created_at: i64,
    #[serde(rename = "op_code")]
    pub op_code: Option<String>,
    pub hash: Option<String>,
    pub init: Option<Init>,
    #[serde(rename = "raw_body")]
    pub raw_body: Option<String>,
    #[serde(rename = "decoded_op_name")]
    pub decoded_op_name: Option<String>,
    #[serde(rename = "decoded_body")]
    pub decoded_body: Option<DecodedBody>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecodedBody {
    pub query_id: Option<i64>,
    pub amount: Option<String>,
    pub sender: Option<String>,
    pub response_destination: Option<String>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutMsg {
    #[serde(rename = "msg_type")]
    pub msg_type: MsgType,
    #[serde(rename = "created_lt")]
    pub created_lt: i64,
    #[serde(rename = "ihr_disabled")]
    pub ihr_disabled: bool,
    pub bounce: bool,
    pub bounced: bool,
    pub value: i64,
    #[serde(rename = "fwd_fee")]
    pub fwd_fee: i64,
    #[serde(rename = "ihr_fee")]
    pub ihr_fee: i64,
    pub source: Source,
    #[serde(rename = "import_fee")]
    pub import_fee: i64,
    #[serde(rename = "created_at")]
    pub created_at: i64,
    #[serde(rename = "op_code")]
    pub op_code: Option<String>,
    pub init: Option<Init>,
    pub hash: Option<String>,
    #[serde(rename = "raw_body")]
    pub raw_body: Option<String>,
    pub destination: Option<Destination>,
    #[serde(rename = "decoded_body")]
    pub decoded_body: Option<DecodedBody>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    pub address: String,
    #[serde(rename = "is_scam")]
    pub is_scam: bool,
    #[serde(rename = "is_wallet")]
    pub is_wallet: bool,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub address: String,
    pub name: Option<String>,
    #[serde(rename = "is_scam")]
    pub is_scam: bool,
    #[serde(rename = "is_wallet")]
    pub is_wallet: bool,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputePhase {
    pub skipped: bool,
    pub success: bool,
    #[serde(rename = "gas_fees")]
    pub gas_fees: i64,
    #[serde(rename = "gas_used")]
    pub gas_used: i64,
    #[serde(rename = "vm_steps")]
    pub vm_steps: i64,
    #[serde(rename = "exit_code")]
    pub exit_code: i64,
    #[serde(rename = "exit_code_description")]
    pub exit_code_description: Option<String>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePhase {
    #[serde(rename = "fees_collected")]
    pub fees_collected: i64,
    #[serde(rename = "status_change")]
    pub status_change: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditPhase {
    #[serde(rename = "fees_collected")]
    pub fees_collected: i64,
    pub credit: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionPhase {
    pub success: bool,
    #[serde(rename = "result_code")]
    pub result_code: i64,
    #[serde(rename = "total_actions")]
    pub total_actions: i64,
    #[serde(rename = "skipped_actions")]
    pub skipped_actions: i64,
    #[serde(rename = "fwd_fees")]
    pub fwd_fees: i64,
    #[serde(rename = "total_fees")]
    pub total_fees: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Init {
    pub boc: String,
    pub interfaces: Option<Vec<String>>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MsgType {
    #[default]
    IntMsg,
    OutMsg,
    ExtOutMsg,
}
