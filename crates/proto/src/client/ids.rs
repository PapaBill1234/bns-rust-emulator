//! Content ids: integer newtypes, not closed enums.
//!
//! Content (races, jobs, zones, items, worlds) comes from data tables. A
//! client build and the 2019 server can know different sets. A newtype keeps the
//! kinds apart and keeps each set open. `ClientCaps` tells which ids a client knows.
//!
//! Each width comes from a field of `proto::lobby_gate`, `proto::lobby_lobby_gate`
//! or the C++ lift. The doc line of each type names the source.
// LIFT: no PDB name for the types of this file. The C++ uses plain integers.

macro_rules! content_id {
    ($(#[$m:meta])* $name:ident($t:ty)) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub $t);

        impl From<$t> for $name {
            #[inline]
            fn from(v: $t) -> Self {
                Self(v)
            }
        }
    };
}

content_id! {
    /// A race id. Source: `FsdShowcaseRecord::race` (C++ `char`, bns-lift
    /// `src/Server/LobbyDaemon/FsdShowcaseRecord.h`). Format `c` reads a `u8`.
    // ❓ The C++ `char` is signed. The race values are small, so `u8` is the same on the wire.
    RaceId(u8)
}

content_id! {
    /// A sex id. Source: `FsdShowcaseRecord::sex` (C++ `char`, same file as [`RaceId`]).
    SexId(u8)
}

content_id! {
    /// A job (class) id. Source: `Character::DB::job` and `CreateCharacterOkParam::job`
    /// (C++ `short`, bns-lift `src/Server/LobbyDaemon/Character.h`, `LobbyJobParams.h`).
    // ❓ `FsdShowcaseRecord::job` is a C++ `char`. The port takes the wider `short`.
    JobId(i16)
}

content_id! {
    /// A world (server) id. Source: `LobbyGateGetWorldInfoListOkItem::world_id`,
    /// `LobbyGateGetCharacterInfoListOkItem::world_id` and
    /// `LobbyLobbyGateWorldInfo::world_id` (format `h`).
    WorldId(i16)
}

content_id! {
    /// A geo zone id. Source: `FsdShowcaseRecord::geo_zone` (C++ `int`).
    GeoZoneId(i32)
}

content_id! {
    /// An item data id (the item kind, not one item instance). Source:
    /// `LobbyGateListGoodsOkGoodsItem::item_data_id`, `LobbyGateLobbyServiceItem::data_id`
    /// and `lobby_lobby_gate` `item_id` (format `i`).
    ItemId(i32)
}

content_id! {
    /// A goods id of the account inventory. Source: `LobbyGateListGoodsOkGoods::goods_id`
    /// and `LobbyGateTakeGoodsOk::goods_id` (format `q`).
    // ❓ It is not known if a goods id names a shop entry (content) or one delivery (instance).
    GoodsId(u64)
}
