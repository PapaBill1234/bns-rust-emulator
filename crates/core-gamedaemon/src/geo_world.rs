//! `GeoWorld.cpp` and `GeoWorld.h` (lift files `geoworld_cpp.cpp`, `geoworld_h.cpp`, `geoworld.h`): geo
//! regions, terrains, cubes, zones, and world zone lookup.

use std::collections::{BTreeMap, BTreeSet};

use crate::data_hidden_zone::RawTables;
use crate::data_manager::write_data_load_error_log;
use crate::data_manager_load::wide_text;
pub use crate::game_misc::{GeoCube, ObjIndex16List, ObjIndexList};
use crate::raw_record::RawRecord;

/// LIFT: loader index of `Data::ZoneEnv2Record` (`_loaderDefs[248]`).
const ZONE_ENV2_LOADER_DEF: usize = 248;

/// LIFT: loader index of `Data::ZoneEnv2PlaceRecord` (`_loaderDefs[249]`).
const ZONE_ENV2_PLACE_LOADER_DEF: usize = 249;

/// PDB: `Data::ZoneEnv2RecordSubDefs` (GameDaemon rva 0x755750).
// ❓ The PDB data table is not lifted; these 18 names follow `Data::ZoneEnv2RecordSubType` in `geoworld_cpp.cpp`.
pub const ZONE_ENV2_RECORD_SUB_DEFS: [&str; 18] = [
    "button",
    "chest",
    "pot",
    "gate",
    "wall",
    "refiner",
    "control-point",
    "portal",
    "portal-list",
    "foot-switch",
    "effect-region",
    "airdash",
    "airdash-leave",
    "oceanic-region",
    "fall-death",
    "multiple-loop",
    "deck",
    "fishing-point",
];

/// PDB: `Data::ZoneEnv2PlaceRecordSubDefs` (GameDaemon rva 0x755f50).
// ❓ The PDB data table is not lifted; these 17 names follow `Data::ZoneEnv2PlaceRecordSubType` in `geoworld_cpp.cpp`.
pub const ZONE_ENV2_PLACE_RECORD_SUB_DEFS: [&str; 17] = [
    "button",
    "chest",
    "pot",
    "gate",
    "wall",
    "refiner",
    "control-point",
    "portal",
    "foot-switch",
    "effect-region",
    "airdash",
    "airdash-leave",
    "oceanic-region",
    "fall-death",
    "multiple-loop",
    "deck",
    "fishing-point",
];

/// Truncates an `i32` to `i8` (`static_cast<char>`).
// PARITY: matches C++ narrowing casts in `GeoCube::SetObjList` (0xdb2f0).
fn low_i8(value: i32) -> i8 {
    i8::from_le_bytes([value.to_le_bytes()[0]])
}

/// Truncates a `usize` to `i8` (`static_cast<char>`).
// PARITY: matches C++ `(char)objs->size()` in `GeoCube::SetObjList` (0xdb2f0).
fn low_i8_usize(value: usize) -> i8 {
    i8::from_le_bytes([value.to_le_bytes()[0]])
}

/// Truncates an `i32` to `i16` (`static_cast<short>`).
// PARITY: matches C++ narrowing casts in `GeoCube::SetObjList` (0xdb3c0), `GeoTerrain::FindCell` (0xdac60),
// and `GeoZone` helpers.
fn low_i16(value: i32) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// Truncates a `usize` to `i16` (`static_cast<short>`).
// PARITY: matches C++ `(short)objs->size()` in `GeoCube::SetObjList` (0xdb3c0).
fn low_i16_usize(value: usize) -> i16 {
    let b = value.to_le_bytes();
    i16::from_le_bytes([b[0], b[1]])
}

/// Truncates a `u32` to `u16` (`static_cast<unsigned short>`).
// PARITY: matches `static_cast<unsigned short>(CubeIndex(...))` in `GeoZone::getCubeIndexes` (0xdcef0).
fn low_u16(value: u32) -> u16 {
    let b = value.to_le_bytes();
    u16::from_le_bytes([b[0], b[1]])
}

impl GeoCube {
    /// PDB: `GeoCube::Initialize` (GameDaemon 0xdb110).
    ///
    /// Sets `index`, resets `nearby` to `-1` with `nearby[4] = index`, and fills the valid 3x3 neighbour slots
    /// on the same `z` slice.
    pub fn initialize(&mut self, index: i32, x_count: i32, y_count: i32) {
        self.index = index;
        self.nearby = [-1; 9];
        self.nearby[4] = index;
        self.nearby_count = 0;
        // BUG(fixed): 0xdb110: divides by zero when `xCount == 0` or `xCount * yCount == 0` (and on `INT_MIN / -1`).
        // Fix: skip the neighbour walk when a dimension is zero or the product overflows. Client sees: no daemon crash.
        let Some(xy_count) = x_count.checked_mul(y_count).filter(|&xy| x_count != 0 && xy != 0) else {
            return;
        };
        let (Some(cell_y), Some(cell_z), Some(cell_x)) = (
            index.checked_div(x_count),
            index.checked_div(xy_count),
            index.checked_rem(x_count),
        ) else {
            return;
        };
        for dy in -1..=1_i32 {
            for dx in -1..=1_i32 {
                let y = cell_y.wrapping_add(dy);
                let x = cell_x.wrapping_add(dx);
                if y >= 0 && y < y_count && x >= 0 && x < x_count {
                    let near_index = index.wrapping_add(dy.wrapping_mul(x_count)).wrapping_add(dx);
                    if near_index >= 0
                        && near_index.checked_div(xy_count) == Some(cell_z)
                        && near_index.checked_div(x_count) == Some(y)
                        && near_index.checked_rem(x_count) == Some(x)
                    {
                        if let Ok(slot_idx) = usize::try_from((dy + 1) * 3 + (dx + 1))
                            && let Some(slot) = self.nearby.get_mut(slot_idx)
                        {
                            *slot = near_index;
                        }
                        self.nearby_count = self.nearby_count.wrapping_add(1);
                    }
                }
            }
        }
        if self.nearby[4] != self.index {
            tracing::error!(
                "== CRASH == [geo-cube], GeoCube initialize failed, nearby is not equal to index, nearby:{}, index:{}",
                self.nearby[4],
                self.index
            );
        }
    }

    /// PDB: `GeoCube::SetObjList` (GameDaemon 0xdb2f0).
    ///
    /// Copies the sorted object ids of `objs` (`std::set<int>`) into the 8-bit index list `e`.
    pub fn set_obj_list(e: &mut ObjIndexList, objs: &BTreeSet<i32>) {
        e.count = low_i8_usize(objs.len());
        e.list = objs.iter().copied().map(low_i8).collect();
    }

    /// PDB: `GeoCube::SetObjList` (GameDaemon 0xdb3c0).
    ///
    /// Copies the sorted object ids of `objs` (`std::set<int>`) into the 16-bit index list `e`.
    pub fn set_obj_list_16(e: &mut ObjIndex16List, objs: &BTreeSet<i32>) {
        e.count = low_i16_usize(objs.len());
        e.list = objs.iter().copied().map(low_i16).collect();
    }
}

/// PDB: `geo_vector16` (also layout-identical to `vector16` and `dr_vector16`, size 0x6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoVector16 {
    /// PDB: `geo_vector16::x` (+0).
    pub x: i16,
    /// PDB: `geo_vector16::y` (+2).
    pub y: i16,
    /// PDB: `geo_vector16::z` (+4).
    pub z: i16,
}

/// PDB: `geo_box16` (also layout-identical to `box16`, size 0xC).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoBox16 {
    /// PDB: `geo_box16::l` (+0).
    pub l: GeoVector16,
    /// PDB: `geo_box16::u` (+6).
    pub u: GeoVector16,
}

/// PDB: `GeoCell` (size 0xC).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoCell {
    /// PDB: `GeoCell::cx` (+0).
    pub cx: i16,
    /// PDB: `GeoCell::cy` (+2).
    pub cy: i16,
    /// PDB: `GeoCell::cz` (+4).
    pub cz: i16,
    /// PDB: `GeoCell::floor` (+6).
    pub floor: i16,
    /// PDB: `GeoCell::ceiling` (+8).
    pub ceiling: i16,
    /// PDB: `GeoCell::region` (+10).
    pub region: i8,
    /// PDB: `GeoCell::type` (+11).
    pub r#type: i8,
}

/// PDB: `GeoSector::Class`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoSectorClass(pub i8);

