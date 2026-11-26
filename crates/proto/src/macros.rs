//! The declarative macros of this crate. `docs/style/proto.md` shows how to use them.

/// Declares the command id newtype of a module and `command_name`.
///
/// `commands` holds the wire commands. `limits` holds the range values and
/// the alias values of the PDB enum (`*_CMD_MIN`, `*_CMD_MAX`).
macro_rules! command_ids {
    (
        $(#[$m:meta])*
        pub struct $name:ident;
        commands { $( $c:ident = $v:literal, $pdb:literal; )* }
        limits { $( $lc:ident = $lv:literal, $lpdb:literal; )* }
    ) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u16);

        impl $name {
            $(
                #[doc = concat!("PDB: `", $pdb, "`.")]
                pub const $c: Self = Self($v);
            )*
            $(
                #[doc = concat!("PDB: `", $lpdb, "`. A range value, not a command.")]
                pub const $lc: Self = Self($lv);
            )*

            /// The PDB name of this command id.
            #[must_use]
            pub const fn name(self) -> Option<&'static str> {
                match self.0 {
                    $( $v => Some($pdb), )*
                    _ => None,
                }
            }
        }

        impl From<u16> for $name {
            #[inline]
            fn from(v: u16) -> Self {
                Self(v)
            }
        }

        /// The PDB name of a command id of this module, for logs.
        #[must_use]
        pub const fn command_name(cmd: u16) -> Option<&'static str> {
            $name(cmd).name()
        }
    };
}

/// Declares the fail-reason newtype of a module (STYLE R1).
///
/// `reasons` holds one name for each value. `aliases` holds the PDB values
/// that repeat a value (they have no entry in `name`).
macro_rules! fail_reasons {
    (
        $(#[$m:meta])*
        pub struct $name:ident;
        reasons { $( $c:ident = $v:literal; )* }
        aliases { $( $ac:ident = $av:literal; )* }
    ) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u16);

        impl $name {
            $(
                #[doc = concat!("PDB: `", stringify!($c), "`.")]
                pub const $c: Self = Self($v);
            )*
            $(
                #[doc = concat!("PDB: `", stringify!($ac), "`.")]
                pub const $ac: Self = Self($av);
            )*

            /// The PDB name of this fail reason.
            #[must_use]
            pub const fn name(self) -> Option<&'static str> {
                match self.0 {
                    $( $v => Some(stringify!($c)), )*
                    _ => None,
                }
            }
        }

        impl From<u16> for $name {
            #[inline]
            fn from(v: u16) -> Self {
                Self(v)
            }
        }

        /// Format `E` (and `h` at the old call sites): the reason as 16 bits.
        impl<'a> $crate::field::Field<'a> for $name {
            #[inline]
            fn put(&self, w: &mut ::contract::wire::Writer<'_>) -> Result<(), ::contract::wire::EncodeError> {
                w.u16(self.0).map(|_| ())
            }
            #[inline]
            fn get(r: &mut ::contract::wire::Reader<'a>) -> Result<Self, ::contract::wire::DecodeError> {
                r.u16().map(Self)
            }
        }
    };
}

