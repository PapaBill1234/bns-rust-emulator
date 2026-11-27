//! Post data and the post context table. C++ source: `PostContext.cpp`.

use std::collections::HashMap;

use contract::{Decode, Reader};
use proto::fragment::repeat_count;
use proto::post_office::{PostOfficeAttachedItemInfo, PostOfficeRegisterPostReq};
use proto::post_office_service::PostOfficeServiceRegisterPostReq;

use crate::post_office_daemon::PostSource;

/// The largest count of UTF-16 units in a name. PDB: `PostInfo::_senderName` and the other name buffers.
pub const MAX_NAME_UNITS: usize = 32;
/// The largest count of units in a post title. PDB: `PostInfo::_postTitle`.
pub const MAX_TITLE_UNITS: usize = 64;
/// The largest count of units in a post message or an item XML text.
pub const MAX_TEXT_UNITS: usize = 1024;
/// The largest count of attached items. PDB: `PostContext::_attachedItemContext`.
pub const MAX_ATTACHED_ITEMS: usize = 10;

/// PDB: `PostInfo::_postStatus` values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PostStatus(pub i8);

impl PostStatus {
    /// The post is in the database and waits for delivery.
    pub const REGISTERED: Self = Self(1);
    /// The management port made the post ready for a retry.
    // ❓ The PDB has no name for value 2. `deliverPost` accepts 1 and 2.
    pub const RETRY_READY: Self = Self(2);
    /// The deliver relay is on its way.
    pub const DELIVERING: Self = Self(3);
    /// Delivered.
    pub const DELIVERY_SUCCESS: Self = Self(4);
    /// The cache daemon refused the post.
    pub const DELIVERY_FAILURE: Self = Self(5);
    /// The cache daemon gave fail reason 18; the C++ stores a success.
    pub const DELIVERY_SUCCESS_BY_FAILURE: Self = Self(6);
}

/// One attached item. PDB: `AttachedItemInfo`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct AttachedItemInfo {
    /// PDB: `_itemNo`. Index + 1.
    pub item_no: i8,
    /// PDB: `_itemType`. 1 money, 2 default, 3 custom.
    pub item_type: i8,
    /// PDB: `_itemCategory`.
    pub item_category: i8,
    /// PDB: `_itemInstanceId`.
    pub item_instance_id: i64,
    /// PDB: `_itemDataId`.
    pub item_data_id: i32,
    /// PDB: `_itemLevel`.
    pub item_level: i16,
    /// PDB: `_itemAmount`.
    pub item_amount: i64,
    /// PDB: `_itemXmlData`. UTF-16 units.
    pub item_xml_data: Vec<u16>,
}

impl AttachedItemInfo {
    /// Returns 0 when the item is valid, or the C++ error code 1..=5.
    ///
    /// PDB: `AttachedItemInfo::CheckValidityItemData` (PostOfficeDaemon 0x10fc0).
    #[must_use]
    pub fn check_validity_item_data(&self) -> i32 {
        if self.item_type >= 4 {
            return 1;
        }
        if self.item_category <= 0 || self.item_category >= 7 || self.item_amount <= 0 {
            return 1;
        }
        let has_xml = !self.item_xml_data.is_empty();
        match self.item_type {
            1 => {
                let bad = self.item_category != 1
                    || self.item_instance_id != 0
                    || self.item_data_id != 0
                    || self.item_level != 0
                    || has_xml;
                if bad { 2 } else { 0 }
            }
            2 | 3 => {
                let bad = self.item_category == 1
                    || self.item_instance_id == 0
                    || self.item_data_id == 0
                    || self.item_level <= 0;
                if bad || (self.item_type == 2 && has_xml) {
                    3
                } else if self.item_type == 3 && !has_xml {
                    4
                } else {
                    0
                }
            }
            _ => 5,
        }
    }

    /// Copies one item of a register request (`"QQqihqs"`).
    fn from_packet(item: &PostOfficeAttachedItemInfo<'_>, item_no: i8) -> Self {
        Self {
            item_no,
            item_type: item.item_type.cast_signed(),
            item_category: item.item_category.cast_signed(),
            item_instance_id: item.item_instance_id.cast_signed(),
            item_data_id: item.item_data_id,
            item_level: item.item_level,
            item_amount: item.item_amount,
            item_xml_data: item.item_xml_data.units().collect(),
        }
    }
}