impl GeoSectorClass {
    /// PDB: `GeoSector::NONE`.
    pub const NONE: Self = Self(0);
    /// PDB: `GeoSector::SOLID`.
    pub const SOLID: Self = Self(1);
    /// PDB: `GeoSector::SINGLE`.
    pub const SINGLE: Self = Self(2);
    /// PDB: `GeoSector::VOLUME`.
    pub const VOLUME: Self = Self(3);
    /// PDB: `GeoSector::VOLUME_WATER`.
    pub const VOLUME_WATER: Self = Self(4);
    /// PDB: `GeoSector::CLASS_COUNT`.
    pub const CLASS_COUNT: Self = Self(5);
}

/// PDB: `GeoSector` (size 0xC).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoSector {
    /// PDB: `GeoSector::sectorClass` (+0).
    pub sector_class: i8,
    /// PDB: `GeoSector::cellIndex` (+4).
    pub cell_index: i32,
    /// PDB: `GeoSector::offsetIndex` (+8).
    pub offset_index: i32,
}

/// PDB: `GeoSingleCell`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoSingleCell {
    /// PDB: `GeoSingleCell::floor` (+0).
    pub floor: i16,
}

/// PDB: `GeoVolumeCell`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoVolumeCell {
    /// PDB: `GeoVolumeCell::floor` (+0).
    pub floor: i16,
    /// PDB: `GeoVolumeCell::ceiling` (+2).
    pub ceiling: i16,
}

/// PDB: `GeoVolumeWaterCell` (size 0x6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoVolumeWaterCell {
    /// PDB: `GeoVolumeWaterCell::floor` (+0).
    pub floor: i16,
    /// PDB: `GeoVolumeWaterCell::ceiling` (+2).
    pub ceiling: i16,
    /// PDB: `GeoVolumeWaterCell::type` (+4).
    pub r#type: i8,
}

/// PDB: `GeoDataTerrain` (size 0x70).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeoDataTerrain {
    /// PDB: `GeoDataTerrain::id` (+8).
    pub id: i32,
    /// PDB: `GeoDataTerrain::boundary` (+12).
    pub boundary: GeoBox16,
    /// PDB: `GeoDataTerrain::sectorcx` (+32).
    pub sectorcx: i16,
    /// PDB: `GeoDataTerrain::sectorcy` (+34).
    pub sectorcy: i16,
    /// PDB: `GeoDataTerrain::sectors` (+40).
    pub sectors: Vec<GeoSector>,
    /// PDB: `GeoDataTerrain::singleCells` (+56).
    pub single_cells: Vec<GeoSingleCell>,
    /// PDB: `GeoDataTerrain::volumeCells` (+72).
    pub volume_cells: Vec<GeoVolumeCell>,
    /// PDB: `GeoDataTerrain::volumeWaterCells` (+88).
    pub volume_water_cells: Vec<GeoVolumeWaterCell>,
    /// PDB: `GeoDataTerrain::volumeCellOffsets` (+104).
    pub volume_cell_offsets: Vec<i16>,
}

/// PDB: `GeoTerrain`. A view of one terrain block of the geo data.
#[derive(Clone, Copy, Debug)]
pub struct GeoTerrain<'a> {
    /// PDB: `GeoTerrain::terrain` (+0).
    pub terrain: &'a GeoDataTerrain,
}

impl GeoTerrain<'_> {
    /// PDB: `GeoTerrain::X_TO_CELL_X` (geoworld.h inline).
    pub fn x_to_cell_x(&self, x: i16) -> i32 {
        (i32::from(x) - i32::from(self.terrain.boundary.l.x)) / 8
    }

    /// PDB: `GeoTerrain::Y_TO_CELL_Y` (geoworld.h inline).
    pub fn y_to_cell_y(&self, y: i16) -> i32 {
        (i32::from(y) - i32::from(self.terrain.boundary.l.y)) / 8
    }

    /// PDB: `GeoTerrain::FindCell` (GameDaemon 0xdac60).
    ///
    /// Finds the cell at `(cx, cy)` overlapping `(zlower, zupper)` and writes `cell` and `cell_offset`.
    // BUG(fixed): 0xdac60: indexes `sectors`, `singleCells`, `volumeCellOffsets`, `volumeCells`, and
    // `volumeWaterCells` without bounds checks. Fix: return `false` when an offset falls outside the data slice.
    // Client sees: no daemon crash on truncated geo data.
    pub fn find_cell(
        &self,
        cx: i16,
        cy: i16,
        zlower: i16,
        zupper: i16,
        cell: &mut GeoCell,
        cell_offset: &mut i32,
    ) -> bool {
        let t = self.terrain;
        let cx_i = i32::from(cx);
        let cy_i = i32::from(cy);
        if cx_i < 0 || cx_i >= i32::from(t.sectorcx) * 8 {
            tracing::error!(
                "== CRASH == [geo-terrain], FindCell failed; invalid cx or sectorcx, cx:{cx}, sectorcx:{}",
                t.sectorcx
            );
            return false;
        }
        if cy_i < 0 || cy_i >= i32::from(t.sectorcy) * 8 {
            tracing::error!(
                "== CRASH == [geo-terrain], FindCell failed; invalid cy or sectorcy, cy:{cy}, sectorcy:{}",
                t.sectorcy
            );
            return false;
        }
        if zlower >= zupper {
            tracing::error!(
                "== CRASH == [geo-terran], FindCell failed; invalid z, zlower:{zlower}, zupper:{zupper}"
            );
            return false;
        }

        let sector_idx = (cx_i / 8) * i32::from(t.sectorcy) + (cy_i / 8);
        let Some(sector) = usize::try_from(sector_idx).ok().and_then(|i| t.sectors.get(i)) else {
            return false;
        };
        let ox = cx_i % 8;
        let oy = cy_i % 8;

        match GeoSectorClass(sector.sector_class) {
            GeoSectorClass::SOLID => {
                cell.cx = cx;
                cell.cy = cy;
                cell.cz = 0;
                *cell_offset = ox * 8 + oy;
                let Some(single) = usize::try_from(sector.cell_index)
                    .ok()
                    .and_then(|i| t.single_cells.get(i))
                else {
                    return false;
                };
                cell.r#type = 0;
                cell.floor = single.floor;
                cell.ceiling = 31999;
                cell.floor < zupper && cell.ceiling > zlower
            }
            GeoSectorClass::SINGLE => {
                cell.cx = cx;
                cell.cy = cy;
                cell.cz = 0;
                *cell_offset = ox * 8 + oy;
                let idx = sector.cell_index.wrapping_add(*cell_offset);
                let Some(single) = usize::try_from(idx).ok().and_then(|i| t.single_cells.get(i)) else {
                    return false;
                };
                cell.r#type = 0;
                cell.floor = single.floor;
                cell.ceiling = 31999;
                cell.floor < zupper && cell.ceiling > zlower
            }
            GeoSectorClass::VOLUME => {
                let off_pos = sector.offset_index.wrapping_add(ox * 8 + oy);
                let (Some(&off0), Some(&off1)) = (
                    usize::try_from(off_pos)
                        .ok()
                        .and_then(|i| t.volume_cell_offsets.get(i)),
                    usize::try_from(off_pos.wrapping_add(1))
                        .ok()
                        .and_then(|i| t.volume_cell_offsets.get(i)),
                ) else {
                    return false;
                };
                *cell_offset = i32::from(off0);
                let begin = sector.cell_index.wrapping_add(i32::from(off0));
                let end = sector.cell_index.wrapping_add(i32::from(off1));
                let mut cur = begin;
                while cur < end {
                    let Some(it) = usize::try_from(cur).ok().and_then(|i| t.volume_cells.get(i)) else {
                        return false;
                    };
                    if it.floor < zupper && it.ceiling > zlower {
                        cell.cx = cx;
                        cell.cy = cy;
                        cell.cz = low_i16(cur.wrapping_sub(begin));
                        cell.floor = it.floor;
                        cell.r#type = 0;
                        cell.ceiling = it.ceiling;
                        return true;
                    }
                    cur = cur.wrapping_add(1);
                    *cell_offset = cell_offset.wrapping_add(1);
                }
                false
            }
            GeoSectorClass::VOLUME_WATER => {
                let off_pos = sector.offset_index.wrapping_add(ox * 8 + oy);
                let (Some(&off0), Some(&off1)) = (
                    usize::try_from(off_pos)
                        .ok()
                        .and_then(|i| t.volume_cell_offsets.get(i)),
                    usize::try_from(off_pos.wrapping_add(1))
                        .ok()
                        .and_then(|i| t.volume_cell_offsets.get(i)),
                ) else {
                    return false;
                };
                *cell_offset = i32::from(off0);
                let begin = sector.cell_index.wrapping_add(i32::from(off0));
                let end = sector.cell_index.wrapping_add(i32::from(off1));
                let mut cur = begin;
                while cur < end {
                    let Some(it) = usize::try_from(cur)
                        .ok()
                        .and_then(|i| t.volume_water_cells.get(i))
                    else {
                        return false;
                    };
                    if it.floor < zupper && it.ceiling > zlower {
                        cell.cx = cx;
                        cell.cy = cy;
                        cell.cz = low_i16(cur.wrapping_sub(begin));
                        cell.floor = it.floor;
                        cell.ceiling = it.ceiling;
                        cell.r#type = it.r#type;
                        return true;
                    }
                    cur = cur.wrapping_add(1);
                    *cell_offset = cell_offset.wrapping_add(1);
                }
                false
            }
            _ => {
                tracing::error!(
                    "== CRASH == [geo-terrain[, FindCell failed; invalid sectorclass, sectorclass:{}",
                    sector.sector_class
                );
                false
            }
        }
    }
}

