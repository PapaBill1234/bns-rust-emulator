//! `GeoWorld.cpp` (lift files `geoworld_h.cpp`, `geoworld.h`): the env lookup of a geo region.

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
}
