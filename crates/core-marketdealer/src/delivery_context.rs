//! PDB: `DeliveryInfo`, `DeliveryItemInfo`, `DeliveryContext`,
//! `DeliveryContextManager` (DeliveryContext.obj).

use std::collections::BTreeMap;

use contract::{EncodeError, WStr};
use proto::FieldSink;
use proto::fragment::FragmentPacket;

use crate::dealings::{MarketStatement, Participant};
use crate::sale_context::SaleItemInfo;

/// PDB: `DeliveryInfo::JobStatus`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JobStatus(pub i8);

#[allow(non_upper_case_globals, missing_docs)] // The PDB names are kept (STYLE R1).
impl JobStatus {
    pub const JOBSTATUS_INVALID_STATUS: Self = Self(0);
    pub const JOBSTATUS_DELIVERY_READY: Self = Self(1);
    pub const JOBSTATUS_RETRY_READY: Self = Self(2);
    pub const JOBSTATUS_REPORTING: Self = Self(3);
    pub const JOBSTATUS_REPORT_SUCCESS: Self = Self(4);
    pub const JOBSTATUS_PAWN_REMOVAL_SUCCESS: Self = Self(5);
    pub const JOBSTATUS_POST_REGISTRATION_SUCCESS: Self = Self(6);
    pub const JOBSTATUS_REPORT_FAILURE: Self = Self(7);
    pub const JOBSTATUS_PAWN_REMOVAL_FAILURE: Self = Self(8);
    pub const JOBSTATUS_POST_REGISTRATION_FAILURE: Self = Self(9);
    pub const JOBSTATUS_MAX: Self = Self(10);
}

/// PDB: `DeliveryInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeliveryInfo {
    /// PDB: `_deliveryId`.
    pub delivery_id: i64,
    /// PDB: `_deliveryReason`.
    pub delivery_reason: i8,
    /// PDB: `_saleId`.
    pub sale_id: i64,
    /// PDB: `_pawnId`.
    pub pawn_id: i64,
    /// PDB: `_pawnServiceId`.
    pub pawn_service_id: i64,
    /// PDB: `_pawnOwner`.
    pub pawn_owner: Participant,
    /// PDB: `_recipient`.
    pub recipient: Participant,
    /// PDB: `_marketStatement`.
    pub market_statement: MarketStatement,
    /// PDB: `_jobStatus`.
    pub job_status: JobStatus,
}

/// PDB: `DeliveryItemInfo`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeliveryItemInfo {
    /// PDB: `_itemType`.
    pub item_type: i8,
    /// PDB: `_itemCommonCategory`.
    pub item_common_category: i8,
    /// PDB: `_itemInstanceId`.
    pub item_instance_id: i64,
    /// PDB: `_itemDataId`.
    pub item_data_id: i32,
    /// PDB: `_itemLevel`.
    pub item_level: i16,
    /// PDB: `_itemAmount`.
    pub item_amount: i64,
    /// PDB: `_itemXmlData`.
    pub item_xml_data: String,
}

/// PDB: `DeliveryContext`. `_lock` is [`DeliveryContext::busy`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeliveryContext {
    /// PDB: `_lock`. `true` while a DB job of this delivery is in work.
    pub busy: bool,
    /// PDB: `_deliveryInfo`.
    pub delivery_info: DeliveryInfo,
    /// PDB: `_deliveryItemInfo`.
    pub delivery_item_info: DeliveryItemInfo,
    /// PDB: `_reportTime`. Seconds (`_time64`).
    pub report_time: i64,
}

/// PDB: the first literal of `DeliveryContext::ComposeReportPacket`.
/// ❓ The name of the constant.
pub const POST_TYPE: i8 = 1;
/// PDB: the second literal of `DeliveryContext::ComposeReportPacket`.
/// ❓ The name of the constant.
pub const SERVICE_WORLD_TYPE: i8 = 2;

impl DeliveryContext {
    /// PDB: `DeliveryContext::DeliveryContext(DeliveryInfo const&, SaleItemInfo const&)` (0x72a0).
    #[must_use]
    pub fn with_item(delivery_info: DeliveryInfo, sale_item_info: &SaleItemInfo) -> Self {
        Self {
            busy: false,
            delivery_info,
            delivery_item_info: DeliveryItemInfo {
                item_type: sale_item_info.item_type,
                item_common_category: sale_item_info.item_common_category,
                item_instance_id: sale_item_info.item_instance_id,
                item_data_id: sale_item_info.item_data_id,
                item_level: sale_item_info.item_level,
                item_amount: i64::from(sale_item_info.item_amount),
                item_xml_data: sale_item_info.item_xml_data.clone(),
            },
            report_time: 0,
        }
    }

