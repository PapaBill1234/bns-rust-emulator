//! `AuctionEscrow.cpp`: the XML text of the auction post messages.
//!
//! The post office gets the text in a post. The callers (the NP auction deliver request and the escrow rollback
//! job) are not ported yet.

use crate::cli_session::LobbyError;

/// PDB: `LOBERR_INSUFFICIENT_BUFFER`.
// LIFT: the value is in `CliSession.h` of the lift. `cli_session::LobbyError` does not have it yet.
pub const LOBERR_INSUFFICIENT_BUFFER: LobbyError = LobbyError(22);

/// PDB: `StsMsgLib::_StsMsgRequestGameAuctionDeliver::AuctionEventType`.
pub mod auction_event_type {
    /// PDB: `AUCTIONEVENTTYPE_SUCCESS`.
    pub const SUCCESS: i32 = 1;
    /// PDB: `AUCTIONEVENTTYPE_EXPIRED`.
    pub const EXPIRED: i32 = 2;
    /// PDB: `AUCTIONEVENTTYPE_CANCELED`.
    pub const CANCELED: i32 = 3;
    /// PDB: `AUCTIONEVENTTYPE_BIDFAIL`.
    pub const BIDFAIL: i32 = 4;
}

/// PDB: `StsMsgLib::_StsMsgRequestGameAuctionDeliver::AuctionUserType`.
pub mod auction_user_type {
    /// PDB: `AUCTIONUSERTYPE_SELLER`.
    pub const SELLER: i32 = 1;
    /// PDB: `AUCTIONUSERTYPE_BUYER`.
    pub const BUYER: i32 = 2;
}

/// The fields of `StsMsgLib::_StsMsgRequestGameAuctionDeliver` that `GetDeliveryPostMessage` reads.
// LIFT: the C++ gives the full request. The function reads only these fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AuctionDeliver {
    /// PDB: `AuctionMessage.eAuctionEventType`.
    pub event_type: i32,
    /// PDB: `AuctionMessage.eAuctionUserType`.
    pub user_type: i32,
    /// PDB: `AuctionMessage.nQuantity`.
    pub quantity: i64,
    /// PDB: `AuctionMessage.nSalePrice`.
    pub sale_price: i64,
    /// PDB: `AuctionMessage.nBidPrice`.
    pub bid_price: i64,
    /// PDB: `AuctionMessage.nCurrencyFee`.
    pub currency_fee: i64,
    /// PDB: `AuctionMessage.tRegistered`.
    pub registered: i64,
    /// PDB: `pDeliveryItem->nQuantity` of the first item. `None` when `nDeliveryItemCount <= 0` or the list is null.
    pub delivery_item_quantity: Option<i64>,
}

/// LIFT: the `__xmlbuf` / `end` pair of the C++ (`__printXml`, LobbyDaemon 0x135e0, and the inline literal copies).
/// Each write needs room for the text and the terminating zero.
struct XmlBuf {
    text: String,
    cap: usize,
}

impl XmlBuf {
    fn push(&mut self, part: &str) -> Result<(), LobbyError> {
        // The text is ASCII. So the byte count is the word count.
        if self.cap.saturating_sub(self.text.len()) < part.len().saturating_add(1) {
            return Err(LOBERR_INSUFFICIENT_BUFFER);
        }
        self.text.push_str(part);
        Ok(())
    }

    fn package(&mut self, amount: i64) -> Result<(), LobbyError> {
        self.push(&format!(
            "<Package><Item ID=\"0\" LV=\"0\" Amount=\"{amount}\"/></Package>"
        ))
    }

    fn price(&mut self, sale: u64, bid: u64) -> Result<(), LobbyError> {
        self.push(&format!("<Price Sale=\"{sale}\" Bid=\"{bid}\"/>"))
    }

    fn fee(&mut self, currency: u64) -> Result<(), LobbyError> {
        self.push(&format!("<Fee Currency=\"{currency}\" GameItem=\"0\"/>"))
    }
}

