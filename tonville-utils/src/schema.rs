use std::sync::Arc;

use rust_decimal::Decimal;
use sqlx::{Pool, Postgres};

//This should be implemented for ALL DB Tables
pub trait Database<'a> {
    fn upsert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> impl std::future::Future<Output = Result<sqlx::postgres::PgQueryResult, sqlx::Error>> + Send;
    fn insert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> impl std::future::Future<Output = Result<sqlx::postgres::PgQueryResult, sqlx::Error>> + Send;
}

#[derive(sqlx::FromRow, Debug, Clone, Default)]
pub struct Tribe {
    pub address: String,
    pub network: i32,
    #[sqlx(rename = "chiefPublicKey")]
    pub chief_public_key: String,
    #[sqlx(rename = "chiefNetwork")]
    pub chief_network: i32,
    pub price: Decimal,
    pub supply: i32,
}

impl Tribe {
    pub async fn get_by_address(pool: Arc<Pool<Postgres>>, address: String) -> Vec<Tribe> {
        sqlx::query_as::<_, Tribe>("SELECT * FROM \"Tribe\" where address = $1 ")
            .bind(address)
            .fetch_all(pool.as_ref())
            .await
            .unwrap()
    }

    pub async fn get_all(pool: Arc<Pool<Postgres>>) -> Vec<Tribe> {
        sqlx::query_as::<_, Tribe>("SELECT * FROM \"Tribe\" ")
            .fetch_all(pool.as_ref())
            .await
            .unwrap()
    }

    pub async fn increase_total_supply_and_update_price<'a>(
        tx: &mut sqlx::Transaction<'a, Postgres>,
        tribe_address: String,
        holding: i32,
        price: Decimal,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!(
            "UPDATE \"Tribe\" SET supply = supply + $1, price=$3 WHERE address = $2",
            holding,
            tribe_address,
            price
        )
        .execute(tx.as_mut())
        .await
    }

    pub async fn decrease_total_supply_and_update_price<'a>(
        tx: &mut sqlx::Transaction<'a, Postgres>,
        tribe_address: String,
        holding: i32,
        price: Decimal,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!(
            "UPDATE \"Tribe\" SET supply = supply - $1, price=$3 WHERE address = $2",
            holding,
            tribe_address,
            price
        )
        .execute(tx.as_mut())
        .await
    }
}

impl<'a> Database<'a> for Tribe {
    async fn upsert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!(
        "   Insert Into 
            \"Tribe\"(address, network, \"chiefPublicKey\" , \"chiefNetwork\", \"price\", \"supply\")
            Values($1,$2,$3,$4,$5,$6)
            ON CONFLICT (address, network)
            DO NOTHING
            ",
            &self.address,
            self.network,
            &self.chief_public_key,
            self.chief_network,
            self.price,
            self.supply
                 
        )
        .execute(tx.as_mut())
        .await
    }

    async fn insert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!(
            "   Insert Into 
                \"Tribe\"(address, network, \"chiefPublicKey\" , \"chiefNetwork\", \"price\", \"supply\")
                Values($1,$2,$3,$4,$5,$6)
                 ",
                 &self.address,
                 self.network,
                 &self.chief_public_key,
                 self.chief_network,
                 self.price,
                 self.supply
        )
        .execute(tx.as_mut())
        .await
    }
}

pub struct User {
    pub id: i32,
    pub network: i32,
}

pub struct Wallet {
    pub public_key: String,
    pub network: i32,
}

impl<'a> Database<'a> for Wallet {
    async fn upsert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!(
            "Insert Into \"Wallet\" (\"publicKey\",network) Values($1,$2) 
                ON CONFLICT (\"publicKey\",network) 
                DO NOTHING",
            &self.public_key,
            self.network
        )
        .execute(tx.as_mut())
        .await
    }

    async fn insert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!(
            "Insert Into \"Wallet\"  (\"publicKey\",network)Values($1,$2)",
            &self.public_key,
            self.network
        )
        .execute(tx.as_mut())
        .await
    }
}