    /// PDB: `DeliveryContext::DeliveryContext(DeliveryInfo const&, __int64)` (0x7370).
    #[must_use]
    pub fn with_money(delivery_info: DeliveryInfo, money_amount: i64) -> Self {
        Self {
            busy: false,
            delivery_info,
            delivery_item_info: DeliveryItemInfo {
                item_type: 1,
                item_common_category: 1,
                item_instance_id: 0,
                item_data_id: 0,
                item_level: 0,
                item_amount: money_amount,
                item_xml_data: String::new(),
            },
            report_time: 0,
        }
    }

    /// PDB: `DeliveryContext::ComposeReportPacket` (0x7420). C++ format of
    /// the fragment packet: `"hiqccqcqqhqhqsssQQqihqs"`.
    ///
    /// `texts` is a scratch buffer for the UTF-16LE bytes of one text.
    ///
    /// # Errors
    /// A field does not fit in a fragment.
    // LIFT: `proto` has no `MarketAgent` module, so there is no record type for this packet. The fields
    // go to the packet one by one, as `Packet::ComposeV` does.
    pub fn compose_report_packet(
        &self,
        packet: &mut FragmentPacket,
        texts: &mut Vec<u8>,
    ) -> Result<(), EncodeError> {
        let info = &self.delivery_info;
        packet.field(&info.delivery_id)?;
        packet.field(&POST_TYPE)?;
        packet.field(&info.delivery_reason)?;
        packet.field(&info.sale_id)?;
        packet.field(&SERVICE_WORLD_TYPE)?;
        packet.field(&info.pawn_id)?;
        packet.field(&info.pawn_service_id)?;
        packet.field(&info.pawn_owner.participant_wid)?;
        packet.field(&info.pawn_owner.participant_pc_id)?;
        packet.field(&info.recipient.participant_wid)?;
        packet.field(&info.recipient.participant_pc_id)?;
        text_field(packet, texts, &info.recipient.participant_name)?;
        text_field(packet, texts, &info.market_statement.statement_title)?;
        text_field(packet, texts, &info.market_statement.statement_body)?;
        let item = &self.delivery_item_info;
        // PDB: `FreeSize() <= 2 * (wcslen(xml) + 1) + 24` starts a new fragment.
        let need = 2 * (item.item_xml_data.encode_utf16().count() + 1) + 24;
        if packet.free_size() <= need {
            packet.allocate();
        }
        packet.field(&item.item_type)?;
        packet.field(&item.item_common_category)?;
        packet.field(&item.item_instance_id)?;
        packet.field(&item.item_data_id)?;
        packet.field(&item.item_level)?;
        packet.field(&item.item_amount)?;
        text_field(packet, texts, &item.item_xml_data)
    }
}

/// LIFT: no PDB name. Writes one text (format `s`) to the packet. Inlined in `Packet::ComposeV`.
fn text_field(packet: &mut FragmentPacket, texts: &mut Vec<u8>, text: &str) -> Result<(), EncodeError> {
    texts.clear();
    texts.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    // The length of `texts` is even, so `from_bytes` gives a value.
    WStr::from_bytes(texts).map_or(Err(EncodeError::TooLong), |text| packet.field(&text))
}

/// PDB: `DeliveryContextManager`. One map on the home shard.
#[derive(Debug, Default)]
pub struct DeliveryContextManager {
    container: BTreeMap<i64, DeliveryContext>,
}

impl DeliveryContextManager {
    /// PDB: `DeliveryContextManager::GetContext` (0x78a0).
    #[must_use]
    pub fn get_context(&self, delivery_id: i64) -> Option<&DeliveryContext> {
        if delivery_id <= 0 {
            return None;
        }
        self.container.get(&delivery_id)
    }

    /// LIFT: no PDB name. The mutable form of `GetContext`.
    pub fn get_context_mut(&mut self, delivery_id: i64) -> Option<&mut DeliveryContext> {
        self.container.get_mut(&delivery_id)
    }

    /// PDB: `DeliveryContextManager::AddContext` (0x7b10). `false`: the id
    /// is not valid or the map has the id already.
    pub fn add_context(&mut self, delivery_context: DeliveryContext) -> bool {
        let delivery_id = delivery_context.delivery_info.delivery_id;
        if delivery_id <= 0 || self.container.contains_key(&delivery_id) {
            return false;
        }
        self.container.insert(delivery_id, delivery_context);
        true
    }

    /// PDB: `DeliveryContextManager::RemoveContext` (0x7d70).
    pub fn remove_context(&mut self, delivery_id: i64) -> Option<DeliveryContext> {
        self.container.remove(&delivery_id)
    }

    /// LIFT: no PDB name. The ids in map order (the loop of
    /// `DeliveryTimer::checkDelivery`, 0x8420).
    pub fn ids(&self) -> impl Iterator<Item = i64> + '_ {
        self.container.keys().copied()
    }

    /// PDB: `_contextCount`.
    #[must_use]
    pub fn context_count(&self) -> usize {
        self.container.len()
    }
}