/// PDB: `GeoRegionSector`. Only the env index is ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GeoRegionSector {
    /// PDB: `GeoRegionSector::envIndex`. A negative value is "no env".
    pub env_index: i32,
}

/// PDB: `GeoDataRegion`. The fields that `GeoRegion::GetEnv` reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeoDataRegion {
    /// PDB: `GeoDataRegion::sectorcy` (+14).
    pub sectorcy: i16,
    /// PDB: `GeoDataRegion::sectors` (+24). `RegionSectorPtr` is an offset pointer in the map file.
    pub sectors: Vec<GeoRegionSector>,
    /// PDB: `GeoDataRegion::envs` (+32). `EnvPtr` is an offset pointer in the map file.
    pub envs: Vec<i8>,
    /// PDB: `GeoDataRegion::origincx` (+40).
    pub origincx: i16,
    /// PDB: `GeoDataRegion::origincy` (+42).
    pub origincy: i16,
}

/// PDB: `GeoRegion`. A view of one region of the geo data.
#[derive(Clone, Copy, Debug)]
pub struct GeoRegion<'a> {
    /// PDB: `GeoRegion::region` (+0).
    pub region: &'a GeoDataRegion,
}

impl GeoRegion<'_> {
    /// LIFT: `GeoRegion::GET_SECTOR` (geoworld.h, inline in 0x8c440). A sector is 8 x 8 cells.
    fn get_sector(&self, cx: i32, cy: i32) -> Option<&GeoRegionSector> {
        let r = self.region;
        let index =
            (cx - i32::from(r.origincx)) / 8 * i32::from(r.sectorcy) + (cy - i32::from(r.origincy)) / 8;
        r.sectors.get(usize::try_from(index).ok()?)
    }

    /// PDB: `GeoRegion::GetEnv` (GameDaemon 0x8c440).
    // LIFT: the C++ does no bound check. The port gives 0 for a cell or an env outside the data.
    pub fn get_env(&self, env_offset: i32, cx: i32, cy: i32) -> i8 {
        let Some(sector) = self.get_sector(cx, cy) else {
            return 0;
        };
        if sector.env_index < 0 {
            return 0;
        }
        usize::try_from(sector.env_index.wrapping_add(env_offset))
            .ok()
            .and_then(|i| self.region.envs.get(i).copied())
            .unwrap_or(0)
    }
}

/// PDB: `RecordIndexMapContainer`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordIndexMapContainer<T> {
    /// PDB: `RecordIndexMapContainer::_recordIndexMap`.
    pub record_index_map: BTreeMap<i16, Vec<T>>,
}

impl<T> RecordIndexMapContainer<T> {
    /// PDB: `RecordIndexMapContainer::GetRange` (GameDaemonFwd.h inline).
    pub fn get_range(&self, key: i16) -> Option<&[T]> {
        self.record_index_map
            .get(&key)
            .filter(|v| !v.is_empty())
            .map(Vec::as_slice)
    }
}

/// PDB: `GeoZone::IndexInfo` (size 0x10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeoZoneIndexInfo {
    /// PDB: `GeoZone::IndexInfo::indexes` (+0).
    pub indexes: Vec<i16>,
    /// PDB: `GeoZone::IndexInfo::indexCount` (+8).
    pub index_count: u32,
    /// PDB: `GeoZone::IndexInfo::count` (+12).
    pub count: i16,
}

/// PDB: `GeoEnvObj` (size 0x38).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeoEnvObj {
    /// PDB: `GeoEnvObj::env2` (+0).
    pub env2: Option<RawRecord>,
    /// PDB: `GeoEnvObj::env2spawn` (+8).
    pub env2spawn: Option<RawRecord>,
    /// PDB: `GeoEnvObj::env2place` (+16).
    pub env2place: Option<RawRecord>,
    /// PDB: `GeoEnvObj::cubeCount` (+24).
    pub cube_count: i16,
    /// PDB: `GeoEnvObj::cubes` (+32).
    pub cubes: Vec<i16>,
    /// PDB: `GeoEnvObj::checkCubeCount` (+40).
    pub check_cube_count: i16,
    /// PDB: `GeoEnvObj::checkCubes` (+48).
    pub check_cubes: Vec<i16>,
}

/// PDB: `GeoZone` (full geo zone state for `GeoWorld.cpp` / `GeoWorld.h`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeoZone {
    /// PDB: `GeoZone::zoneData` (+0). `Data::ZoneRecord` (`id` at +8, `zone_type2` at +40).
    pub zone_data: Option<RawRecord>,
    /// PDB: `GeoZone::boundary` (+8).
    pub boundary: GeoBox16,
    /// PDB: `GeoZone::_pathways` (+176).
    pub pathways: Vec<Option<RawRecord>>,
    /// PDB: `GeoZone::_pathwayIndexInfo` (+184).
    pub pathway_index_info: GeoZoneIndexInfo,
    /// PDB: `GeoZone::_waypointMax` (+200).
    pub waypoint_max: Vec<i16>,
    /// PDB: `GeoZone::_envs` (+232).
    pub envs: Vec<GeoEnvObj>,
    /// PDB: `GeoZone::_envsIndexInfo` (+240).
    pub envs_index_info: GeoZoneIndexInfo,
    /// PDB: `GeoZone::_events` (+280).
    pub events: Vec<Option<RawRecord>>,
    /// PDB: `GeoZone::_eventsIndexInfo` (+288).
    pub events_index_info: GeoZoneIndexInfo,
    /// PDB: `GeoZone::_npcSpawnEvents` (+304).
    pub npc_spawn_events: Vec<Option<RawRecord>>,
    /// PDB: `GeoZone::_npcSpawnEventIndexInfo` (+312).
    pub npc_spawn_event_index_info: GeoZoneIndexInfo,
    /// PDB: `GeoZone::cubeXYSize` (+380).
    pub cube_xy_size: i32,
    /// PDB: `GeoZone::cubeXCount` (+384).
    pub cube_x_count: i32,
    /// PDB: `GeoZone::cubeYCount` (+388).
    pub cube_y_count: i32,
    /// PDB: `GeoZone::cubeZCount` (+392).
    pub cube_z_count: i32,
    /// PDB: `GeoZone::cubeCount` (+396).
    pub cube_count: i32,
}

/// LIFT: `liftAddCubeIndex` in `GeoZone::getCubeIndexes` (0xdcef0). Adds `index` if not already in `indexes`.
fn add_cube_index(index: u16, indexes: &mut [u16], index_count: &mut i32) {
    let cur_len = usize::try_from(*index_count).unwrap_or(0);
    if indexes.get(..cur_len).is_some_and(|s| s.contains(&index)) {
        return;
    }
    if let Some(slot) = indexes.get_mut(cur_len) {
        *slot = index;
        *index_count = index_count.wrapping_add(1);
    }
}

impl GeoZone {
    /// PDB: `GeoZone::GetId` (geoworld.h inline).
    pub fn get_id(&self) -> u32 {
        self.zone_data.as_ref().map_or(0, |r| r.u32_at(8))
    }

    fn zone_key_id(&self) -> i32 {
        self.zone_data.as_ref().map_or(0, |r| r.i32_at(8))
    }

