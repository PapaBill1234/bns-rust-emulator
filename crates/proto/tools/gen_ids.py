#!/usr/bin/env python3
"""Writes src/<module>/ids.rs from the C++ enum headers of bns-lift.

Usage: tools/gen_ids.py <bns-lift/src/Server>

Run it from crates/proto. Then run `cargo fmt --all`.
The headers are the source. Do not edit an ids.rs file by hand.
"""
import posixpath
import re
import sys
from pathlib import Path

# module, header (below src/Server), command enum, fail-reason header, fail-reason enum
MODULES = [
    ("lobby_gate", "Packet/LobbyGatePacketCommand.h", "LobbyGateCommand", None, "LobbyGateFailReason"),
    ("lobby_lobby_gate", "Packet/LobbyLobbyGatePacketCommand.h", "LobbyLobbyGateMainPacketCommand", None,
     "LobbyLobbyGateFailReason"),
    ("cache_gate", "Packet/CacheGatePacketCommand.h", "CacheGatePacketCommand", None, "CacheGateFailReason"),
    ("cache_economy", "Packet/CacheEconomyPacketCommand.h", "CacheEconomyPacketCommand", None,
     "CacheEconomyFailReason"),
    ("post_office", "Packet/PostOfficePacketCommand.h", "PostOfficePacketCommand", None, "PostOfficeFailReason"),
    ("post_office_service", "Packet/PostOfficeServicePacketCommand.h", "PostOfficeServicePacketCommand", None,
     "PostOfficeServiceFailReason"),
    ("smart_coupon", "Packet/SmartCouponPacketCommand.h", "SmartCouponMainPacketCommand", None,
     "SmartCouponFailReason"),
    ("smart_coupon_manager", "Packet/SmartCouponManagerPacketCommand.h", "SmartCouponManagerPacketCommand", None,
     "SmartCouponManagerFailReason"),
    ("market_manager", "Packet/MarketManagerPacketCommand.h", "MarketManagerPacketCommand",
     "Economy/MarketDealerDaemon/MarketDealerDefine.h", "MarketManagerFailReason"),
    ("market_dealer", "Economy/MarketDealerDaemon/MarketDealerDefine.h", "MarketDealerPacketCommand", None,
     "MarketDealerFailReason"),
    ("lobby_manage", "../../include/pdb/LobbyDaemon/types.h", "LobbyManageMainPacketCommand", None,
     "LobbyManageFailReason"),
    ("lobby_game", "../../include/pdb/LobbyDaemon/types.h", "LobbyGameMainPacketCommand", None,
     "LobbyGameFailReason"),
    ("lobby_info_gate", "../../include/pdb/LobbyDaemon/types.h", "LobbyInfoGateMainPacketCommand", None,
     "LobbyInfoGateFailReason"),
]

# Commands that the lifted header does not have. module -> (note, [(name, value)]).
EXTRA_COMMANDS = {
    "market_dealer": (
        "The header does not have the three hello commands. The value 1 is in "
        "`AgentSessionHandler::PacketHandler` (0x3cd0). The names and the values 2 and 3 follow "
        "`MarketManagerPacketCommand`.",
        [("MarketDealer_HelloReqCmd", 1), ("MarketDealer_HelloOkCmd", 2), ("MarketDealer_HelloFailCmd", 3)],
    ),
}


def read_enum(path, name):
    text = path.read_text(encoding="utf-8")
    m = re.search(r"enum\s+" + name + r"\b[^{]*\{(.*?)\};", text, re.S)
    if m is None:
        sys.exit(f"{path}: enum {name} not found")
    out = []
    for line in m.group(1).splitlines():
        line = line.split("//")[0].strip()
        if not line:
            continue
        v = re.fullmatch(r"(\w+)\s*=\s*(0x[0-9A-Fa-f]+|\d+),?", line)
        if v is None:
            sys.exit(f"{path}: cannot read line: {line}")
        out.append((v.group(1), int(v.group(2), 0)))
    return out


def screaming(name):
    """LobbyGate_LoginWithNPTokenReqCmd -> LOBBY_GATE_LOGIN_WITH_NP_TOKEN_REQ_CMD."""
    s = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name)
    s = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1_\2", s)
    return s.upper()


def main():
    root = Path(sys.argv[1])
    for module, header, cmd_enum, reason_header, reason_enum in MODULES:
        cmds = read_enum(root / header, cmd_enum)
        note, extra = EXTRA_COMMANDS.get(module, (None, []))
        have = {name for name, _ in cmds}
        cmds = [c for c in extra if c[0] not in have] + cmds
        reasons = read_enum(root / (reason_header or header), reason_enum)
        o = []
        o.append(f"//! Command ids and fail reasons of `{module}`. Made by `tools/gen_ids.py`. Do not edit.")
        o.append("//!")
        o.append(f"//! Source: bns-lift `{posixpath.normpath('src/Server/' + header)}`"
                 + (f" and `src/Server/{reason_header}`." if reason_header else "."))
        if note:
            o.append("//!")
            o.append(f"//! \u2753 {note}")
        o.append("")
        o.append("command_ids! {")
        o.append(f"    /// PDB: `{cmd_enum}`. A command id on the wire.")
        o.append(f"    pub struct {cmd_enum};")
        o.append("    commands {")
        seen = set()
        limits = []
        for name, value in cmds:
            if name.upper() == name or value in seen:
                limits.append((name, value))
                continue
            seen.add(value)
            o.append(f"        {screaming(name)} = 0x{value:X}, \"{name}\";")
        o.append("    }")
        o.append("    limits {")
        for name, value in limits:
            o.append(f"        {screaming(name)} = 0x{value:X}, \"{name}\";")
        o.append("    }")
        o.append("}")
        o.append("")
        o.append("fail_reasons! {")
        o.append(f"    /// PDB: `{reason_enum}`. A fail reason on the wire (format `E`).")
        o.append(f"    pub struct {reason_enum};")
        o.append("    reasons {")
        seen = set()
        aliases = []
        for name, value in reasons:
            if value in seen:
                aliases.append((name, value))
                continue
            seen.add(value)
            o.append(f"        {name} = 0x{value:X};")
        o.append("    }")
        o.append("    aliases {")
        for name, value in aliases:
            o.append(f"        {name} = 0x{value:X};")
        o.append("    }")
        o.append("}")
        out = Path("src") / module / "ids.rs"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text("\n".join(o) + "\n", encoding="utf-8")
        print(out, len(cmds), len(reasons))


if __name__ == "__main__":
    main()