/// One post with its items. PDB: `PostInfo` and `PostContext`.
///
/// `Default` gives the zero post with no item:
/// PDB: `PostInfo::PostInfo` (PostOfficeDaemon 0x11140).
/// PDB: `PostContext::PostContext` (PostOfficeDaemon 0x11510).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PostInfo {
    /// PDB: `_postId`.
    pub post_id: i64,
    /// PDB: `_invoiceId`.
    pub invoice_id: i64,
    /// PDB: `_postType`.
    pub post_type: i8,
    /// PDB: `_deliveryReason`.
    pub delivery_reason: i8,
    /// PDB: `_postHint`.
    pub post_hint: i64,
    /// PDB: `_reservedHint`.
    pub reserved_hint: [u8; 16],
    /// PDB: `_senderServiceType`.
    pub sender_service_type: i8,
    /// PDB: `_senderWid`.
    pub sender_wid: u16,
    /// PDB: `_senderPcId`.
    pub sender_pc_id: i64,
    /// PDB: `_senderAccountId`.
    pub sender_account_id: [u8; 16],
    /// PDB: `_senderWorldName`.
    pub sender_world_name: Vec<u16>,
    /// PDB: `_senderName`.
    pub sender_name: Vec<u16>,
    /// PDB: `_recipientWid`.
    pub recipient_wid: u16,
    /// PDB: `_recipientPcId`.
    pub recipient_pc_id: i64,
    /// PDB: `_recipientName`.
    pub recipient_name: Vec<u16>,
    /// PDB: `_postTitle`.
    pub post_title: Vec<u16>,
    /// PDB: `_postMessage`.
    pub post_message: Vec<u16>,
    /// PDB: `_postStatus`.
    pub post_status: PostStatus,
    /// PDB: `PostContext::_attachedItemContext`. At most 10 items.
    pub items: Vec<AttachedItemInfo>,
}

impl PostInfo {
    /// PDB: `PostInfo::CheckValidityPostData` (PostOfficeDaemon 0x11290).
    #[must_use]
    pub fn check_validity_post_data(&self) -> bool {
        if self.post_type >= 3 || self.delivery_reason <= 0 {
            return false;
        }
        if self.sender_service_type <= 0 || self.sender_service_type >= 8 {
            return false;
        }
        if self.sender_wid == 0
            || self.recipient_wid == 0
            || self.recipient_pc_id == 0
            || self.recipient_name.is_empty()
        {
            return false;
        }
        let has_account = self.sender_account_id != [0; 16];
        let world_name = !self.sender_world_name.is_empty();
        let name = !self.sender_name.is_empty();
        if self.sender_service_type == 3 {
            if self.invoice_id != 0 || self.sender_pc_id == 0 || !has_account || !world_name {
                return false;
            }
            return name;
        }
        if self.invoice_id == 0 {
            return false;
        }
        match self.sender_service_type {
            1 => {
                if self.delivery_reason >= 3
                    || self.post_hint == 0
                    || self.sender_pc_id != 0
                    || has_account
                    || world_name
                {
                    return false;
                }
                !name
            }
            2 => {
                if self.delivery_reason >= 8
                    || self.post_hint == 0
                    || self.sender_pc_id != 0
                    || has_account
                    || world_name
                    || name
                    || self.post_title.is_empty()
                {
                    return false;
                }
                !self.post_message.is_empty()
            }
            7 => {
                if self.delivery_reason >= 6 || self.sender_pc_id != 0 || has_account || world_name || name {
                    return false;
                }
                !self.post_message.is_empty()
            }
            _ => true,
        }
    }
}

/// Copies the post fields of a register request head. The two register packets have the same fields.
macro_rules! post_info_from_head {
    ($head:expr) => {{
        let head = $head;
        PostInfo {
            post_id: 0,
            invoice_id: head.invoice_id,
            post_type: head.post_type.cast_signed(),
            delivery_reason: head.delivery_reason.cast_signed(),
            post_hint: head.post_hint,
            reserved_hint: head.reserved_hint,
            sender_service_type: head.sender_service_type.cast_signed(),
            sender_wid: head.sender_wid.cast_unsigned(),
            sender_pc_id: head.sender_pc_id.cast_signed(),
            sender_account_id: head.sender_account_id,
            sender_world_name: head.sender_world_name.units().collect(),
            sender_name: head.sender_name.units().collect(),
            recipient_wid: head.recipient_wid.cast_unsigned(),
            recipient_pc_id: head.recipient_pc_id.cast_signed(),
            recipient_name: head.recipient_name.units().collect(),
            post_title: head.post_title.units().collect(),
            post_message: head.post_message.units().collect(),
            post_status: PostStatus(0),
            items: Vec::new(),
        }
    }};
}