/// PDB: `AuctionEscrow::GetDeliveryPostMessage` (LobbyDaemon 0x13630).
///
/// `bufsize_in_words` is the size of the C++ buffer with the terminating zero (1025 at the C++ call site).
///
/// PARITY: a success event with a user type that is not seller or buyer gives `LOBERR_INSUFFICIENT_BUFFER`, as
/// in C++: the C++ sets that error before the check.
pub fn get_delivery_post_message(
    param: &AuctionDeliver,
    bufsize_in_words: i32,
) -> Result<String, LobbyError> {
    let Some(cap) = usize::try_from(bufsize_in_words).ok().filter(|&c| c > 0) else {
        tracing::error!("[auction-escrow], get delivery post message fail; invalid param");
        return Err(LobbyError::LOBERR_INVALID_PARAMETER);
    };
    let success = param.event_type == auction_event_type::SUCCESS;
    if success {
        if param.user_type != auction_user_type::SELLER && param.user_type != auction_user_type::BUYER {
            return Err(LOBERR_INSUFFICIENT_BUFFER);
        }
    } else if param.event_type != auction_event_type::EXPIRED
        && param.event_type != auction_event_type::CANCELED
    {
        return Err(LobbyError::LOBERR_INVALID_PARAMETER);
    }
    let mut x = XmlBuf {
        text: String::new(),
        cap,
    };
    x.push("<Auction>")?;
    x.package(param.quantity)?;
    // PDB: the C++ prints the signed prices with `%I64u`.
    if success {
        x.price(param.sale_price.cast_unsigned(), param.bid_price.cast_unsigned())?;
        x.fee(param.currency_fee.cast_unsigned())?;
    } else {
        x.price(param.sale_price.cast_unsigned(), 0)?;
        x.fee(0)?;
    }
    if success && param.user_type == auction_user_type::SELLER {
        let income = param
            .sale_price
            .cast_unsigned()
            .wrapping_sub(param.currency_fee.cast_unsigned());
        x.push("<Delivery")?;
        x.push(" Income=\"")?;
        x.push(&income.to_string())?;
    } else {
        let Some(quantity) = param.delivery_item_quantity else {
            return Err(LobbyError::LOBERR_INVALID_PARAMETER);
        };
        x.push("<Delivery")?;
        x.push(" GameItem=\"")?;
        x.push(&quantity.to_string())?;
    }
    x.push(&format!(
        "\"/><Time Registered=\"{}\"/></Auction>",
        param.registered.cast_unsigned()
    ))?;
    Ok(x.text)
}