    /// PDB: `GeoZone::CubeIndexInternal` (geoworld.h inline).
    pub fn cube_index_internal(&self, x: i16, y: i16, _z: i16) -> (u32, bool) {
        let index = if self.cube_xy_size == 0 {
            0_u32
        } else {
            let dx = (i32::from(x) - i32::from(self.boundary.l.x))
                .checked_div(self.cube_xy_size)
                .unwrap_or(0);
            let dy = (i32::from(y) - i32::from(self.boundary.l.y))
                .checked_div(self.cube_xy_size)
                .unwrap_or(0);
            dx.wrapping_add(self.cube_x_count.wrapping_mul(dy))
                .cast_unsigned()
        };
        if self.cube_count.cast_unsigned() <= index {
            (0, false)
        } else {
            (index, true)
        }
    }

    /// PDB: `GeoZone::CubeIndex` (GameDaemon 0x8c4a0).
    ///
    /// Computes the cube index at `(x, y, z)`. Logs a crash error and returns 0 when out of bounds.
    pub fn cube_index(&self, x: i16, y: i16, z: i16) -> u32 {
        let (index, success) = self.cube_index_internal(x, y, z);
        if !success {
            tracing::error!(
                "== CRASH == [GeoZone] Get cubeIndex is failed. geo:{}, cubeIndex:{index} exceeds CubeCount:{}, x:{x}, y:{y}, z:{z}, cubeXYSize:{}, boundary.l.y:{}, cubeXCount:{}, boundary.l.x:{}",
                self.get_id().cast_signed(),
                self.cube_count,
                self.cube_xy_size,
                self.boundary.l.y,
                self.cube_x_count,
                self.boundary.l.x
            );
            return 0;
        }
        index
    }

    /// PDB: `GeoZone::buildPathwayRecordIndexByRecordMap` (GameDaemon 0xdc030).
    ///
    /// Builds `_waypointMax`, `_pathways`, and `_pathwayIndexInfo` for this zone from `record_index_map`.
    // BUG(fixed): 0xdc030: indexes `_waypointMax[id]` (252 entries) without checking `0 <= id < 251`, and
    // dereferences `it->second._record` without a null check. Fix: skip null records and guard `id` within
    // `0..251`. Client sees: no daemon crash on out-of-range pathway ids.
    pub fn build_pathway_record_index_by_record_map(
        &mut self,
        record_index_map: &RecordIndexMapContainer<Option<RawRecord>>,
    ) -> bool {
        self.pathway_index_info = GeoZoneIndexInfo::default();
        self.pathways.clear();
        self.waypoint_max = vec![0_i16; 252];

        let range = record_index_map.get_range(low_i16(self.zone_key_id()));
        if let Some(records) = range {
            for rec in records.iter().flatten() {
                let zone = rec.i32_at(8);
                let id = rec.i16_at(12);
                let waypoint = rec.i16_at(14);
                if waypoint > 0 {
                    if let Ok(id_idx) = usize::try_from(id)
                        && id_idx < 251
                    {
                        if let Some(slot) = self.waypoint_max.get_mut(id_idx)
                            && *slot < waypoint
                        {
                            *slot = waypoint;
                        }
                        let next_count = (i32::from(id) + 1).cast_unsigned();
                        if self.pathway_index_info.index_count < next_count {
                            self.pathway_index_info.index_count = next_count;
                        }
                    }
                } else {
                    tracing::error!(
                        "[zone-data], invalid pathway; invalid waypoint, max-id:250, zone:{zone}, id:{id}, waypoint:{waypoint}"
                    );
                }
            }
        }

        let idx_count = usize::try_from(self.pathway_index_info.index_count).unwrap_or(0);
        for i in 0..idx_count {
            let prev = self.waypoint_max.get(i).copied().unwrap_or(0);
            if let Some(next_slot) = self.waypoint_max.get_mut(i + 1) {
                *next_slot = next_slot.wrapping_add(prev);
            }
        }

        let total = usize::try_from(
            i32::from(self.waypoint_max.get(idx_count).copied().unwrap_or(0)).saturating_add(1),
        )
        .unwrap_or(1);
        self.pathways = vec![None; total];
        self.pathway_index_info.indexes = vec![0_i16; total];

        if let Some(records) = range {
            for rec in records.iter().flatten() {
                let zone = rec.i32_at(8);
                let id = rec.i16_at(12);
                let waypoint = rec.i16_at(14);
                if waypoint > 0 {
                    if let Ok(prev_id_idx) = usize::try_from(i32::from(id) - 1)
                        && prev_id_idx < 251
                    {
                        let index = self.pathway_index_info.count;
                        self.pathway_index_info.count = self.pathway_index_info.count.wrapping_add(1);
                        if let Ok(slot_idx) = usize::try_from(index)
                            && let Some(slot) = self.pathways.get_mut(slot_idx)
                        {
                            *slot = Some(rec.clone());
                        }
                        let base = i32::from(self.waypoint_max.get(prev_id_idx).copied().unwrap_or(0));
                        let flat = base + i32::from(waypoint) - 1;
                        if let Ok(flat_idx) = usize::try_from(flat)
                            && let Some(idx_slot) = self.pathway_index_info.indexes.get_mut(flat_idx)
                        {
                            *idx_slot = index;
                        }
                    }
                } else {
                    tracing::error!(
                        "[zone-data], invalid pathway; invalid waypoint, max-id:250, zone:{zone}, id:{id}, waypoint:{waypoint}"
                    );
                }
            }
        }
        true
    }

    /// PDB: `GeoZone::GetPathway` (GameDaemon 0xdc4e0).
    ///
    /// Looks up the pathway record for `(id, waypoint)`. Logs a crash error and returns `None` when the indexed
    /// slot is null or holds a mismatched `(id, waypoint)`.
    // BUG(fixed): 0xdc4e0: indexes `_pathwayIndexInfo.indexes[index]` without checking `index >= 0` when
    // `waypoint <= 0`. Fix: treat a negative `index` as out of range (`None`). Client sees: no daemon crash.
    pub fn get_pathway(&self, id: u32, waypoint: i16) -> Option<&RawRecord> {
        if id == 0 || self.pathway_index_info.index_count <= id {
            return None;
        }
        let id_usize = usize::try_from(id).ok()?;
        let base = i32::from(*self.waypoint_max.get(id_usize - 1)?);
        let limit = i32::from(*self.waypoint_max.get(id_usize)?);
        let index = base + i32::from(waypoint) - 1;
        if limit <= index {
            return None;
        }
        let flat_idx = usize::try_from(index).ok()?;
        let slot_idx = usize::try_from(*self.pathway_index_info.indexes.get(flat_idx)?).ok()?;
        let zone_id = self.zone_key_id();
        let Some(rec) = self.pathways.get(slot_idx).and_then(Option::as_ref) else {
            tracing::error!(
                "== CRASH == [zone-data], invalid pathway data found; data is NULL, zone:{zone_id}, id:{}, waypoint:{waypoint}",
                id.cast_signed()
            );
            return None;
        };
        let rec_id = rec.i16_at(12);
        let rec_waypoint = rec.i16_at(14);
        if i32::from(rec_id).cast_unsigned() != id || rec_waypoint != waypoint {
            tracing::error!(
                "== CRASH == [zone-data], invalid pathway data found; data is NULL, zone:{zone_id}, id:{}, waypoint:{waypoint}, result-id:{rec_id}, result-waypoint:{rec_waypoint}",
                id.cast_signed()
            );
            return None;
        }
        Some(rec)
    }

