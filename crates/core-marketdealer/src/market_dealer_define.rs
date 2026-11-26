//! The enums of MarketDealerDaemon.
//!
//! Source: bns-lift `src/Server/Economy/MarketDealerDaemon/MarketDealerDefine.h`
//! and `src/Server/Packet/MarketManagerPacketCommand.h`. The lists are made
//! from the headers by a script. Each type is a newtype over the wire type,
//! so a peer value that has no name does not cause a panic.

/// PDB: `MarketDealerFailReason` (MarketDealerDaemon PDB). Wire: `E` (2 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerFailReason(pub u16);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketDealerFailReason {
    /// PDB: `MARKETDEALER_NO_ERROR`.
    pub const MARKETDEALER_NO_ERROR: Self = Self(0);
    /// PDB: `MARKETDEALER_UNKNOWN_ERROR`.
    pub const MARKETDEALER_UNKNOWN_ERROR: Self = Self(1);
    /// PDB: `MARKETDEALER_SYSTEM_ERROR`.
    pub const MARKETDEALER_SYSTEM_ERROR: Self = Self(2);
    /// PDB: `MARKETDEALER_DB_ERROR`.
    pub const MARKETDEALER_DB_ERROR: Self = Self(3);
    /// PDB: `MARKETDEALER_HELLOFAIL_INVALID_CONNECTION_TYPE`.
    pub const MARKETDEALER_HELLOFAIL_INVALID_CONNECTION_TYPE: Self = Self(4);
    /// PDB: `MARKETDEALER_HELLOFAIL_INVALID_PACKET_VERSION`.
    pub const MARKETDEALER_HELLOFAIL_INVALID_PACKET_VERSION: Self = Self(5);
    /// PDB: `MARKETDEALER_RETRIEVESALELISTFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_RETRIEVESALELISTFAIL_INVALID_PARAMETER: Self = Self(6);
    /// PDB: `MARKETDEALER_RETRIEVEBIDLISTFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_RETRIEVEBIDLISTFAIL_INVALID_PARAMETER: Self = Self(7);
    /// PDB: `MARKETDEALER_RETRIEVEBIDRANKSTATUSFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_RETRIEVEBIDRANKSTATUSFAIL_INVALID_PARAMETER: Self = Self(8);
    /// PDB: `MARKETDEALER_RESERVESALEFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_RESERVESALEFAIL_INVALID_PARAMETER: Self = Self(9);
    /// PDB: `MARKETDEALER_RESERVESALEFAIL_EXCEEDED_CONCURRENT_SALE_COUNT`.
    pub const MARKETDEALER_RESERVESALEFAIL_EXCEEDED_CONCURRENT_SALE_COUNT: Self = Self(10);
    /// PDB: `MARKETDEALER_RESERVESALEFAIL_EXCEEDED_ACCUMULATED_SALE_COUNT`.
    pub const MARKETDEALER_RESERVESALEFAIL_EXCEEDED_ACCUMULATED_SALE_COUNT: Self = Self(11);
    /// PDB: `MARKETDEALER_CANCELSALERESERVATIONFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_CANCELSALERESERVATIONFAIL_INVALID_PARAMETER: Self = Self(12);
    /// PDB: `MARKETDEALER_CANCELSALERESERVATIONFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_CANCELSALERESERVATIONFAIL_NO_SUCH_SALE: Self = Self(13);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_REGISTERSALEFAIL_INVALID_PARAMETER: Self = Self(14);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_REGISTERSALEFAIL_NO_SUCH_SALE: Self = Self(15);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_REGISTERSALEFAIL_PCID_IS_NOT_SAME: Self = Self(16);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_INVALID_ITEM_DATA`.
    pub const MARKETDEALER_REGISTERSALEFAIL_INVALID_ITEM_DATA: Self = Self(17);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_INVALID_MONEY_ITEM_DATA`.
    pub const MARKETDEALER_REGISTERSALEFAIL_INVALID_MONEY_ITEM_DATA: Self = Self(18);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_INVALID_DEFAULT_ITEM_DATA`.
    pub const MARKETDEALER_REGISTERSALEFAIL_INVALID_DEFAULT_ITEM_DATA: Self = Self(19);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_INVALID_CUSTOM_ITEM_DATA`.
    pub const MARKETDEALER_REGISTERSALEFAIL_INVALID_CUSTOM_ITEM_DATA: Self = Self(20);
    /// PDB: `MARKETDEALER_REGISTERSALEFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_REGISTERSALEFAIL_INVALID_SALE_STATUS: Self = Self(21);
    /// PDB: `MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_PARAMETER: Self = Self(22);
    /// PDB: `MARKETDEALER_UPDATESALEPRICEFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_UPDATESALEPRICEFAIL_NO_SUCH_SALE: Self = Self(23);
    /// PDB: `MARKETDEALER_UPDATESALEPRICEFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_UPDATESALEPRICEFAIL_PCID_IS_NOT_SAME: Self = Self(24);
    /// PDB: `MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_UPDATESALEPRICEFAIL_INVALID_SALE_STATUS: Self = Self(25);
    /// PDB: `MARKETDEALER_UPDATESALEPRICEFAIL_EXISTS_BID`.
    pub const MARKETDEALER_UPDATESALEPRICEFAIL_EXISTS_BID: Self = Self(26);
    /// PDB: `MARKETDEALER_ABANDONSALEFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_ABANDONSALEFAIL_INVALID_PARAMETER: Self = Self(27);
    /// PDB: `MARKETDEALER_ABANDONSALEFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_ABANDONSALEFAIL_NO_SUCH_SALE: Self = Self(28);
    /// PDB: `MARKETDEALER_ABANDONSALEFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_ABANDONSALEFAIL_PCID_IS_NOT_SAME: Self = Self(29);
    /// PDB: `MARKETDEALER_ABANDONSALEFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_ABANDONSALEFAIL_INVALID_SALE_STATUS: Self = Self(30);
    /// PDB: `MARKETDEALER_ABANDONSALEFAIL_EXISTS_BID`.
    pub const MARKETDEALER_ABANDONSALEFAIL_EXISTS_BID: Self = Self(31);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_RESERVEBIDFAIL_INVALID_PARAMETER: Self = Self(32);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_EXCEEDED_CONCURRENT_BID_COUNT`.
    pub const MARKETDEALER_RESERVEBIDFAIL_EXCEEDED_CONCURRENT_BID_COUNT: Self = Self(33);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_RESERVEBIDFAIL_NO_SUCH_SALE: Self = Self(34);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_SALE_TYPE_IS_NOT_AUCTION`.
    pub const MARKETDEALER_RESERVEBIDFAIL_SALE_TYPE_IS_NOT_AUCTION: Self = Self(35);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_SELLER_AND_BIDDER_ARE_SAME`.
    pub const MARKETDEALER_RESERVEBIDFAIL_SELLER_AND_BIDDER_ARE_SAME: Self = Self(36);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_RESERVEBIDFAIL_INVALID_SALE_STATUS: Self = Self(37);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_ALREADY_BID`.
    pub const MARKETDEALER_RESERVEBIDFAIL_ALREADY_BID: Self = Self(38);
    /// PDB: `MARKETDEALER_RESERVEBIDFAIL_INSUFFICIENT_BID_PRICE`.
    pub const MARKETDEALER_RESERVEBIDFAIL_INSUFFICIENT_BID_PRICE: Self = Self(39);
    /// PDB: `MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_PARAMETER: Self = Self(40);
    /// PDB: `MARKETDEALER_CANCELBIDRESERVATIONFAIL_NO_SUCH_BID`.
    pub const MARKETDEALER_CANCELBIDRESERVATIONFAIL_NO_SUCH_BID: Self = Self(41);
    /// PDB: `MARKETDEALER_CANCELBIDRESERVATIONFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_CANCELBIDRESERVATIONFAIL_PCID_IS_NOT_SAME: Self = Self(42);
    /// PDB: `MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_BID_STATUS`.
    pub const MARKETDEALER_CANCELBIDRESERVATIONFAIL_INVALID_BID_STATUS: Self = Self(43);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_REGISTERBIDFAIL_INVALID_PARAMETER: Self = Self(44);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_SALE: Self = Self(45);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_REGISTERBIDFAIL_INVALID_SALE_STATUS: Self = Self(46);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_BID`.
    pub const MARKETDEALER_REGISTERBIDFAIL_NO_SUCH_BID: Self = Self(47);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_SALE_ID_IS_NOT_SAME`.
    pub const MARKETDEALER_REGISTERBIDFAIL_SALE_ID_IS_NOT_SAME: Self = Self(48);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_REGISTERBIDFAIL_PCID_IS_NOT_SAME: Self = Self(49);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_INVALID_BID_STATUS`.
    pub const MARKETDEALER_REGISTERBIDFAIL_INVALID_BID_STATUS: Self = Self(50);
    /// PDB: `MARKETDEALER_REGISTERBIDFAIL_INSUFFICIENT_BID_PRICE`.
    pub const MARKETDEALER_REGISTERBIDFAIL_INSUFFICIENT_BID_PRICE: Self = Self(51);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_PARAMETER: Self = Self(52);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_SALE: Self = Self(53);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_SALE_STATUS: Self = Self(54);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_BID`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_NO_SUCH_BID: Self = Self(55);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_SALE_ID_IS_NOT_SAME`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_SALE_ID_IS_NOT_SAME: Self = Self(56);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_PCID_IS_NOT_SAME: Self = Self(57);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_BID_STATUS`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_INVALID_BID_STATUS: Self = Self(58);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_TOP_BIDDER`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_TOP_BIDDER: Self = Self(59);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_INSUFFICIENT_BID_PRICE`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_INSUFFICIENT_BID_PRICE: Self = Self(60);
    /// PDB: `MARKETDEALER_UPDATEBIDPRICEFAIL_MAX_DEALING_PRICE_EXCESS`.
    pub const MARKETDEALER_UPDATEBIDPRICEFAIL_MAX_DEALING_PRICE_EXCESS: Self = Self(61);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_ABANDONBIDFAIL_INVALID_PARAMETER: Self = Self(62);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_SALE: Self = Self(63);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_ABANDONBIDFAIL_INVALID_SALE_STATUS: Self = Self(64);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_BID`.
    pub const MARKETDEALER_ABANDONBIDFAIL_NO_SUCH_BID: Self = Self(65);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_SALE_ID_IS_NOT_SAME`.
    pub const MARKETDEALER_ABANDONBIDFAIL_SALE_ID_IS_NOT_SAME: Self = Self(66);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_ABANDONBIDFAIL_PCID_IS_NOT_SAME: Self = Self(67);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_INVALID_BID_STATUS`.
    pub const MARKETDEALER_ABANDONBIDFAIL_INVALID_BID_STATUS: Self = Self(68);
    /// PDB: `MARKETDEALER_ABANDONBIDFAIL_TOP_BIDDER`.
    pub const MARKETDEALER_ABANDONBIDFAIL_TOP_BIDDER: Self = Self(69);
    /// PDB: `MARKETDEALER_RESERVEPURCHASEFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_RESERVEPURCHASEFAIL_INVALID_PARAMETER: Self = Self(70);
    /// PDB: `MARKETDEALER_RESERVEPURCHASEFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_RESERVEPURCHASEFAIL_NO_SUCH_SALE: Self = Self(71);
    /// PDB: `MARKETDEALER_RESERVEPURCHASEFAIL_SALE_AND_PURCHASE_TYPE_DO_NOT_MATCH`.
    pub const MARKETDEALER_RESERVEPURCHASEFAIL_SALE_AND_PURCHASE_TYPE_DO_NOT_MATCH: Self = Self(72);
    /// PDB: `MARKETDEALER_RESERVEPURCHASEFAIL_SELLER_AND_PURCHASER_ARE_SAME`.
    pub const MARKETDEALER_RESERVEPURCHASEFAIL_SELLER_AND_PURCHASER_ARE_SAME: Self = Self(73);
    /// PDB: `MARKETDEALER_RESERVEPURCHASEFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_RESERVEPURCHASEFAIL_INVALID_SALE_STATUS: Self = Self(74);
    /// PDB: `MARKETDEALER_RESERVEPURCHASEFAIL_ALREADY_RESERVED_PURCHASER`.
    pub const MARKETDEALER_RESERVEPURCHASEFAIL_ALREADY_RESERVED_PURCHASER: Self = Self(75);
    /// PDB: `MARKETDEALER_RESERVEPURCHASEFAIL_INVALID_PURCHASE_PRICE`.
    pub const MARKETDEALER_RESERVEPURCHASEFAIL_INVALID_PURCHASE_PRICE: Self = Self(76);
    /// PDB: `MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_INVALID_PARAMETER: Self = Self(77);
    /// PDB: `MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_NO_SUCH_SALE: Self = Self(78);
    /// PDB: `MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_NO_SUCH_PURCHASE`.
    pub const MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_NO_SUCH_PURCHASE: Self = Self(79);
    /// PDB: `MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_PCID_IS_NOT_SAME: Self = Self(80);
    /// PDB: `MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_INVALID_PURCHASE_STATUS`.
    pub const MARKETDEALER_CANCELPURCHASERESERVATIONFAIL_INVALID_PURCHASE_STATUS: Self = Self(81);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_PARAMETER: Self = Self(82);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_NO_SUCH_SALE`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_NO_SUCH_SALE: Self = Self(83);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_SALE_STATUS`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_SALE_STATUS: Self = Self(84);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_NO_SUCH_PURCHASE`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_NO_SUCH_PURCHASE: Self = Self(85);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_SALE_ID_IS_NOT_SAME`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_SALE_ID_IS_NOT_SAME: Self = Self(86);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_PCID_IS_NOT_SAME: Self = Self(87);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_PURCHASE_STATUS`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_PURCHASE_STATUS: Self = Self(88);
    /// PDB: `MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_PURCHASE_PRICE`.
    pub const MARKETDEALER_REGISTERPURCHASEFAIL_INVALID_PURCHASE_PRICE: Self = Self(89);
    /// PDB: `MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_INVALID_PARAMETER: Self = Self(90);
    /// PDB: `MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_NO_SUCH_DELIVERY`.
    pub const MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_NO_SUCH_DELIVERY: Self = Self(91);
    /// PDB: `MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_INVALID_JOB_STATUS`.
    pub const MARKETDEALER_UPDATESTATUSTOREPORTSUCCESSFAIL_INVALID_JOB_STATUS: Self = Self(92);
    /// PDB: `MARKETDEALER_UPDATESTATUSTOPAWNREMOVALFAILUREFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATESTATUSTOPAWNREMOVALFAILUREFAIL_INVALID_PARAMETER: Self = Self(93);
    /// PDB: `MARKETDEALER_UPDATESTATUSTOPAWNREMOVALSUCCESSFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATESTATUSTOPAWNREMOVALSUCCESSFAIL_INVALID_PARAMETER: Self = Self(94);
    /// PDB: `MARKETDEALER_UPDATESTATUSTOPOSTREGISTRATIONFAILUREFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATESTATUSTOPOSTREGISTRATIONFAILUREFAIL_INVALID_PARAMETER: Self = Self(95);
    /// PDB: `MARKETDEALER_UPDATESTATUSTOPOSTREGISTRATIONSUCCESSFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATESTATUSTOPOSTREGISTRATIONSUCCESSFAIL_INVALID_PARAMETER: Self = Self(96);
    /// PDB: `MARKETDEALER_UPDATESTATUSTORETRYREADYFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_UPDATESTATUSTORETRYREADYFAIL_INVALID_PARAMETER: Self = Self(97);
    /// PDB: `MARKETDEALER_RETRIEVERESERVATIONLISTFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_RETRIEVERESERVATIONLISTFAIL_INVALID_PARAMETER: Self = Self(98);
    /// PDB: `MARKETDEALER_CANCELRESERVATIONLISTFAIL_INVALID_PARAMETER`.
    pub const MARKETDEALER_CANCELRESERVATIONLISTFAIL_INVALID_PARAMETER: Self = Self(99);
    /// PDB: `MARKETDEALER_GLOBAL_MAX`.
    pub const MARKETDEALER_GLOBAL_MAX: Self = Self(100);
}

