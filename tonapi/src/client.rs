use futures_util::{
    stream::{SplitSink, SplitStream},
    SinkExt, StreamExt,
};
use native_tls::TlsConnector;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    connect_async_tls_with_config, tungstenite::Message, Connector, MaybeTlsStream, WebSocketStream,
};
use tonlib::address::TonAddress;

use crate::{
    transactions::Transaction,
    types::{AccountTransactionResponse, JettonMetadata},
};
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware};
use reqwest_retry::{policies::ExponentialBackoff, RetryTransientMiddleware};

#[derive(Serialize, Deserialize)]
struct Subscribe {
    id: u8,
    jsonrpc: String,
    method: String,
    params: Vec<String>,
}

#[derive(Clone)]
pub struct TonWsClient {
    url: String,
}

#[derive(Clone)]
pub struct TonHttpClient {
    url: String,
    client: ClientWithMiddleware,
}

pub struct TonApiWsWriteClient {
    pub ws_write: SplitSink<WebSocketStream<MaybeTlsStream<TcpStream>>, Message>,
}

pub struct TonApiWsReadClient {
    pub ws_read: SplitStream<WebSocketStream<MaybeTlsStream<TcpStream>>>,
}

impl TonWsClient {
    pub fn new(url: String) -> Self {
        Self { url }
    }

    /// Connect to Websocket
    pub async fn connect_to_ws(&self) -> (TonApiWsReadClient, TonApiWsWriteClient) {
        let connector = TlsConnector::builder().build().unwrap();

        let (socket, _response) = connect_async_tls_with_config(
            &self.url,
            None,
            true,
            Some(Connector::NativeTls(connector)),
        )
        .await
        .expect("failed to connect to websocket");
        self.split_socket(socket)
    }

    fn split_socket(
        &self,
        socket: WebSocketStream<MaybeTlsStream<TcpStream>>,
    ) -> (TonApiWsReadClient, TonApiWsWriteClient) {
        let (socket_write, socket_read) = socket.split();
        (
            TonApiWsReadClient {
                ws_read: socket_read,
            },
            TonApiWsWriteClient {
                ws_write: socket_write,
            },
        )
    }
}

impl TonApiWsWriteClient {
    /// Subscribe to Watch Accounts
    ///
    /// # Example
    ///  {
    /// "id": 1,
    /// "jsonrpc": "2.0",
    /// "method": "subscribe_accounts",
    /// "params": [
    ///   "0:address;operation="
    ///  ]
    /// }

    pub async fn subscribe_accounts(&mut self, accounts: Vec<String>) {
        let accounts_subscriber_message = Subscribe {
            id: 1,
            jsonrpc: String::from("2.0"),
            method: String::from("subscribe_account"),
            params: accounts,
        };

        self.ws_write
            .send(Message::Text(
                serde_json::to_string(&accounts_subscriber_message).unwrap(),
            ))
            .await
            .unwrap();
    }

    /// Subscribe to Watch Blocks
    ///
    /// # Example
    ///  {
    /// "id": 1,
    /// "jsonrpc": "2.0",
    /// "method": "subscribe_block",
    /// "params": [
    ///   "workchain=-1"
    ///  ]
    /// }

    pub async fn subscribe_block(&mut self) {
        //To Subscribe to Blocks
        let param = vec!["workchain=-1".to_string()];
        let message = Subscribe {
            id: 1,
            jsonrpc: String::from("2.0"),
            method: String::from("subscribe_block"),
            params: param,
        };

        self.ws_write
            .send(Message::Text(serde_json::to_string(&message).unwrap()))
            .await
            .unwrap();
    }
}

impl TonHttpClient {
    pub fn new(url: String) -> Self {
        let retry_policy = ExponentialBackoff::builder().build_with_max_retries(3);
        let reqwest_client = reqwest::ClientBuilder::new()
            .pool_max_idle_per_host(5)
            .build()
            .unwrap();

        let client = ClientBuilder::new(reqwest_client)
            .with(RetryTransientMiddleware::new_with_policy(retry_policy))
            .build();

        Self { url, client }
    }

    /// Get Transaction Using Transaction Hash
    ///
    /// /v2/blockchain/transactions/{transaction_hash}
    pub async fn get_blockchain_transaction(
        &self,
        transaction_hash: String,
    ) -> Result<Transaction, ()> {
        let url = format!(
            "{base}/v2/blockchain/transactions/{hash}",
            base = self.url,
            hash = transaction_hash
        );
        let resp = self.client.get(url).send().await;

        match resp {
            Ok(repsonse) => {
                //Decode the Response
                if repsonse.status() == StatusCode::OK {
                    let transaction = repsonse.json::<Transaction>().await;
                    Ok(transaction.unwrap())
                } else {
                    println!("Invalid Status Code {:?}", repsonse.status().to_string());

                    Err(())
                }
            }
            Err(err) => {
                println!("Failed to Send Request {}", err);
                Err(())
            }
        }
    }

    /// Get All the Transaction of an Account
    ///
    /// /v2/blockchain/accounts/{account_id}/transactions
    pub async fn get_accounts_transaction(
        &self,
        account_id: TonAddress,
        after_lt: Option<i64>,
        before_lt: Option<i64>,
        sort: bool,
        limit: u32,
    ) -> Result<AccountTransactionResponse, ()> {
        assert!(limit > 0 && limit < 1000);
        let mut url = format!(
            "{base}/v2/blockchain/accounts/{account_id}/transactions",
            base = self.url,
            account_id = account_id.to_hex()
        );

        if let Some(lt) = after_lt {
            url += &format!("?after_lt={}", lt);
        }

        if let Some(lt) = before_lt {
            if after_lt.is_some() {
                url += &format!("&before_lt={}", lt);
            } else {
                url += &format!("?before_lt={}", lt);
            }
        }

        if sort {
            if after_lt.is_some() || before_lt.is_some() {
                url += "&sort_order=desc"
            } else {
                url += "?sort_order=desc"
            }
        }
        println!("{:?}", url);
        let resp = self.client.get(url).send().await;

        match resp {
            Ok(repsonse) => {
                //Decode the Response
                if repsonse.status() == StatusCode::OK {
                    let transaction = repsonse.json::<AccountTransactionResponse>().await;
                    Ok(transaction.unwrap())
                } else {
                    println!("{:?}", repsonse.status());
                    Err(())
                }
            }
            Err(_err) => Err(()),
        }
    }

    /// Get Jetton Metadata
    ///
    /// /v2/jettons/{account_id}
    pub async fn get_jetton_metadata(&self, account_id: TonAddress) -> Result<JettonMetadata, ()> {
        println!("{:?}", account_id.to_hex());
        let url = format!(
            "{base}/v2/jettons/{account_id}",
            base = self.url,
            account_id = account_id.to_hex()
        );

        let resp = self.client.get(url).send().await;

        match resp {
            Ok(repsonse) => {
                //Decode the Response
                if repsonse.status() == StatusCode::OK {
                    let transaction = repsonse.json::<JettonMetadata>().await;
                    Ok(transaction.unwrap())
                } else {
                    println!("Invalid Status Code {:?}", repsonse.status().to_string());

                    Err(())
                }
            }
            Err(err) => {
                println!("Failed to Send Request {}", err);
                Err(())
            }
        }
    }
}