/// Declares a group of fields with no command id: `Fields` + `Decode`.
///
/// Use it for the parts of a fragment packet (the head, one repeat item, the tail).
/// A record has no `Encode` impl. A fragment part must go through
/// `FragmentPacket::compose`, which can start a new frame between two fields.
macro_rules! record {
    (
        $(#[$m:meta])*
        pub struct $name:ident $(<$lt:lifetime>)? : $fmt:literal {
            $( $(#[$fm:meta])* pub $f:ident : $t:ty $([max $max:expr])? $([reserve $res:expr])? ),* $(,)?
        }
    ) => {
        record! {
            @def [concat!("C++ format: `\"", $fmt, "\"`.")]
            $(#[$m])*
            pub struct $name $(<$lt>)? : $fmt {
                $( $(#[$fm])* pub $f : $t $([max $max])? $([reserve $res])? ),*
            }
        }
    };

    // The inner form. `$lead` is the first doc line.
    (
        @def [$lead:expr]
        $(#[$m:meta])*
        pub struct $name:ident $(<$lt:lifetime>)? : $fmt:literal {
            $( $(#[$fm:meta])* pub $f:ident : $t:ty $([max $max:expr])? $([reserve $res:expr])? ),* $(,)?
        }
    ) => {
        #[doc = $lead]
        #[doc = ""]
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $name $(<$lt>)? {
            $( $(#[$fm])* pub $f: $t, )*
        }

        impl $(<$lt>)? $crate::field::Fields for $name $(<$lt>)? {
            const FORMAT: &'static str = $fmt;

            #[allow(unused_variables)] // A record with no fields does not use the sink.
            fn fields<S: $crate::field::FieldSink>(
                &self,
                sink: &mut S,
            ) -> Result<(), ::contract::wire::EncodeError> {
                $( $( sink.reserve($res); )? sink.field(&self.$f)?; )*
                Ok(())
            }
        }

        record!(@decode $name [$($lt)?] { $( $f : $t $([max $max])? $([reserve $res])? ),* });
    };

    (@decode $name:ident [$lt:lifetime] { $( $f:ident : $t:ty $([max $max:expr])? $([reserve $res:expr])? ),* }) => {
        impl<$lt> ::contract::wire::Decode<$lt> for $name<$lt> {
            #[allow(unused_variables)] // A record with no fields does not use the reader.
            fn decode(
                r: &mut ::contract::wire::Reader<$lt>,
            ) -> Result<Self, ::contract::wire::DecodeError> {
                $( let $f = record!(@get r, $t $(, $max)?); )*
                Ok(Self { $( $f, )* })
            }
        }
    };
    (@decode $name:ident [] { $( $f:ident : $t:ty $([max $max:expr])? $([reserve $res:expr])? ),* }) => {
        impl<'de> ::contract::wire::Decode<'de> for $name {
            #[allow(unused_variables)] // A record with no fields does not use the reader.
            fn decode(
                r: &mut ::contract::wire::Reader<'de>,
            ) -> Result<Self, ::contract::wire::DecodeError> {
                $( let $f = record!(@get r, $t $(, $max)?); )*
                Ok(Self { $( $f, )* })
            }
        }
    };

    (@get $r:ident, $t:ty) => {
        <$t as $crate::field::Field<'_>>::get($r)?
    };
    (@get $r:ident, $t:ty, $max:expr) => {
        <$t as $crate::field::Field<'_>>::get_max($r, $max)?
    };
}

/// Declares one packet: the struct, `Command`, `Encode`, `Decode` and `Fields` (STYLE R7).
///
/// ```text
/// packet! {
///     /// Fields: cmd, reason.
///     /// Site: `LobbyGatePacketHandler.cpp`, `HandleLobbyGate_ContentsRuleListReq` (send).
///     pub struct LobbyGateContentsRuleListFail: "LobbyGate_ContentsRuleListFailCmd"
///         = LobbyGateCommand::LOBBY_GATE_CONTENTS_RULE_LIST_FAIL_CMD, "hE" {
///         /// C++: `reason`.
///         pub reason: LobbyGateFailReason,
///     }
/// }
/// ```
///
/// The format string is the C++ string with the command `h`. A field can have
/// `[max N]` after the type: the size limit of the C++ receive buffer. A field
/// of a fragment part can have `[reserve N]`: the C++ send site starts a new
/// frame when less than N bytes are free (`FragmentPacket::reserve`).
macro_rules! packet {
    (
        $(#[$m:meta])*
        pub struct $name:ident $(<$lt:lifetime>)? : $pdb:literal = $cmd:expr, $fmt:literal {
            $( $(#[$fm:meta])* pub $f:ident : $t:ty $([max $max:expr])? $([reserve $res:expr])? ),* $(,)?
        }
    ) => {
        record! {
            @def [concat!("PDB: `", $pdb, "`. C++ format: `\"", $fmt, "\"`.")]
            $(#[$m])*
            pub struct $name $(<$lt>)? : $fmt {
                $( $(#[$fm])* pub $f : $t $([max $max])? $([reserve $res])? ),*
            }
        }

        impl $(<$lt>)? ::contract::wire::Command for $name $(<$lt>)? {
            const CMD: u16 = $cmd.0;
            const NAME: &'static str = $pdb;
        }

        impl $(<$lt>)? ::contract::wire::Encode for $name $(<$lt>)? {
            fn encode(
                &self,
                w: &mut ::contract::wire::Writer<'_>,
            ) -> Result<(), ::contract::wire::EncodeError> {
                $crate::field::Fields::fields(self, w)
            }
        }
    };
}

/// Declares the head of a fragment packet: a `record!` with a command id.
///
/// The type has `Command` but no `Encode`, so `Outbox::send` does not accept it.
/// Send it with `FragmentPacket`.
macro_rules! fragment_head {
    (
        $(#[$m:meta])*
        pub struct $name:ident $(<$lt:lifetime>)? : $pdb:literal = $cmd:expr, $fmt:literal {
            $( $(#[$fm:meta])* pub $f:ident : $t:ty $([max $max:expr])? $([reserve $res:expr])? ),* $(,)?
        }
    ) => {
        record! {
            @def [concat!("PDB: `", $pdb, "`. C++ format: `\"", $fmt, "\"` (a fragment packet).")]
            $(#[$m])*
            pub struct $name $(<$lt>)? : $fmt {
                $( $(#[$fm])* pub $f : $t $([max $max])? $([reserve $res])? ),*
            }
        }

        impl $(<$lt>)? ::contract::wire::Command for $name $(<$lt>)? {
            const CMD: u16 = $cmd.0;
            const NAME: &'static str = $pdb;
        }
    };
}