    /// PDB: `GeoZone::buildEnvRecordIndexByRecordMap` (GameDaemon 0xdc690).
    ///
    /// Builds `_envs` and `_envsIndexInfo` from `record_index_map` and tables 248 (`ZoneEnv2`) and 249
    /// (`ZoneEnv2Place`).
    // BUG(fixed): 0xdc690: indexes `ZoneEnv2RecordSubDefs[subtype]`, `ZoneEnv2PlaceRecordSubDefs[subtype]`,
    // `_envs[count]`, and `_envsIndexInfo.indexes[record->id]` without upper-bound checks. Fix: range-guard all
    // four array accesses. Client sees: no daemon crash on invalid XML.
    pub fn build_env_record_index_by_record_map(
        &mut self,
        record_index_map: &RecordIndexMapContainer<Option<RawRecord>>,
        tables: &RawTables,
    ) -> bool {
        self.envs_index_info = GeoZoneIndexInfo {
            indexes: vec![0_i16; 256],
            index_count: 0,
            count: 0,
        };
        self.envs = vec![GeoEnvObj::default(); 256];

        let Some(records) = record_index_map.get_range(low_i16(self.zone_key_id())) else {
            return true;
        };
        for spawn in records.iter().flatten() {
            let spawn_alias = wide_text(spawn.alias());
            let env2 = tables.find(ZONE_ENV2_LOADER_DEF, spawn.u64_at(24));
            let env2place = tables.find(ZONE_ENV2_PLACE_LOADER_DEF, spawn.u64_at(32));
            let (Some(env2), Some(env2place)) = (env2, env2place) else {
                write_data_load_error_log(format_args!(
                    "[zone-data], invalid env; invalid zoneenv2spawn; env2({}) or env2place({}) data is invalid, env2spawn-alias:{spawn_alias}",
                    i32::from(env2.is_some()),
                    i32::from(env2place.is_some())
                ));
                continue;
            };
            let env2_sub = env2.i16_at(2);
            let place_sub = env2place.i16_at(2);
            let env2_alias = wide_text(env2.alias());
            let place_alias = wide_text(env2place.alias());
            if env2_sub < 0 || place_sub < 0 {
                write_data_load_error_log(format_args!(
                    "[datasheet], invalid env; invalid zoneenv2spawn; env2 or env2place subtype is invalid, env2spawn-alias:{spawn_alias}, env2-alias:{env2_alias}, env2place-alias:{place_alias}"
                ));
                continue;
            }
            let env2_type = usize::try_from(env2_sub)
                .ok()
                .and_then(|i| ZONE_ENV2_RECORD_SUB_DEFS.get(i))
                .copied();
            let place_type = usize::try_from(place_sub)
                .ok()
                .and_then(|i| ZONE_ENV2_PLACE_RECORD_SUB_DEFS.get(i))
                .copied();
            if env2_type.is_none() || env2_type != place_type {
                write_data_load_error_log(format_args!(
                    "[datasheet], invalid env; invalid zoneenv2spawn; env2 or env2place subtype is invalid, env2spawn-alias:{spawn_alias}, env2-alias:{env2_alias}, env2-type:{}, env2place-alias:{place_alias}, env2place-type:{}",
                    env2_type.unwrap_or(""),
                    place_type.unwrap_or("")
                ));
                continue;
            }
            let slot = self.envs_index_info.count;
            if let Ok(slot_idx) = usize::try_from(slot)
                && let Some(entry) = self.envs.get_mut(slot_idx)
            {
                entry.env2 = Some(env2.clone());
                entry.env2spawn = Some(spawn.clone());
                entry.env2place = Some(env2place.clone());
            }
            let id = spawn.i16_at(12);
            if let Ok(id_idx) = usize::try_from(id)
                && let Some(idx_slot) = self.envs_index_info.indexes.get_mut(id_idx)
            {
                *idx_slot = slot;
            }
            self.envs_index_info.count = self.envs_index_info.count.wrapping_add(1);
            if id >= 0 {
                let next_count = (i32::from(id) + 1).cast_unsigned();
                if next_count > self.envs_index_info.index_count {
                    self.envs_index_info.index_count = next_count;
                }
            }
        }
        true
    }

    /// PDB: `GeoZone::getCubeIndexes` (GameDaemon 0xdcef0).
    ///
    /// Appends the unique cube indexes touched by segment `pa` to `pb` into `indexes[..*index_count]`.
    pub fn get_cube_indexes(
        &self,
        pa: &GeoVector16,
        pb: &GeoVector16,
        indexes: &mut [u16],
        index_count: &mut i32,
    ) {
        if self.cube_xy_size <= 0 {
            if let Some(first) = indexes.first_mut() {
                *first = 0;
            }
            *index_count = 1;
            return;
        }
        let y = pa.y;
        let x = pa.x;
        let ay_init = (i32::from(y) - i32::from(self.boundary.l.y)) / self.cube_xy_size;
        let by = (i32::from(pb.y) - i32::from(self.boundary.l.y)) / self.cube_xy_size;
        let ax_init = (i32::from(x) - i32::from(self.boundary.l.x)) / self.cube_xy_size;
        let bx = (i32::from(pb.x) - i32::from(self.boundary.l.x)) / self.cube_xy_size;
        if ay_init != by {
            if ax_init != bx {
                let (ay, dy): (i32, i16) = if ay_init < by { (ay_init, 1) } else { (by, -1) };
                let (ax, dx): (i32, i16) = if ax_init < bx { (ax_init, 1) } else { (bx, -1) };
                let line_y = i32::from(self.boundary.l.y)
                    .wrapping_add(self.cube_xy_size.wrapping_mul(ay.wrapping_add(1)));
                let line_x = i32::from(self.boundary.l.x)
                    .wrapping_add(self.cube_xy_size.wrapping_mul(ax.wrapping_add(1)));
                let num = (i32::from(pb.y) - i32::from(y)).wrapping_mul(line_x - i32::from(x));
                let cross_y =
                    i32::from(y).wrapping_add(num.checked_div(i32::from(pb.x) - i32::from(x)).unwrap_or(0));
                let step = low_i16(self.cube_xy_size);
                if cross_y < line_y {
                    let ny = y.wrapping_add(step.wrapping_mul(dy));
                    add_cube_index(low_u16(self.cube_index(x, ny, pa.z)), indexes, index_count);
                } else if cross_y > line_y {
                    let nx = x.wrapping_add(step.wrapping_mul(dx));
                    add_cube_index(low_u16(self.cube_index(nx, y, pa.z)), indexes, index_count);
                }
                add_cube_index(low_u16(self.cube_index(pa.x, pa.y, pa.z)), indexes, index_count);
                add_cube_index(low_u16(self.cube_index(pb.x, pb.y, pb.z)), indexes, index_count);
                return;
            }
        } else if ax_init == bx {
            add_cube_index(low_u16(self.cube_index(pa.x, y, pa.z)), indexes, index_count);
            return;
        }
        add_cube_index(low_u16(self.cube_index(pa.x, pa.y, pa.z)), indexes, index_count);
        add_cube_index(low_u16(self.cube_index(pb.x, pb.y, pb.z)), indexes, index_count);
    }

    /// PDB: `GeoZone::validatePosition` (GameDaemon 0xdd220).
    ///
    /// Returns `true` when `position` lies inside `self.boundary` (inclusive on all three axes).
    pub fn validate_position(&self, position: &GeoVector16) -> bool {
        if self.boundary.l.x <= position.x
            && self.boundary.u.x >= position.x
            && self.boundary.l.y <= position.y
            && self.boundary.u.y >= position.y
            && self.boundary.l.z <= position.z
            && self.boundary.u.z >= position.z
        {
            return true;
        }
        tracing::debug!(
            "[geo-zone] position validation check failed. lower[{};{};{}] < pos[{};{};{}] < upper[{};{};{}]",
            self.boundary.l.x,
            self.boundary.l.y,
            self.boundary.l.z,
            position.x,
            position.y,
            position.z,
            self.boundary.u.x,
            self.boundary.u.y,
            self.boundary.u.z
        );
        false
    }