#[derive(sqlx::Type, Debug, PartialEq, Clone, Copy)]
#[sqlx(type_name = "\"TransactionType\"", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransactionType {
    Mint,
    Buy,
    Sell,
}

#[derive(sqlx::FromRow, Debug)]
pub struct Transactions {
    pub id: String,
    pub wallet_public_key: String,
    pub wallet_network: i32,
    pub tribe_address: String,
    pub tribe_network: i32,
    pub timestamp: i64,
    pub amount: i32,
    pub price: Decimal,
    pub r#type: TransactionType,
}

impl<'a> Database<'a> for Transactions {
    async fn insert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!("Insert Into \"Transaction\" ( id, \"type\", \"walletPublicKey\", \"walletNetwork\", \"tribeAddress\", \"tribeNetwork\", \"timestamp\", \"amount\" , \"price\") 
        Values($1,$2,$3,$4,$5,$6,$7,$8,$9)"
        ,
        &self.id,
        self.r#type as TransactionType,
        &self.wallet_public_key,
        self.wallet_network,
        &self.tribe_address,
        self.tribe_network,
        self.timestamp,
        self.amount,
        self.price
    )
            .execute(tx.as_mut())
            .await
    }

    async fn upsert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!("Insert Into \"Transaction\" ( id, \"type\", \"walletPublicKey\", \"walletNetwork\", \"tribeAddress\", \"tribeNetwork\", \"timestamp\", \"amount\" , \"price\")
            Values($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            &self.id,
            self.r#type as TransactionType,
            &self.wallet_public_key,
            self.wallet_network,
            &self.tribe_address,
            self.tribe_network,
            self.timestamp,
            self.amount,
            self.price
        )
            .execute(tx.as_mut())
            .await
    }
}

impl Transactions {
    pub async fn get_latest_transaction_lt_of_a_tribe<'a>(
        tribe_address: String,
        tx: Arc<Pool<Postgres>>,
    ) -> Result<Option<i64>, sqlx::Error> {
        let result = sqlx::query!(
            "SELECT MAX(timestamp) AS largest_lt FROM \"Transaction\" where \"tribeAddress\" = $1",
            tribe_address
        )
        .fetch_one(tx.as_ref())
        .await;

        match result {
            Ok(value) => Ok(value.largest_lt),
            Err(e) => Err(e),
        }
    }
}

#[derive(sqlx::FromRow, Debug)]
pub struct TribesMan {
    pub address: String,
    pub network: i32,
    #[sqlx(rename = "walletPublicKey")]
    pub wallet_public_key: String,
    #[sqlx(rename = "walletNetwork")]
    pub wallet_network: i32,
    #[sqlx(rename = "tribeAddress")]
    pub tribe_address: String,
    #[sqlx(rename = "tribeNetwork")]
    pub tribe_network: i32,
    pub holdings: i32,
}

impl<'a> Database<'a> for TribesMan {
    async fn upsert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!("Insert Into \"Tribesman\" 
        (\"walletPublicKey\", \"tribeAddress\", \"walletNetwork\" , \"tribeNetwork\", \"address\", \"network\" , \"holdings\")
         Values($1,$2,$3,$4,$5,$6,$7)
             ON CONFLICT (\"address\", \"network\")
            DO UPDATE SET
        \"holdings\" = \"Tribesman\".\"holdings\" + $7
        ",
            self.wallet_public_key,
            self.tribe_address,
            self.wallet_network,
            self.tribe_network,
            self.address,
            self.network,
            self.holdings
    )
            .execute(tx.as_mut())
            .await
    }

    async fn insert(
        &self,
        tx: &mut sqlx::Transaction<'a, Postgres>,
    ) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
        sqlx::query!("Insert Into \"Tribesman\" 
        (\"walletPublicKey\", \"tribeAddress\", \"walletNetwork\" , \"tribeNetwork\", \"address\", \"network\" , \"holdings\")
         Values($1,$2,$3,$4,$5,$6,$7)
        ",
        self.wallet_public_key,
        self.tribe_address,
        self.wallet_network,
        self.tribe_network,
        self.address,
        self.network,
        self.holdings
    )
            .execute(tx.as_mut())
            .await
    }
}