/// PDB: `MarketDealerPacketCommand` (MarketDealerDaemon PDB). Command ids of
/// the agent port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerPacketCommand(pub u16);

#[allow(non_upper_case_globals)] // The PDB names are kept (STYLE R1).
impl MarketDealerPacketCommand {
    /// ❓ Not in the lifted header. The value 1 is in
    /// `AgentSessionHandler::PacketHandler` (0x3cd0). The name follows
    /// `MarketManager_HelloReqCmd`.
    pub const MarketDealer_HelloReqCmd: Self = Self(0x1);
    /// ❓ Not in the lifted header. The name and the value follow the manager list.
    pub const MarketDealer_HelloOkCmd: Self = Self(0x2);
    /// ❓ Not in the lifted header. The name and the value follow the manager list.
    pub const MarketDealer_HelloFailCmd: Self = Self(0x3);
    /// PDB: `MarketDealer_RetrieveSaleListReqCmd`.
    pub const MarketDealer_RetrieveSaleListReqCmd: Self = Self(0x4);
    /// PDB: `MarketDealer_RetrieveSaleListOkCmd`.
    pub const MarketDealer_RetrieveSaleListOkCmd: Self = Self(0x5);
    /// PDB: `MarketDealer_RetrieveSaleListFailCmd`.
    pub const MarketDealer_RetrieveSaleListFailCmd: Self = Self(0x6);
    /// PDB: `MarketDealer_RetrieveBidListReqCmd`.
    pub const MarketDealer_RetrieveBidListReqCmd: Self = Self(0x7);
    /// PDB: `MarketDealer_RetrieveBidListOkCmd`.
    pub const MarketDealer_RetrieveBidListOkCmd: Self = Self(0x8);
    /// PDB: `MarketDealer_RetrieveBidListFailCmd`.
    pub const MarketDealer_RetrieveBidListFailCmd: Self = Self(0x9);
    /// PDB: `MarketDealer_RetrieveBidRankStatusReqCmd`.
    pub const MarketDealer_RetrieveBidRankStatusReqCmd: Self = Self(0xA);
    /// PDB: `MarketDealer_RetrieveBidRankStatusOkCmd`.
    pub const MarketDealer_RetrieveBidRankStatusOkCmd: Self = Self(0xB);
    /// PDB: `MarketDealer_RetrieveBidRankStatusFailCmd`.
    pub const MarketDealer_RetrieveBidRankStatusFailCmd: Self = Self(0xC);
    /// PDB: `MarketDealer_ReserveSaleReqCmd`.
    pub const MarketDealer_ReserveSaleReqCmd: Self = Self(0xD);
    /// PDB: `MarketDealer_ReserveSaleOkCmd`.
    pub const MarketDealer_ReserveSaleOkCmd: Self = Self(0xE);
    /// PDB: `MarketDealer_ReserveSaleFailCmd`.
    pub const MarketDealer_ReserveSaleFailCmd: Self = Self(0xF);
    /// PDB: `MarketDealer_CancelSaleReservationReqCmd`.
    pub const MarketDealer_CancelSaleReservationReqCmd: Self = Self(0x10);
    /// PDB: `MarketDealer_CancelSaleReservationOkCmd`.
    pub const MarketDealer_CancelSaleReservationOkCmd: Self = Self(0x11);
    /// PDB: `MarketDealer_CancelSaleReservationFailCmd`.
    pub const MarketDealer_CancelSaleReservationFailCmd: Self = Self(0x12);
    /// PDB: `MarketDealer_RegisterSaleReqCmd`.
    pub const MarketDealer_RegisterSaleReqCmd: Self = Self(0x13);
    /// PDB: `MarketDealer_RegisterSaleOkCmd`.
    pub const MarketDealer_RegisterSaleOkCmd: Self = Self(0x14);
    /// PDB: `MarketDealer_RegisterSaleFailCmd`.
    pub const MarketDealer_RegisterSaleFailCmd: Self = Self(0x15);
    /// PDB: `MarketDealer_UpdateSalePriceReqCmd`.
    pub const MarketDealer_UpdateSalePriceReqCmd: Self = Self(0x16);
    /// PDB: `MarketDealer_UpdateSalePriceOkCmd`.
    pub const MarketDealer_UpdateSalePriceOkCmd: Self = Self(0x17);
    /// PDB: `MarketDealer_UpdateSalePriceFailCmd`.
    pub const MarketDealer_UpdateSalePriceFailCmd: Self = Self(0x18);
    /// PDB: `MarketDealer_AbandonSaleReqCmd`.
    pub const MarketDealer_AbandonSaleReqCmd: Self = Self(0x19);
    /// PDB: `MarketDealer_AbandonSaleOkCmd`.
    pub const MarketDealer_AbandonSaleOkCmd: Self = Self(0x1A);
    /// PDB: `MarketDealer_AbandonSaleFailCmd`.
    pub const MarketDealer_AbandonSaleFailCmd: Self = Self(0x1B);
    /// PDB: `MarketDealer_ReserveBidReqCmd`.
    pub const MarketDealer_ReserveBidReqCmd: Self = Self(0x1C);
    /// PDB: `MarketDealer_ReserveBidOkCmd`.
    pub const MarketDealer_ReserveBidOkCmd: Self = Self(0x1D);
    /// PDB: `MarketDealer_ReserveBidFailCmd`.
    pub const MarketDealer_ReserveBidFailCmd: Self = Self(0x1E);
    /// PDB: `MarketDealer_CancelBidReservationReqCmd`.
    pub const MarketDealer_CancelBidReservationReqCmd: Self = Self(0x1F);
    /// PDB: `MarketDealer_CancelBidReservationOkCmd`.
    pub const MarketDealer_CancelBidReservationOkCmd: Self = Self(0x20);
    /// PDB: `MarketDealer_CancelBidReservationFailCmd`.
    pub const MarketDealer_CancelBidReservationFailCmd: Self = Self(0x21);
    /// PDB: `MarketDealer_RegisterBidReqCmd`.
    pub const MarketDealer_RegisterBidReqCmd: Self = Self(0x22);
    /// PDB: `MarketDealer_RegisterBidOkCmd`.
    pub const MarketDealer_RegisterBidOkCmd: Self = Self(0x23);
    /// PDB: `MarketDealer_RegisterBidFailCmd`.
    pub const MarketDealer_RegisterBidFailCmd: Self = Self(0x24);
    /// PDB: `MarketDealer_UpdateBidPriceReqCmd`.
    pub const MarketDealer_UpdateBidPriceReqCmd: Self = Self(0x25);
    /// PDB: `MarketDealer_UpdateBidPriceOkCmd`.
    pub const MarketDealer_UpdateBidPriceOkCmd: Self = Self(0x26);
    /// PDB: `MarketDealer_UpdateBidPriceFailCmd`.
    pub const MarketDealer_UpdateBidPriceFailCmd: Self = Self(0x27);
    /// PDB: `MarketDealer_AbandonBidReqCmd`.
    pub const MarketDealer_AbandonBidReqCmd: Self = Self(0x28);
    /// PDB: `MarketDealer_AbandonBidOkCmd`.
    pub const MarketDealer_AbandonBidOkCmd: Self = Self(0x29);
    /// PDB: `MarketDealer_AbandonBidFailCmd`.
    pub const MarketDealer_AbandonBidFailCmd: Self = Self(0x2A);
    /// PDB: `MarketDealer_ReservePurchaseReqCmd`.
    pub const MarketDealer_ReservePurchaseReqCmd: Self = Self(0x2B);
    /// PDB: `MarketDealer_ReservePurchaseOkCmd`.
    pub const MarketDealer_ReservePurchaseOkCmd: Self = Self(0x2C);
    /// PDB: `MarketDealer_ReservePurchaseFailCmd`.
    pub const MarketDealer_ReservePurchaseFailCmd: Self = Self(0x2D);
    /// PDB: `MarketDealer_CancelPurchaseReservationReqCmd`.
    pub const MarketDealer_CancelPurchaseReservationReqCmd: Self = Self(0x2E);
    /// PDB: `MarketDealer_CancelPurchaseReservationOkCmd`.
    pub const MarketDealer_CancelPurchaseReservationOkCmd: Self = Self(0x2F);
    /// PDB: `MarketDealer_CancelPurchaseReservationFailCmd`.
    pub const MarketDealer_CancelPurchaseReservationFailCmd: Self = Self(0x30);
    /// PDB: `MarketDealer_RegisterPurchaseReqCmd`.
    pub const MarketDealer_RegisterPurchaseReqCmd: Self = Self(0x31);
    /// PDB: `MarketDealer_RegisterPurchaseOkCmd`.
    pub const MarketDealer_RegisterPurchaseOkCmd: Self = Self(0x32);
    /// PDB: `MarketDealer_RegisterPurchaseFailCmd`.
    pub const MarketDealer_RegisterPurchaseFailCmd: Self = Self(0x33);
    /// PDB: `MarketDealer_UpdateStatusToReportSuccessReqCmd`.
    pub const MarketDealer_UpdateStatusToReportSuccessReqCmd: Self = Self(0x34);
    /// PDB: `MarketDealer_UpdateStatusToReportSuccessOkCmd`.
    pub const MarketDealer_UpdateStatusToReportSuccessOkCmd: Self = Self(0x35);
    /// PDB: `MarketDealer_UpdateStatusToReportSuccessFailCmd`.
    pub const MarketDealer_UpdateStatusToReportSuccessFailCmd: Self = Self(0x36);
    /// PDB: `MarketDealer_UpdateStatusToPawnRemovalFailureReqCmd`.
    pub const MarketDealer_UpdateStatusToPawnRemovalFailureReqCmd: Self = Self(0x37);
    /// PDB: `MarketDealer_UpdateStatusToPawnRemovalFailureOkCmd`.
    pub const MarketDealer_UpdateStatusToPawnRemovalFailureOkCmd: Self = Self(0x38);
    /// PDB: `MarketDealer_UpdateStatusToPawnRemovalFailureFailCmd`.
    pub const MarketDealer_UpdateStatusToPawnRemovalFailureFailCmd: Self = Self(0x39);
    /// PDB: `MarketDealer_UpdateStatusToPawnRemovalSuccessReqCmd`.
    pub const MarketDealer_UpdateStatusToPawnRemovalSuccessReqCmd: Self = Self(0x3A);
    /// PDB: `MarketDealer_UpdateStatusToPawnRemovalSuccessOkCmd`.
    pub const MarketDealer_UpdateStatusToPawnRemovalSuccessOkCmd: Self = Self(0x3B);
    /// PDB: `MarketDealer_UpdateStatusToPawnRemovalSuccessFailCmd`.
    pub const MarketDealer_UpdateStatusToPawnRemovalSuccessFailCmd: Self = Self(0x3C);
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationFailureReqCmd`.
    pub const MarketDealer_UpdateStatusToPostRegistrationFailureReqCmd: Self = Self(0x3D);
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationFailureOkCmd`.
    pub const MarketDealer_UpdateStatusToPostRegistrationFailureOkCmd: Self = Self(0x3E);
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationFailureFailCmd`.
    pub const MarketDealer_UpdateStatusToPostRegistrationFailureFailCmd: Self = Self(0x3F);
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationSuccessReqCmd`.
    pub const MarketDealer_UpdateStatusToPostRegistrationSuccessReqCmd: Self = Self(0x40);
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationSuccessOkCmd`.
    pub const MarketDealer_UpdateStatusToPostRegistrationSuccessOkCmd: Self = Self(0x41);
    /// PDB: `MarketDealer_UpdateStatusToPostRegistrationSuccessFailCmd`.
    pub const MarketDealer_UpdateStatusToPostRegistrationSuccessFailCmd: Self = Self(0x42);
    /// PDB: `MarketDealer_UpdateStatusToRetryReadyReqCmd`.
    pub const MarketDealer_UpdateStatusToRetryReadyReqCmd: Self = Self(0x43);
    /// PDB: `MarketDealer_UpdateStatusToRetryReadyOkCmd`.
    pub const MarketDealer_UpdateStatusToRetryReadyOkCmd: Self = Self(0x44);
    /// PDB: `MarketDealer_UpdateStatusToRetryReadyFailCmd`.
    pub const MarketDealer_UpdateStatusToRetryReadyFailCmd: Self = Self(0x45);
    /// PDB: `MarketDealer_RetrieveReservationListReqCmd`.
    pub const MarketDealer_RetrieveReservationListReqCmd: Self = Self(0x46);
    /// PDB: `MarketDealer_RetrieveReservationListOkCmd`.
    pub const MarketDealer_RetrieveReservationListOkCmd: Self = Self(0x47);
    /// PDB: `MarketDealer_RetrieveReservationListFailCmd`.
    pub const MarketDealer_RetrieveReservationListFailCmd: Self = Self(0x48);
    /// PDB: `MarketDealer_CancelReservationListReqCmd`.
    pub const MarketDealer_CancelReservationListReqCmd: Self = Self(0x49);
    /// PDB: `MarketDealer_CancelReservationListOkCmd`.
    pub const MarketDealer_CancelReservationListOkCmd: Self = Self(0x4A);
    /// PDB: `MarketDealer_CancelReservationListFailCmd`.
    pub const MarketDealer_CancelReservationListFailCmd: Self = Self(0x4B);
    /// PDB: the size of `MarketDealerPacketServerSideHandlerList` (76).
    pub const MAX: u16 = 76;
}

/// PDB: `MarketManagerPacketCommand` (enum 0x3127). Command ids of the
/// manager port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketManagerPacketCommand(pub u16);

#[allow(non_upper_case_globals)] // The PDB names are kept (STYLE R1).
impl MarketManagerPacketCommand {
    /// PDB: `MarketManager_HelloReqCmd`.
    pub const MarketManager_HelloReqCmd: Self = Self(1);
    /// PDB: `MarketManager_HelloOkCmd`.
    pub const MarketManager_HelloOkCmd: Self = Self(2);
    /// PDB: `MarketManager_HelloFailCmd`.
    pub const MarketManager_HelloFailCmd: Self = Self(3);
    /// PDB: `MarketManager_SuspendSaleReqCmd`.
    pub const MarketManager_SuspendSaleReqCmd: Self = Self(4);
    /// PDB: `MarketManager_SuspendSaleOkCmd`.
    pub const MarketManager_SuspendSaleOkCmd: Self = Self(5);
    /// PDB: `MarketManager_SuspendSaleFailCmd`.
    pub const MarketManager_SuspendSaleFailCmd: Self = Self(6);
    /// PDB: `MarketManager_RetrySingleDeliveryFailureReqCmd`.
    pub const MarketManager_RetrySingleDeliveryFailureReqCmd: Self = Self(7);
    /// PDB: `MarketManager_RetrySingleDeliveryFailureOkCmd`.
    pub const MarketManager_RetrySingleDeliveryFailureOkCmd: Self = Self(8);
    /// PDB: `MarketManager_RetrySingleDeliveryFailureFailCmd`.
    pub const MarketManager_RetrySingleDeliveryFailureFailCmd: Self = Self(9);
    /// PDB: `MarketManager_RetryAllDeliveryFailureReqCmd`.
    pub const MarketManager_RetryAllDeliveryFailureReqCmd: Self = Self(10);
    /// PDB: `MarketManager_RetryAllDeliveryFailureOkCmd`.
    pub const MarketManager_RetryAllDeliveryFailureOkCmd: Self = Self(11);
    /// PDB: `MarketManager_RetryAllDeliveryFailureFailCmd`.
    pub const MarketManager_RetryAllDeliveryFailureFailCmd: Self = Self(12);
    /// PDB: `MarketManager_UpdateStatusToReportFailureReqCmd`.
    pub const MarketManager_UpdateStatusToReportFailureReqCmd: Self = Self(13);
    /// PDB: `MarketManager_UpdateStatusToReportFailureOkCmd`.
    pub const MarketManager_UpdateStatusToReportFailureOkCmd: Self = Self(14);
    /// PDB: `MarketManager_UpdateStatusToReportFailureFailCmd`.
    pub const MarketManager_UpdateStatusToReportFailureFailCmd: Self = Self(15);
    /// PDB: `MARKETMANAGER_CMD_MAX`.
    pub const MARKETMANAGER_CMD_MAX: Self = Self(16);
}

/// PDB: `MarketManagerFailReason`. Wire: `E` (2 bytes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketManagerFailReason(pub u16);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketManagerFailReason {
    /// PDB: `MARKETMANAGER_NO_ERROR`.
    pub const MARKETMANAGER_NO_ERROR: Self = Self(0);
    /// PDB: `MARKETMANAGER_UNKNOWN_ERROR`.
    pub const MARKETMANAGER_UNKNOWN_ERROR: Self = Self(1);
    /// PDB: `MARKETMANAGER_SYSTEM_ERROR`.
    pub const MARKETMANAGER_SYSTEM_ERROR: Self = Self(2);
    /// PDB: `MARKETMANAGER_DB_ERROR`.
    pub const MARKETMANAGER_DB_ERROR: Self = Self(3);
    /// PDB: `MARKETMANAGER_HELLOFAIL_INVALID_PACKET_VERSION`.
    pub const MARKETMANAGER_HELLOFAIL_INVALID_PACKET_VERSION: Self = Self(4);
    /// PDB: `MARKETMANAGER_SUSPENDSALEFAIL_INVALID_PARAMETER`.
    pub const MARKETMANAGER_SUSPENDSALEFAIL_INVALID_PARAMETER: Self = Self(5);
    /// PDB: `MARKETMANAGER_SUSPENDSALEFAIL_NO_SUCH_SALE`.
    pub const MARKETMANAGER_SUSPENDSALEFAIL_NO_SUCH_SALE: Self = Self(6);
    /// PDB: `MARKETMANAGER_SUSPENDSALEFAIL_INVALID_SALE_STATUS`.
    pub const MARKETMANAGER_SUSPENDSALEFAIL_INVALID_SALE_STATUS: Self = Self(7);
    /// PDB: `MARKETMANAGER_SUSPENDSALEFAIL_PCID_IS_NOT_SAME`.
    pub const MARKETMANAGER_SUSPENDSALEFAIL_PCID_IS_NOT_SAME: Self = Self(8);
    /// PDB: `MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_INVALID_PARAMETER`.
    pub const MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_INVALID_PARAMETER: Self = Self(9);
    /// PDB: `MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_ALIVE_CONTEXT`.
    pub const MARKETMANAGER_RETRYSINGLEDELIVERYFAILUREFAIL_ALIVE_CONTEXT: Self = Self(10);
    /// PDB: `MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_PARAMETER`.
    pub const MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_PARAMETER: Self = Self(11);
    /// PDB: `MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_JOB_STATUS`.
    pub const MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_INVALID_JOB_STATUS: Self = Self(12);
    /// PDB: `MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_SALE_ID_IS_NOT_SAME`.
    pub const MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_SALE_ID_IS_NOT_SAME: Self = Self(13);
    /// PDB: `MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_RECIPIENT_PCID_IS_NOT_SAME`.
    pub const MARKETMANAGER_UPDATESTATUSTOREPORTFAILUREFAIL_RECIPIENT_PCID_IS_NOT_SAME: Self = Self(14);
    /// PDB: `MARKETMANAGER_GLOBAL_MAX`.
    pub const MARKETMANAGER_GLOBAL_MAX: Self = Self(15);
}

/// PDB: `EconomyMarketDeliveryReason`. Wire and DB: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EconomyMarketDeliveryReason(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl EconomyMarketDeliveryReason {
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_INVALID_REASON`.
    pub const ECONOMY_MARKET_DELIVERYREASON_INVALID_REASON: Self = Self(0x0);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_SALE_TIMEOUT`.
    pub const ECONOMY_MARKET_DELIVERYREASON_SALE_TIMEOUT: Self = Self(0x1);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_SALE_SUCCESS`.
    pub const ECONOMY_MARKET_DELIVERYREASON_SALE_SUCCESS: Self = Self(0x2);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_SALE_ABANDONMENT`.
    pub const ECONOMY_MARKET_DELIVERYREASON_SALE_ABANDONMENT: Self = Self(0x3);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_PURCHASE_SUCCESS`.
    pub const ECONOMY_MARKET_DELIVERYREASON_PURCHASE_SUCCESS: Self = Self(0x4);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_BID_WINNER`.
    pub const ECONOMY_MARKET_DELIVERYREASON_BID_WINNER: Self = Self(0x5);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_BID_LOSER`.
    pub const ECONOMY_MARKET_DELIVERYREASON_BID_LOSER: Self = Self(0x6);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_BID_ABANDONMENT`.
    pub const ECONOMY_MARKET_DELIVERYREASON_BID_ABANDONMENT: Self = Self(0x7);
    /// PDB: `ECONOMY_MARKET_DELIVERYREASON_GLOBAL_MAX`.
    pub const ECONOMY_MARKET_DELIVERYREASON_GLOBAL_MAX: Self = Self(0x8);
}

/// PDB: `EconomySaleType`. Wire and DB: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EconomySaleType(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl EconomySaleType {
    /// PDB: `ECONOMY_SALETYPE_INVALID_TYPE`.
    pub const ECONOMY_SALETYPE_INVALID_TYPE: Self = Self(0x0);
    /// PDB: `ECONOMY_SALETYPE_AUCTION`.
    pub const ECONOMY_SALETYPE_AUCTION: Self = Self(0x1);
    /// PDB: `ECONOMY_SALETYPE_INSTANT_SALE`.
    pub const ECONOMY_SALETYPE_INSTANT_SALE: Self = Self(0x2);
    /// PDB: `ECONOMY_SALETYPE_GLOBAL_MAX`.
    pub const ECONOMY_SALETYPE_GLOBAL_MAX: Self = Self(0x3);
}

/// PDB: `MarketDealerBidRankStatus`. Wire: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerBidRankStatus(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketDealerBidRankStatus {
    pub const MARKETDEALER_BIDRANKSTATUS_INVALID_STATUS: Self = Self(0);
    pub const MARKETDEALER_BIDRANKSTATUS_NO_SUCH_SALE: Self = Self(1);
    pub const MARKETDEALER_BIDRANKSTATUS_TOP_BIDDER: Self = Self(2);
    pub const MARKETDEALER_BIDRANKSTATUS_NO_TOP_BIDDER: Self = Self(3);
}

/// PDB: `MarketDealerOrderType`. Wire: 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerOrderType(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketDealerOrderType {
    pub const MARKETDEALER_ORDERTYPE_INVALID_TYPE: Self = Self(0);
    pub const MARKETDEALER_ORDERTYPE_ASCENDING: Self = Self(1);
    pub const MARKETDEALER_ORDERTYPE_DESCENDING: Self = Self(2);
    pub const MARKETDEALER_ORDERTYPE_MAX_TYPE: Self = Self(3);
}

/// PDB: `MarketDealerSearchType`. Wire: 1 byte. "SERACH" is the PDB spelling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketDealerSearchType(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl MarketDealerSearchType {
    pub const MARKETDEALER_SEARCHTYPE_INVALID_TYPE: Self = Self(0);
    pub const MARKETDEALER_SEARCHTYPE_FIRST_SERACH: Self = Self(1);
    pub const MARKETDEALER_SEARCHTYPE_NEXT_SEARCH: Self = Self(2);
    pub const MARKETDEALER_SEARCHTYPE_PREV_SEARCH: Self = Self(3);
    pub const MARKETDEALER_SEARCHTYPE_MAX_TYPE: Self = Self(4);
}
