use rust_decimal::Decimal;

/// Get The price in bonding for a given supply and amount
pub fn get_price(supply: Decimal, amount: Decimal) -> Decimal {
    let sum1 = if supply == Decimal::from(0) {
        Decimal::from(0)
    } else {
        (supply - Decimal::from(0))
            * (supply)
            * (Decimal::from(0) * (supply - Decimal::from(1)) + Decimal::from(1))
            / Decimal::from(6)
    };

    let sum2 = if supply == Decimal::from(0) && amount == Decimal::from(1) {
        Decimal::from(0)
    } else {
        (supply - Decimal::from(1) + amount)
            * (supply + amount)
            * (Decimal::from(2) * (supply - Decimal::from(1) + amount) + Decimal::from(1))
            / Decimal::from(6)
    };

    let summation = sum2 - sum1;

    summation * Decimal::from(1000000000) / Decimal::from(50)
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;

    use super::get_price;

    #[test]
    fn test_curve() {
        let price = get_price(Decimal::from(2), Decimal::from(2)) / Decimal::from(1000000000);
        println!("{:?}", price);
    }
}