    /// PDB: `GeoZone::validateArea` (GameDaemon 0xdd300).
    ///
    /// Checks every 8x8 terrain cell covered by `area` (`Data::ZoneAreaRecord`: `id` at +12, `lower` at +24,
    /// `upper` at +30) using `find_cell(cx, cy, zlower, zupper)`.
    // ❓ `GeoZone::FindCell` (0xdeeb0) is `LIFT_STUB` in `bns-lift`; `find_cell` is passed as a seam.
    // BUG(fixed): 0xdd300: reads uninitialized `cell.floor` when `FindCell` returns `false`. Fix: check
    // `cell.floor > lower.z` only when `find_cell` returns `Some(cell)`. Client sees: same boolean return value.
    pub fn validate_area(
        &self,
        terrain: &GeoDataTerrain,
        area: &RawRecord,
        find_cell: &impl Fn(i16, i16, i16, i16) -> Option<GeoCell>,
    ) -> bool {
        let mut invalid = false;
        let origin_x = i32::from(terrain.boundary.l.x);
        let origin_y = i32::from(terrain.boundary.l.y);
        let area_id = area.i16_at(12);
        let lower_x = area.i16_at(24);
        let lower_y = area.i16_at(26);
        let lower_z = area.i16_at(28);
        let upper_x = area.i16_at(30);
        let upper_y = area.i16_at(32);
        let cx_min = (i32::from(lower_x) - origin_x) / 8;
        let cy_min = (i32::from(lower_y) - origin_y) / 8;
        let cx_max = (i32::from(upper_x) - origin_x) / 8;
        let cy_max = (i32::from(upper_y) - origin_y) / 8;
        let zone_id = self.zone_key_id();
        let z_upper = lower_z.wrapping_add(100);
        for cx in cx_min..=cx_max {
            for cy in cy_min..=cy_max {
                let cx_s = low_i16(cx);
                let cy_s = low_i16(cy);
                match find_cell(cx_s, cy_s, lower_z, z_upper) {
                    None => {
                        let x = origin_x + 8 * i32::from(cx_s) + 4;
                        let y = origin_y + 8 * i32::from(cy_s) + 4;
                        tracing::error!(
                            "[zone-data],invalid area data because area does not contain in cell, geo-zone:{zone_id}, area:{area_id}, area.lower.z:{lower_z}, x:{x}, y:{y}, sector:{},{}, cell-in-sector:{},{}, cx:{cx}, cy:{cy}",
                            x / 64,
                            y / 64,
                            cx % 8,
                            cy % 8
                        );
                        invalid = true;
                    }
                    Some(cell) if cell.floor > lower_z => {
                        let x = origin_x + 8 * i32::from(cx_s) + 4;
                        let y = origin_y + 8 * i32::from(cy_s) + 4;
                        let floor = cell.floor;
                        tracing::error!(
                            "[zone-data],invalid area data because area does not contain in cell, geo-zone:{zone_id}, area:{area_id}, area.lower.z:{lower_z}, cell.floor:{floor}, x:{x}, y:{y}, sector:{},{}, cell-in-sector:{},{}, cx:{cx}, cy:{cy}",
                            x / 64,
                            y / 64,
                            cx % 8,
                            cy % 8
                        );
                        invalid = true;
                    }
                    Some(_) => {}
                }
            }
        }
        !invalid
    }

    /// PDB: `GeoZone::validateZoneNpcSpawnEvent` (GameDaemon 0xdd620).
    ///
    /// Rejects duplicate `npc_spawn` keys (+24) across the first `_npcSpawnEventIndexInfo.count` entries.
    // BUG(fixed): 0xdd620: dereferences null `_npcSpawnEvents` record pointers. Fix: skip `None` entries.
    // Client sees: no daemon crash.
    pub fn validate_zone_npc_spawn_event(&self) -> bool {
        let Ok(count) = usize::try_from(self.npc_spawn_event_index_info.count) else {
            return true;
        };
        let slice = self
            .npc_spawn_events
            .get(..count.min(self.npc_spawn_events.len()))
            .unwrap_or_default();
        for (i, first) in slice.iter().enumerate() {
            let Some(rec_a) = first.as_ref() else {
                continue;
            };
            let spawn_a = rec_a.u64_at(24);
            for second in slice.get(i + 1..).unwrap_or_default() {
                let Some(rec_b) = second.as_ref() else {
                    continue;
                };
                if spawn_a == rec_b.u64_at(24) {
                    tracing::error!(
                        "== CRASH == [zone-npc-spawn-event-data], duplicate ZoneNpcSpawn data detected, geo-zone:{}",
                        self.zone_key_id()
                    );
                    return false;
                }
            }
        }
        true
    }

    /// PDB: `GeoZone::validateZoneEvent` (GameDaemon 0xdd6e0).
    ///
    /// Checks that `_events[..count]` has no null records, forms a contiguous `1..=count` chain of `id` (+12),
    /// and has `max_id == count`. Always returns `true`.
    pub fn validate_zone_event(&self) -> bool {
        let count = i32::from(self.events_index_info.count);
        let zone_id = self.zone_key_id();
        let mut max_id: i8 = 0;
        for i in 0..count {
            let rec_opt = usize::try_from(i)
                .ok()
                .and_then(|idx| self.events.get(idx))
                .and_then(Option::as_ref);
            let Some(rec) = rec_opt else {
                tracing::error!(
                    "GeoZone::Initialize zone({zone_id}), zone-event data, cannot find data, index:{i}"
                );
                continue;
            };
            let id = rec.i8_at(12);
            if i16::from(id) < self.events_index_info.count {
                let next_id = id.wrapping_add(1);
                let mut found_next = false;
                for j in 0..count {
                    if j == i {
                        continue;
                    }
                    let other = usize::try_from(j)
                        .ok()
                        .and_then(|idx| self.events.get(idx))
                        .and_then(Option::as_ref);
                    if other.is_some_and(|o| o.i8_at(12) == next_id) {
                        found_next = true;
                        break;
                    }
                }
                if !found_next {
                    tracing::error!(
                        "GeoZone::Initialize zone({zone_id}), zone-event data, cannot find next id, cur-id:{id}, next-id:{next_id}"
                    );
                }
            }
            if id > max_id {
                max_id = id;
            }
        }
        if i16::from(max_id) != self.events_index_info.count {
            tracing::error!(
                "GeoZone::Initialize zone({zone_id}), zone-event data, invalid data, event-count:{}, max-event-id:{max_id}",
                self.events_index_info.count
            );
        }
        true
    }
}

/// PDB: `GeoWorld` (zone lookup and enumeration fields).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeoWorld {
    /// PDB: `GeoWorld::zoneIndexCount` (+0).
    pub zone_index_count: i32,
    /// PDB: `GeoWorld::zoneIndexes` (+8).
    pub zone_indexes: Vec<i16>,
    /// PDB: `GeoWorld::zoneCount` (+16).
    pub zone_count: i32,
    /// PDB: `GeoWorld::zones` (+24). Index 0 is unused (`None`), matching `GeoWorld::InitializeZone`.
    pub zones: Vec<Option<GeoZone>>,
}

impl GeoWorld {
    /// PDB: `GeoWorld::GetGeoZone` (GameDaemon 0xda9e0).
    ///
    /// Returns the [`GeoZone`] for `id`, or logs an error and returns `None` when `id` is out of range, unmapped,
    /// or has a zero zone record key.
    // BUG(fixed): 0xda9e0: dereferences `zoneData` without a null check when testing `key_id == 0`. Fix: treat a
    // missing `zone_data` as `key_id == 0`. Client sees: no daemon crash.
    pub fn get_geo_zone(&self, id: u32) -> Option<&GeoZone> {
        let id_signed = id.cast_signed();
        if id == 0 || self.zone_index_count <= 0 || id >= self.zone_index_count.cast_unsigned() {
            tracing::error!("[geo-world], GetGeoZone failed, invalid id {id_signed}");
            return None;
        }
        let zone = usize::try_from(id)
            .ok()
            .and_then(|i| self.zone_indexes.get(i))
            .and_then(|&zi| usize::try_from(zi).ok())
            .and_then(|zi| self.zones.get(zi))
            .and_then(Option::as_ref);
        let Some(zone) = zone else {
            tracing::error!("[geo-world], GetGeoZone failed, cannot find geo zone, id {id_signed}");
            return None;
        };
        if zone.zone_key_id() == 0 {
            tracing::error!("[geo-world], GetGeoZone failed, cannot find geo zone id, id {id_signed}");
            return None;
        }
        Some(zone)
    }