/// PDB: `AuctionEscrow::GetRollbackEscrowPostMessage` (LobbyDaemon 0x14770).
///
/// `game_money_amount` is `LobbyDB::TryAuctionEscrowRollbackOutParam::gameMoneyAmount`. `bufsize_in_words` is as
/// in [`get_delivery_post_message`].
pub fn get_rollback_escrow_post_message(
    game_money_amount: i64,
    bufsize_in_words: i32,
) -> Result<String, LobbyError> {
    let Some(cap) = usize::try_from(bufsize_in_words).ok().filter(|&c| c > 0) else {
        tracing::error!("[auction-escrow], get rollback escrow post message fail; invalid param");
        return Err(LobbyError::LOBERR_INVALID_PARAMETER);
    };
    let mut x = XmlBuf {
        text: String::new(),
        cap,
    };
    x.push("<Auction>")?;
    x.package(game_money_amount)?;
    x.fee(0)?;
    x.push(&format!("<Delivery GameItem=\"{game_money_amount}\"/></Auction>"))?;
    Ok(x.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUF: i32 = 1025;

    fn deliver(event_type: i32, user_type: i32) -> AuctionDeliver {
        AuctionDeliver {
            event_type,
            user_type,
            quantity: 3,
            sale_price: 1000,
            bid_price: 900,
            currency_fee: 50,
            registered: 1_700_000_000,
            delivery_item_quantity: Some(7),
        }
    }

    const PACKAGE: &str = "<Package><Item ID=\"0\" LV=\"0\" Amount=\"3\"/></Package>";

    #[test]
    fn delivery_success_seller_gets_income() {
        let text = get_delivery_post_message(&deliver(1, 1), BUF);
        assert_eq!(
            text,
            Ok(format!(
                "<Auction>{PACKAGE}<Price Sale=\"1000\" Bid=\"900\"/><Fee Currency=\"50\" GameItem=\"0\"/>\
                 <Delivery Income=\"950\"/><Time Registered=\"1700000000\"/></Auction>"
            ))
        );
    }

    #[test]
    fn delivery_success_buyer_gets_item() {
        let text = get_delivery_post_message(&deliver(1, 2), BUF);
        assert_eq!(
            text,
            Ok(format!(
                "<Auction>{PACKAGE}<Price Sale=\"1000\" Bid=\"900\"/><Fee Currency=\"50\" GameItem=\"0\"/>\
                 <Delivery GameItem=\"7\"/><Time Registered=\"1700000000\"/></Auction>"
            ))
        );
    }

    #[test]
    fn delivery_expired_and_canceled_have_no_bid_and_no_fee() {
        for event in [2, 3] {
            let text = get_delivery_post_message(&deliver(event, 1), BUF);
            assert_eq!(
                text,
                Ok(format!(
                    "<Auction>{PACKAGE}<Price Sale=\"1000\" Bid=\"0\"/><Fee Currency=\"0\" GameItem=\"0\"/>\
                     <Delivery GameItem=\"7\"/><Time Registered=\"1700000000\"/></Auction>"
                ))
            );
        }
    }

    #[test]
    fn delivery_success_bad_user_type_gives_insufficient_buffer() {
        assert_eq!(
            get_delivery_post_message(&deliver(1, 0), BUF),
            Err(LOBERR_INSUFFICIENT_BUFFER)
        );
    }

    #[test]
    fn delivery_bad_event_type_gives_invalid_parameter() {
        for event in [0, 4] {
            assert_eq!(
                get_delivery_post_message(&deliver(event, 1), BUF),
                Err(LobbyError::LOBERR_INVALID_PARAMETER)
            );
        }
    }

    #[test]
    fn delivery_bad_buffer_size_gives_invalid_parameter() {
        assert_eq!(
            get_delivery_post_message(&deliver(1, 1), 0),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
    }

    #[test]
    fn delivery_with_no_item_gives_invalid_parameter() {
        let mut p = deliver(2, 1);
        p.delivery_item_quantity = None;
        assert_eq!(
            get_delivery_post_message(&p, BUF),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
    }

    #[test]
    fn delivery_small_buffer_gives_insufficient_buffer() {
        let full = get_delivery_post_message(&deliver(1, 1), BUF).unwrap_or_default();
        let exact = i32::try_from(full.len() + 1).unwrap_or(0);
        assert_eq!(get_delivery_post_message(&deliver(1, 1), exact), Ok(full));
        assert_eq!(
            get_delivery_post_message(&deliver(1, 1), exact - 1),
            Err(LOBERR_INSUFFICIENT_BUFFER)
        );
        // The buffer check comes before the item check.
        let mut p = deliver(2, 1);
        p.delivery_item_quantity = None;
        assert_eq!(get_delivery_post_message(&p, 5), Err(LOBERR_INSUFFICIENT_BUFFER));
    }

    #[test]
    fn delivery_prints_signed_values_as_unsigned() {
        let mut p = deliver(1, 1);
        p.sale_price = 10;
        p.currency_fee = 20;
        let text = get_delivery_post_message(&p, BUF).unwrap_or_default();
        assert!(text.contains("Income=\"18446744073709551606\""));
    }

    #[test]
    fn rollback_gives_package_fee_and_delivery() {
        assert_eq!(
            get_rollback_escrow_post_message(500, BUF),
            Ok(
                "<Auction><Package><Item ID=\"0\" LV=\"0\" Amount=\"500\"/></Package>\
                <Fee Currency=\"0\" GameItem=\"0\"/><Delivery GameItem=\"500\"/></Auction>"
                    .to_owned()
            )
        );
    }

    #[test]
    fn rollback_bad_or_small_buffer_fails() {
        assert_eq!(
            get_rollback_escrow_post_message(500, -1),
            Err(LobbyError::LOBERR_INVALID_PARAMETER)
        );
        assert_eq!(
            get_rollback_escrow_post_message(500, 10),
            Err(LOBERR_INSUFFICIENT_BUFFER)
        );
    }
}