/// Why a register request is refused. Each handler maps it to its own fail reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterPostError {
    /// The packet or an item did not decode.
    Decompose,
    /// `postType <= 0` or `CheckValidityPostData` failed.
    PostData,
    /// More than 10 items.
    ItemCount,
    /// `CheckValidityItemData` gave this code (1..=5).
    Item(i32),
}

/// Reads a joined register request: `"hiqqQcqoQhqosshqsssCQQqihqs;"` with
/// the command and the size marker already removed. Returns the tid (0 if it did not
/// decode) and the post or the first error, in the C++ check order.
///
/// `source` selects the packet: `PostOffice_RegisterPostReqCmd` or `PostOfficeService_RegisterPostReqCmd`.
///
/// The decode part of `HandlePostOfficeServiceRegisterPostReq` (PostOfficeDaemon 0x20720) and
/// `HandlePostOfficeRegisterPostReq` (0x1aaa0).
pub fn decompose_register_post(
    source: PostSource,
    payload: &[u8],
) -> (u64, Result<Box<PostInfo>, RegisterPostError>) {
    // The tid is the first field. The fail reply needs it when a later field does not decode.
    let Ok(tid) = Reader::new(payload).u64() else {
        return (0, Err(RegisterPostError::Decompose));
    };
    (tid, decompose_post(source, &mut Reader::new(payload)))
}

fn decompose_post(source: PostSource, r: &mut Reader<'_>) -> Result<Box<PostInfo>, RegisterPostError> {
    let post = match source {
        PostSource::Agent => PostOfficeRegisterPostReq::decode(r).map(|head| post_info_from_head!(head)),
        PostSource::World => {
            PostOfficeServiceRegisterPostReq::decode(r).map(|head| post_info_from_head!(head))
        }
    };
    let mut post = Box::new(post.map_err(|_| RegisterPostError::Decompose)?);
    // The C++ checks the post data before it reads the item count.
    if post.post_type <= 0 || !post.check_validity_post_data() {
        return Err(RegisterPostError::PostData);
    }
    // ❓ The C++ does not check the result of `PushRepeatCount`. The port refuses a short packet.
    let count = repeat_count(r).map_err(|_| RegisterPostError::Decompose)?;
    if usize::from(count) > MAX_ATTACHED_ITEMS {
        return Err(RegisterPostError::ItemCount);
    }
    for i in 0..count {
        let item_no = i8::try_from(i + 1).unwrap_or(i8::MAX);
        let item = PostOfficeAttachedItemInfo::decode(r).map_err(|_| RegisterPostError::Decompose)?;
        let item = AttachedItemInfo::from_packet(&item, item_no);
        let code = if item.item_type <= 0 {
            1
        } else {
            item.check_validity_item_data()
        };
        if code != 0 {
            return Err(RegisterPostError::Item(code));
        }
        post.items.push(item);
    }
    Ok(post)
}

/// The posts in memory of one shard. PDB: `PostContextManager`.
#[derive(Debug, Default)]
pub(crate) struct PostContextManager {
    contexts: HashMap<i64, Box<PostInfo>>,
}

impl PostContextManager {
    /// PDB: `PostContextManager::AddContext`. Returns `false` on a duplicate.
    pub(crate) fn add_context(&mut self, post: Box<PostInfo>) -> bool {
        if self.contexts.contains_key(&post.post_id) {
            return false;
        }
        self.contexts.insert(post.post_id, post);
        true
    }

    /// PDB: `PostContextManager::GetContext`.
    pub(crate) fn get_context(&mut self, post_id: i64) -> Option<&mut PostInfo> {
        self.contexts.get_mut(&post_id).map(|b| &mut **b)
    }

    /// PDB: `PostContextManager::RemoveContext`.
    pub(crate) fn remove_context(&mut self, post_id: i64) -> bool {
        self.contexts.remove(&post_id).is_some()
    }