    /// PDB: `GeoWorld::EnumGeoZone` (GameDaemon 0xdaa60).
    ///
    /// Appends up to `max_zone_count` zones (starting at slot 1) whose `zone_type2` (+40) equals `zone_class`
    /// into `out_zones`, and logs a crash error for each remaining matching zone. Returns the appended count.
    // BUG(fixed): 0xdaa60: dereferences `zones[i]` without a null check before testing `zoneData != nullptr`.
    // Fix: skip `None` slots. Client sees: no daemon crash.
    pub fn enum_geo_zone<'a>(
        &'a self,
        zone_class: i8,
        out_zones: &mut Vec<&'a GeoZone>,
        max_zone_count: i32,
    ) -> i32 {
        out_zones.clear();
        let mut count: i32 = 0;
        let mut i: i32 = 1;
        while i < self.zone_count {
            if count >= max_zone_count {
                break;
            }
            if let Some(Some(zone)) = usize::try_from(i).ok().and_then(|idx| self.zones.get(idx))
                && zone
                    .zone_data
                    .as_ref()
                    .is_some_and(|rec| rec.i8_at(40) == zone_class)
            {
                out_zones.push(zone);
                count = count.wrapping_add(1);
            }
            i = i.wrapping_add(1);
        }
        while i < self.zone_count {
            if let Some(Some(zone)) = usize::try_from(i).ok().and_then(|idx| self.zones.get(idx))
                && let Some(rec) = zone.zone_data.as_ref()
                && rec.i8_at(40) == zone_class
            {
                tracing::error!(
                    "== CRASH == [world], too small max zone count. so this zone is not included, geo-zone:{}",
                    rec.i32_at(8)
                );
            }
            i = i.wrapping_add(1);
        }
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region() -> GeoDataRegion {
        // 2 x 2 sectors, origin (16, 32). Sector 0 has no env, sector 1 starts at env 0, sector 3 at env 2.
        GeoDataRegion {
            sectorcy: 2,
            sectors: vec![
                GeoRegionSector { env_index: -1 },
                GeoRegionSector { env_index: 0 },
                GeoRegionSector { env_index: 1 },
                GeoRegionSector { env_index: 2 },
            ],
            envs: vec![5, 6, 7, 8],
            origincx: 16,
            origincy: 32,
        }
    }

    fn make_zone(id: i32, zone_type2: i8) -> GeoZone {
        let mut rec = RawRecord::zeroed(64);
        rec.set_i32_at(8, id);
        rec.set_i8_at(40, zone_type2);
        GeoZone {
            zone_data: Some(rec),
            boundary: GeoBox16 {
                l: GeoVector16 { x: 0, y: 0, z: -100 },
                u: GeoVector16 {
                    x: 300,
                    y: 300,
                    z: 500,
                },
            },
            cube_xy_size: 100,
            cube_x_count: 3,
            cube_y_count: 3,
            cube_z_count: 1,
            cube_count: 9,
            ..Default::default()
        }
    }

    #[test]
    fn get_env_no_env() {
        let r = region();
        assert_eq!(GeoRegion { region: &r }.get_env(0, 16, 32), 0);
    }

    #[test]
    fn get_env_sector_and_offset() {
        let r = region();
        let g = GeoRegion { region: &r };
        assert_eq!(g.get_env(0, 16, 40), 5);
        assert_eq!(g.get_env(1, 16, 40), 6);
        assert_eq!(g.get_env(0, 24, 32), 6);
        assert_eq!(g.get_env(1, 31, 47), 8);
    }

    #[test]
    fn get_env_outside_data() {
        let r = region();
        let g = GeoRegion { region: &r };
        assert_eq!(g.get_env(0, 40, 32), 0);
        assert_eq!(g.get_env(9, 16, 40), 0);
    }

    #[test]
    fn geo_cube_initialize_center_corner_and_zero_guard() {
        let mut c = GeoCube::new();
        c.initialize(4, 3, 3);
        assert_eq!(c.index, 4);
        assert_eq!(c.nearby_count, 9);
        assert_eq!(c.nearby, [0, 1, 2, 3, 4, 5, 6, 7, 8]);

        c.initialize(0, 3, 3);
        assert_eq!(c.nearby_count, 4);
        assert_eq!(c.nearby, [-1, -1, -1, -1, 0, 1, -1, 3, 4]);

        c.initialize(7, 0, 3);
        assert_eq!(c.index, 7);
        assert_eq!(c.nearby_count, 0);
        assert_eq!(c.nearby[4], 7);
    }

    #[test]
    fn geo_cube_set_obj_list_both_overloads() {
        let objs: BTreeSet<i32> = [2, 10, 300].into_iter().collect();
        let mut list8 = ObjIndexList::default();
        GeoCube::set_obj_list(&mut list8, &objs);
        assert_eq!(list8.count, 3);
        assert_eq!(list8.list, vec![2, 10, 44]);

        let mut list16 = ObjIndex16List::default();
        GeoCube::set_obj_list_16(&mut list16, &objs);
        assert_eq!(list16.count, 3);
        assert_eq!(list16.list, vec![2, 10, 300]);
    }

    #[test]
    fn geo_terrain_find_cell_all_sector_classes_and_guards() {
        let mut sectors = vec![GeoSector::default(); 4];
        sectors[0] = GeoSector {
            sector_class: GeoSectorClass::SOLID.0,
            cell_index: 0,
            offset_index: 0,
        };
        sectors[1] = GeoSector {
            sector_class: GeoSectorClass::SINGLE.0,
            cell_index: 1,
            offset_index: 0,
        };
        sectors[2] = GeoSector {
            sector_class: GeoSectorClass::VOLUME.0,
            cell_index: 0,
            offset_index: 0,
        };
        sectors[3] = GeoSector {
            sector_class: GeoSectorClass::VOLUME_WATER.0,
            cell_index: 0,
            offset_index: 0,
        };
        let mut single_cells = vec![GeoSingleCell { floor: 0 }; 65];
        single_cells[0].floor = 10;
        single_cells[1 + 9].floor = 25;
        let mut offsets = vec![0_i16; 65];
        offsets[0] = 0;
        offsets[1] = 2;
        let data = GeoDataTerrain {
            id: 1,
            boundary: GeoBox16::default(),
            sectorcx: 2,
            sectorcy: 2,
            sectors,
            single_cells,
            volume_cells: vec![
                GeoVolumeCell {
                    floor: 0,
                    ceiling: 10,
                },
                GeoVolumeCell {
                    floor: 20,
                    ceiling: 50,
                },
            ],
            volume_water_cells: vec![GeoVolumeWaterCell {
                floor: 15,
                ceiling: 40,
                r#type: 3,
            }],
            volume_cell_offsets: offsets,
        };
        let t = GeoTerrain { terrain: &data };
        let mut cell = GeoCell::default();
        let mut off = -1;

        // Invalid cx, cy, and z bounds.
        assert!(!t.find_cell(-1, 0, 0, 10, &mut cell, &mut off));
        assert!(!t.find_cell(16, 0, 0, 10, &mut cell, &mut off));
        assert!(!t.find_cell(0, -1, 0, 10, &mut cell, &mut off));
        assert!(!t.find_cell(0, 16, 0, 10, &mut cell, &mut off));
        assert!(!t.find_cell(0, 0, 10, 10, &mut cell, &mut off));

        // SOLID (sector 0 at cx=1, cy=2 => ox=1, oy=2 => offset 10).
        assert!(t.find_cell(1, 2, 15, 30, &mut cell, &mut off));
        assert_eq!(
            (cell.cx, cell.cy, cell.cz, cell.floor, cell.ceiling, off),
            (1, 2, 0, 10, 31999, 10)
        );
        assert!(!t.find_cell(1, 2, 0, 10, &mut cell, &mut off));

        // SINGLE (sector 1 at cx=1, cy=9 => ox=1, oy=1 => offset 9).
        assert!(t.find_cell(1, 9, 20, 30, &mut cell, &mut off));
        assert_eq!((cell.floor, off), (25, 9));

        // VOLUME (sector 2 at cx=8, cy=0 => ox=0, oy=0 => second volume cell matches).
        assert!(t.find_cell(8, 0, 25, 35, &mut cell, &mut off));
        assert_eq!(
            (cell.cz, cell.floor, cell.ceiling, cell.r#type, off),
            (1, 20, 50, 0, 1)
        );
        assert!(!t.find_cell(8, 0, 60, 70, &mut cell, &mut off));

        // VOLUME_WATER (sector 3 at cx=8, cy=8 => ox=0, oy=0).
        assert!(t.find_cell(8, 8, 20, 30, &mut cell, &mut off));
        assert_eq!(
            (cell.cz, cell.floor, cell.ceiling, cell.r#type, off),
            (0, 15, 40, 3, 0)
        );

        // Invalid sector class.
        let mut bad = data;
        bad.sectors[0].sector_class = GeoSectorClass::NONE.0;
        assert!(!GeoTerrain { terrain: &bad }.find_cell(0, 0, 0, 10, &mut cell, &mut off));
    }

    #[test]
    fn geo_world_get_and_enum_geo_zone() {
        let mut zero_id_zone = make_zone(0, 1);
        zero_id_zone.zone_data = Some(RawRecord::zeroed(64));
        let world = GeoWorld {
            zone_index_count: 5,
            zone_indexes: vec![0, 1, 0, 2, 3],
            zone_count: 4,
            zones: vec![
                None,
                Some(make_zone(1, 1)),
                Some(zero_id_zone),
                Some(make_zone(4, 1)),
            ],
        };
        assert!(world.get_geo_zone(0).is_none());
        assert!(world.get_geo_zone(5).is_none());
        assert!(world.get_geo_zone(2).is_none());
        assert!(world.get_geo_zone(3).is_none());
        assert_eq!(world.get_geo_zone(1).map(GeoZone::get_id), Some(1));
        assert_eq!(world.get_geo_zone(4).map(GeoZone::get_id), Some(4));

        let mut out = Vec::new();
        assert_eq!(world.enum_geo_zone(1, &mut out, 1), 1);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].get_id(), 1);
        assert_eq!(world.enum_geo_zone(1, &mut out, 5), 2);
    }

    #[test]
    fn geo_zone_cube_index_and_get_cube_indexes() {
        let z = make_zone(10, 1);
        assert_eq!(z.cube_index(50, 50, 0), 0);
        assert_eq!(z.cube_index(150, 250, 0), 7);
        assert_eq!(z.cube_index(500, 500, 0), 0); // Exceeds cubeCount -> logs crash, returns 0.

        // Same cube.
        let mut idxs = [99_u16; 4];
        let mut cnt = 0;
        z.get_cube_indexes(
            &GeoVector16 { x: 10, y: 10, z: 0 },
            &GeoVector16 { x: 20, y: 20, z: 0 },
            &mut idxs,
            &mut cnt,
        );
        assert_eq!((cnt, idxs[0]), (1, 0));

        // Same row, different column.
        cnt = 0;
        z.get_cube_indexes(
            &GeoVector16 { x: 10, y: 10, z: 0 },
            &GeoVector16 { x: 120, y: 10, z: 0 },
            &mut idxs,
            &mut cnt,
        );
        assert_eq!((cnt, &idxs[..2]), (2, &[0, 1][..]));

        // Diagonal through exact corner (crossY == lineY => endpoints only).
        cnt = 0;
        z.get_cube_indexes(
            &GeoVector16 { x: 90, y: 10, z: 0 },
            &GeoVector16 { x: 110, y: 190, z: 0 },
            &mut idxs,
            &mut cnt,
        );
        assert_eq!((cnt, &idxs[..2]), (2, &[0, 4][..]));

        // Diagonal with crossY > lineY (adds x neighbour 1, then 0, then 4).
        cnt = 0;
        z.get_cube_indexes(
            &GeoVector16 { x: 20, y: 95, z: 0 },
            &GeoVector16 { x: 190, y: 115, z: 0 },
            &mut idxs,
            &mut cnt,
        );
        assert_eq!((cnt, &idxs[..3]), (3, &[1, 0, 4][..]));

        // Diagonal with crossY < lineY (adds y neighbour 3, then 0, then 4).
        cnt = 0;
        z.get_cube_indexes(
            &GeoVector16 { x: 95, y: 20, z: 0 },
            &GeoVector16 { x: 115, y: 190, z: 0 },
            &mut idxs,
            &mut cnt,
        );
        assert_eq!((cnt, &idxs[..3]), (3, &[3, 0, 4][..]));

        // Non-positive cubeXYSize fallback.
        let mut zero_cube = z;
        zero_cube.cube_xy_size = 0;
        cnt = 0;
        zero_cube.get_cube_indexes(
            &GeoVector16::default(),
            &GeoVector16 { x: 50, y: 50, z: 0 },
            &mut idxs,
            &mut cnt,
        );
        assert_eq!((cnt, idxs[0]), (1, 0));
    }

    #[test]
    fn geo_zone_pathway_build_and_lookup() {
        let mut z = make_zone(7, 1);
        let mk_pw = |id: i16, wp: i16| {
            let mut r = RawRecord::zeroed(24);
            r.set_i32_at(8, 7);
            r.set_i16_at(12, id);
            r.set_i16_at(14, wp);
            Some(r)
        };
        let mut map = RecordIndexMapContainer::default();
        // id 1 has waypoints 1 and 3 (gap at 2), plus an invalid waypoint 0.
        map.record_index_map
            .insert(7, vec![mk_pw(1, 0), mk_pw(1, 1), mk_pw(1, 3)]);
        assert!(z.build_pathway_record_index_by_record_map(&map));
        assert_eq!(z.pathway_index_info.count, 2);
        assert_eq!(z.get_pathway(0, 1), None);
        assert_eq!(z.get_pathway(2, 1), None);
        assert_eq!(z.get_pathway(1, 4), None);
        assert_eq!(z.get_pathway(1, 1).map(|r| r.i16_at(14)), Some(1));
        assert_eq!(z.get_pathway(1, 3).map(|r| r.i16_at(14)), Some(3));
        // Gap at waypoint 2 hits slot 0 (waypoint 1) -> mismatch crash branch -> None.
        assert_eq!(z.get_pathway(1, 2), None);
        // Null record slot branch.
        z.pathways[0] = None;
        assert_eq!(z.get_pathway(1, 1), None);
    }

    #[test]
    fn geo_zone_build_env_record_index_branches() {
        let mut z = make_zone(5, 1);
        let mut tables = RawTables::default();
        let mut env2_ok = RawRecord::zeroed(24).with_alias("e_btn");
        env2_ok.set_i16_at(2, 0); // "button"
        let mut env2_neg = RawRecord::zeroed(24).with_alias("e_neg");
        env2_neg.set_i16_at(2, -1);
        let mut place_ok = RawRecord::zeroed(24).with_alias("p_btn");
        place_ok.set_i16_at(2, 0); // "button"
        let mut place_chest = RawRecord::zeroed(24).with_alias("p_chest");
        place_chest.set_i16_at(2, 1); // "chest"
        tables.insert(ZONE_ENV2_LOADER_DEF, [(10, env2_ok), (11, env2_neg)].into());
        tables.insert(
            ZONE_ENV2_PLACE_LOADER_DEF,
            [(20, place_ok), (21, place_chest)].into(),
        );

        let mk_spawn = |id: i16, e2: u64, ep: u64| {
            let mut r = RawRecord::zeroed(40).with_alias("sp");
            r.set_i32_at(8, 5);
            r.set_i16_at(12, id);
            r.set_u64_at(24, e2);
            r.set_u64_at(32, ep);
            Some(r)
        };
        let mut map = RecordIndexMapContainer::default();
        map.record_index_map.insert(
            5,
            vec![
                mk_spawn(1, 999, 20), // missing env2
                mk_spawn(2, 11, 20),  // negative subtype
                mk_spawn(3, 10, 21),  // subtype name mismatch
                mk_spawn(4, 10, 20),  // valid
            ],
        );
        assert!(z.build_env_record_index_by_record_map(&map, &tables));
        assert_eq!(z.envs_index_info.count, 1);
        assert_eq!(z.envs_index_info.index_count, 5);
        assert_eq!(z.envs_index_info.indexes[4], 0);
        assert!(z.envs[0].env2.is_some());
    }

    #[test]
    fn geo_zone_validate_position_area_and_events() {
        let mut z = make_zone(3, 1);
        assert!(z.validate_position(&GeoVector16 { x: 0, y: 300, z: 0 }));
        assert!(!z.validate_position(&GeoVector16 { x: -1, y: 0, z: 0 }));

        let terrain = GeoDataTerrain::default();
        let mut area = RawRecord::zeroed(40);
        area.set_i16_at(12, 1);
        area.set_i16_at(24, 0);
        area.set_i16_at(26, 0);
        area.set_i16_at(28, 50);
        area.set_i16_at(30, 7);
        area.set_i16_at(32, 7);
        assert!(z.validate_area(&terrain, &area, &|_, _, _, _| {
            Some(GeoCell {
                floor: 40,
                ..Default::default()
            })
        }));
        assert!(!z.validate_area(&terrain, &area, &|_, _, _, _| None));
        assert!(!z.validate_area(&terrain, &area, &|_, _, _, _| {
            Some(GeoCell {
                floor: 60,
                ..Default::default()
            })
        }));

        // validateZoneNpcSpawnEvent: unique vs duplicate.
        let mk_nse = |spawn: u64| {
            let mut r = RawRecord::zeroed(32);
            r.set_u64_at(24, spawn);
            Some(r)
        };
        z.npc_spawn_events = vec![mk_nse(100), mk_nse(200)];
        z.npc_spawn_event_index_info.count = 2;
        assert!(z.validate_zone_npc_spawn_event());
        z.npc_spawn_events = vec![mk_nse(100), mk_nse(100)];
        assert!(!z.validate_zone_npc_spawn_event());

        // validateZoneEvent: valid chain vs null/missing-next/mismatch-max.
        let mk_ev = |id: i8| {
            let mut r = RawRecord::zeroed(24);
            r.set_i8_at(12, id);
            Some(r)
        };
        z.events = vec![mk_ev(1), mk_ev(2)];
        z.events_index_info.count = 2;
        assert!(z.validate_zone_event());
        z.events = vec![None, mk_ev(3)];
        assert!(z.validate_zone_event());
    }
}