    pub(crate) fn contains(&self, post_id: i64) -> bool {
        self.contexts.contains_key(&post_id)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// A valid post of sender service type 7 with one money item.
    pub(crate) fn sample_post(recipient_wid: u16) -> PostInfo {
        PostInfo {
            invoice_id: 77,
            post_type: 1,
            delivery_reason: 1,
            sender_service_type: 7,
            sender_wid: 1010,
            recipient_wid,
            recipient_pc_id: 5,
            recipient_name: w("Bob"),
            post_title: w("Title"),
            post_message: w("Hello"),
            items: vec![money(1)],
            ..PostInfo::default()
        }
    }

    pub(crate) fn money(item_no: i8) -> AttachedItemInfo {
        AttachedItemInfo {
            item_no,
            item_type: 1,
            item_category: 1,
            item_amount: 100,
            ..Default::default()
        }
    }

    fn default_item() -> AttachedItemInfo {
        AttachedItemInfo {
            item_no: 1,
            item_type: 2,
            item_category: 2,
            item_instance_id: 9,
            item_data_id: 8,
            item_level: 1,
            item_amount: 1,
            item_xml_data: Vec::new(),
        }
    }

    #[test]
    fn check_validity_item_data_branches() {
        assert_eq!(money(1).check_validity_item_data(), 0);
        assert_eq!(
            AttachedItemInfo {
                item_type: 4,
                ..money(1)
            }
            .check_validity_item_data(),
            1
        );
        assert_eq!(
            AttachedItemInfo {
                item_category: 7,
                ..money(1)
            }
            .check_validity_item_data(),
            1
        );
        assert_eq!(
            AttachedItemInfo {
                item_amount: 0,
                ..money(1)
            }
            .check_validity_item_data(),
            1
        );
        assert_eq!(
            AttachedItemInfo {
                item_level: 1,
                ..money(1)
            }
            .check_validity_item_data(),
            2
        );
        assert_eq!(
            AttachedItemInfo {
                item_xml_data: w("x"),
                ..money(1)
            }
            .check_validity_item_data(),
            2
        );
        assert_eq!(default_item().check_validity_item_data(), 0);
        assert_eq!(
            AttachedItemInfo {
                item_category: 1,
                ..default_item()
            }
            .check_validity_item_data(),
            3
        );
        assert_eq!(
            AttachedItemInfo {
                item_xml_data: w("x"),
                ..default_item()
            }
            .check_validity_item_data(),
            3
        );
        let custom = AttachedItemInfo {
            item_type: 3,
            item_xml_data: w("<a/>"),
            ..default_item()
        };
        assert_eq!(custom.check_validity_item_data(), 0);
        assert_eq!(
            AttachedItemInfo {
                item_xml_data: Vec::new(),
                ..custom.clone()
            }
            .check_validity_item_data(),
            4
        );
        assert_eq!(
            AttachedItemInfo {
                item_level: 0,
                ..custom
            }
            .check_validity_item_data(),
            3
        );
        assert_eq!(
            AttachedItemInfo {
                item_type: 0,
                ..money(1)
            }
            .check_validity_item_data(),
            5
        );
    }

    #[test]
    fn check_validity_post_data_branches() {
        let p = sample_post(1020);
        assert!(p.check_validity_post_data());
        assert!(
            !PostInfo {
                post_type: 3,
                ..p.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                delivery_reason: 0,
                ..p.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                sender_service_type: 8,
                ..p.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                recipient_name: Vec::new(),
                ..p.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                invoice_id: 0,
                ..p.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                delivery_reason: 6,
                ..p.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                post_message: Vec::new(),
                ..p.clone()
            }
            .check_validity_post_data()
        );
        // Type 3: a character sends the post.
        let pc = PostInfo {
            sender_service_type: 3,
            invoice_id: 0,
            sender_pc_id: 4,
            sender_account_id: [1; 16],
            sender_world_name: w("World"),
            sender_name: w("Ann"),
            ..p.clone()
        };
        assert!(pc.check_validity_post_data());
        assert!(
            !PostInfo {
                invoice_id: 1,
                ..pc.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                sender_account_id: [0; 16],
                ..pc.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                sender_name: Vec::new(),
                ..pc
            }
            .check_validity_post_data()
        );
        // Type 1 and type 2.
        let t1 = PostInfo {
            sender_service_type: 1,
            post_hint: 3,
            ..p.clone()
        };
        assert!(t1.check_validity_post_data());
        assert!(
            !PostInfo {
                post_hint: 0,
                ..t1.clone()
            }
            .check_validity_post_data()
        );
        assert!(
            !PostInfo {
                delivery_reason: 3,
                ..t1.clone()
            }
            .check_validity_post_data()
        );
        let t2 = PostInfo {
            sender_service_type: 2,
            delivery_reason: 7,
            ..t1
        };
        assert!(t2.check_validity_post_data());
        assert!(
            !PostInfo {
                post_title: Vec::new(),
                ..t2
            }
            .check_validity_post_data()
        );
        // Other types have no more rules.
        assert!(
            PostInfo {
                sender_service_type: 4,
                delivery_reason: 100,
                ..p
            }
            .check_validity_post_data()
        );
    }

    /// The UTF-16LE bytes of a text.
    pub(crate) fn wide(units: &[u16]) -> Vec<u8> {
        units.iter().flat_map(|u| u.to_le_bytes()).collect()
    }

    /// A joined register request (the fields after `"hi"`): the head and the items.
    /// The two register packets have the same bytes.
    pub(crate) fn request_bytes(post: &PostInfo, tid: u64) -> Vec<u8> {
        use contract::{WStr, Writer};
        use proto::Fields;

        let texts = [
            wide(&post.sender_world_name),
            wide(&post.sender_name),
            wide(&post.recipient_name),
            wide(&post.post_title),
            wide(&post.post_message),
        ];
        let text = |i: usize| WStr::from_bytes(&texts[i]).unwrap();
        let head = PostOfficeRegisterPostReq {
            tid: tid.cast_signed(),
            invoice_id: post.invoice_id,
            post_type: post.post_type.cast_unsigned(),
            delivery_reason: post.delivery_reason.cast_unsigned(),
            post_hint: post.post_hint,
            reserved_hint: post.reserved_hint,
            sender_service_type: post.sender_service_type.cast_unsigned(),
            sender_wid: post.sender_wid.cast_signed(),
            sender_pc_id: post.sender_pc_id.cast_unsigned(),
            sender_account_id: post.sender_account_id,
            sender_world_name: text(0),
            sender_name: text(1),
            recipient_wid: post.recipient_wid.cast_signed(),
            recipient_pc_id: post.recipient_pc_id.cast_unsigned(),
            recipient_name: text(2),
            post_title: text(3),
            post_message: text(4),
        };
        let mut buf = Vec::new();
        let mut w = Writer::new(&mut buf, 1 << 20);
        head.fields(&mut w).unwrap();
        w.u16(u16::try_from(post.items.len()).unwrap()).unwrap();
        for item in &post.items {
            let xml = wide(&item.item_xml_data);
            PostOfficeAttachedItemInfo {
                item_type: item.item_type.cast_unsigned(),
                item_category: item.item_category.cast_unsigned(),
                item_instance_id: item.item_instance_id.cast_unsigned(),
                item_data_id: item.item_data_id,
                item_level: item.item_level,
                item_amount: item.item_amount,
                item_xml_data: WStr::from_bytes(&xml).unwrap(),
            }
            .fields(&mut w)
            .unwrap();
        }
        buf
    }

    #[test]
    fn decompose_register_post_branches() {
        let p = sample_post(1020);
        let (tid, got) = decompose_register_post(PostSource::Agent, &request_bytes(&p, 42));
        assert_eq!(tid, 42);
        assert_eq!(*got.unwrap(), p);
        assert_eq!(
            decompose_register_post(PostSource::Agent, &[1, 2]),
            (0, Err(RegisterPostError::Decompose))
        );
        let bytes = request_bytes(&p, 42);
        assert_eq!(
            decompose_register_post(PostSource::Agent, &bytes[..20]),
            (42, Err(RegisterPostError::Decompose))
        );
        assert_eq!(
            decompose_register_post(PostSource::Agent, &bytes[..bytes.len() - 3]).1,
            Err(RegisterPostError::Decompose)
        );
        let bad = PostInfo {
            post_type: 0,
            ..p.clone()
        };
        assert_eq!(
            decompose_register_post(PostSource::Agent, &request_bytes(&bad, 1)).1,
            Err(RegisterPostError::PostData)
        );
        let many = PostInfo {
            items: (1..=11).map(money).collect(),
            ..p.clone()
        };
        assert_eq!(
            decompose_register_post(PostSource::Agent, &request_bytes(&many, 1)).1,
            Err(RegisterPostError::ItemCount)
        );
        let ten = PostInfo {
            items: (1..=10).map(money).collect(),
            ..p.clone()
        };
        assert!(
            decompose_register_post(PostSource::Agent, &request_bytes(&ten, 1))
                .1
                .is_ok()
        );
        let item0 = PostInfo {
            items: vec![AttachedItemInfo {
                item_type: 0,
                ..money(1)
            }],
            ..p.clone()
        };
        assert_eq!(
            decompose_register_post(PostSource::Agent, &request_bytes(&item0, 1)).1,
            Err(RegisterPostError::Item(1))
        );
        let item2 = PostInfo {
            items: vec![AttachedItemInfo {
                item_level: 3,
                ..money(1)
            }],
            ..p
        };
        assert_eq!(
            decompose_register_post(PostSource::Agent, &request_bytes(&item2, 1)).1,
            Err(RegisterPostError::Item(2))
        );
    }
}
