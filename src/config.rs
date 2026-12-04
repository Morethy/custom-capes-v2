//! Seeds, settings and the per-finder toggles saved to `config/seedcracker.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const VERSION: &str = "26.3";

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Toggle {
    pub enabled: bool,
}

impl Toggle {
    const fn on() -> Self {
        Self { enabled: true }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum RenderType {
    Off,
    On,
    #[default]
    Xray,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    pub buried_treasure: Toggle,
    pub desert_temple: Toggle,
    pub end_city: Toggle,
    pub jungle_temple: Toggle,
    pub monument: Toggle,
    pub swamp_hut: Toggle,
    pub shipwreck: Toggle,
    pub outpost: Toggle,
    pub igloo: Toggle,
    pub trial_chambers: Toggle,
    pub end_pillars: Toggle,
    pub end_gateway: Toggle,
    pub dungeon: Toggle,
    pub emerald_ore: Toggle,
    pub desert_well: Toggle,
    pub warped_fungus: Toggle,
    pub biome: Toggle,
    pub render: RenderType,
    pub active: bool,
    pub debug: bool,
    pub anti_xray_bypass: bool,
    pub version: String,
    pub database_submits: bool,
    pub anonymus_submits: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            buried_treasure: Toggle::on(),
            desert_temple: Toggle::on(),
            end_city: Toggle::on(),
            jungle_temple: Toggle::on(),
            monument: Toggle::on(),
            swamp_hut: Toggle::on(),
            shipwreck: Toggle::on(),
            outpost: Toggle::on(),
            igloo: Toggle::on(),
            trial_chambers: Toggle::on(),
            end_pillars: Toggle::on(),
            end_gateway: Toggle::default(),
            dungeon: Toggle::on(),
            emerald_ore: Toggle::default(),
            desert_well: Toggle::default(),
            warped_fungus: Toggle::default(),
            biome: Toggle::default(),
            render: RenderType::Xray,
            active: true,
            debug: false,
            anti_xray_bypass: true,
            version: VERSION.to_owned(),
            database_submits: false,
            anonymus_submits: false,
        }
    }
}

impl Config {
    pub fn load(config_dir: &Path) -> Self {
        let path = config_dir.join("seedcracker.json");
        let Ok(bytes) = fs::read(&path) else {
            return Self::default();
        };
        match serde_json::from_slice::<Config>(&bytes) {
            Ok(mut config) => {
                if config.version != VERSION {
                    config.version = VERSION.to_owned();
                }
                config
            }
            Err(error) => {
                eprintln!(
                    "[seedcrackerx] config: {error}; resetting {}",
                    path.display()
                );
                let _ = fs::remove_file(path);
                Self::default()
            }
        }
    }

    pub fn save(&self, config_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(config_dir).map_err(|e| format!("{}: {e}", config_dir.display()))?;
        let path = config_dir.join("seedcracker.json");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn is_enabled(&self, kind: FeatureKind) -> bool {
        match kind {
            FeatureKind::BuriedTreasure => self.buried_treasure.enabled,
            FeatureKind::DesertTemple => self.desert_temple.enabled,
            FeatureKind::EndCity => self.end_city.enabled,
            FeatureKind::JungleTemple => self.jungle_temple.enabled,
            FeatureKind::Monument => self.monument.enabled,
            FeatureKind::SwampHut => self.swamp_hut.enabled,
            FeatureKind::Shipwreck => self.shipwreck.enabled,
            FeatureKind::Outpost => self.outpost.enabled,
            FeatureKind::Igloo => self.igloo.enabled,
            FeatureKind::TrialChambers => self.trial_chambers.enabled,
            FeatureKind::EndPillars => self.end_pillars.enabled,
            FeatureKind::EndGateway => self.end_gateway.enabled,
            FeatureKind::Dungeon => self.dungeon.enabled,
            FeatureKind::EmeraldOre => self.emerald_ore.enabled,
            FeatureKind::DesertWell => self.desert_well.enabled,
            FeatureKind::WarpedFungus => self.warped_fungus.enabled,
            FeatureKind::Biome => self.biome.enabled,
        }
    }

    pub fn set_enabled(&mut self, kind: FeatureKind, enabled: bool) {
        let toggle = match kind {
            FeatureKind::BuriedTreasure => &mut self.buried_treasure,
            FeatureKind::DesertTemple => &mut self.desert_temple,
            FeatureKind::EndCity => &mut self.end_city,
            FeatureKind::JungleTemple => &mut self.jungle_temple,
            FeatureKind::Monument => &mut self.monument,
            FeatureKind::SwampHut => &mut self.swamp_hut,
            FeatureKind::Shipwreck => &mut self.shipwreck,
            FeatureKind::Outpost => &mut self.outpost,
            FeatureKind::Igloo => &mut self.igloo,
            FeatureKind::TrialChambers => &mut self.trial_chambers,
            FeatureKind::EndPillars => &mut self.end_pillars,
            FeatureKind::EndGateway => &mut self.end_gateway,
            FeatureKind::Dungeon => &mut self.dungeon,
            FeatureKind::EmeraldOre => &mut self.emerald_ore,
            FeatureKind::DesertWell => &mut self.desert_well,
            FeatureKind::WarpedFungus => &mut self.warped_fungus,
            FeatureKind::Biome => &mut self.biome,
        };
        toggle.enabled = enabled;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureKind {
    BuriedTreasure,
    DesertTemple,
    EndCity,
    JungleTemple,
    Monument,
    SwampHut,
    Shipwreck,
    Outpost,
    Igloo,
    TrialChambers,
    EndPillars,
    EndGateway,
    Dungeon,
    EmeraldOre,
    DesertWell,
    WarpedFungus,
    Biome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Structures,
    Decorators,
    Biomes,
}

impl FeatureKind {
    pub const ALL: [FeatureKind; 17] = [
        FeatureKind::BuriedTreasure,
        FeatureKind::DesertTemple,
        FeatureKind::EndCity,
        FeatureKind::JungleTemple,
        FeatureKind::Monument,
        FeatureKind::SwampHut,
        FeatureKind::Shipwreck,
        FeatureKind::Outpost,
        FeatureKind::Igloo,
        FeatureKind::TrialChambers,
        FeatureKind::EndPillars,
        FeatureKind::EndGateway,
        FeatureKind::Dungeon,
        FeatureKind::EmeraldOre,
        FeatureKind::DesertWell,
        FeatureKind::WarpedFungus,
        FeatureKind::Biome,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::BuriedTreasure => "buried_treasure",
            Self::DesertTemple => "desert_temple",
            Self::EndCity => "end_city",
            Self::JungleTemple => "jungle_temple",
            Self::Monument => "monument",
            Self::SwampHut => "swamp_hut",
            Self::Shipwreck => "shipwreck",
            Self::Outpost => "outpost",
            Self::Igloo => "igloo",
            Self::TrialChambers => "trial_chambers",
            Self::EndPillars => "end_pillars",
            Self::EndGateway => "end_gateway",
            Self::Dungeon => "dungeon",
            Self::EmeraldOre => "emerald_ore",
            Self::DesertWell => "desert_well",
            Self::WarpedFungus => "warped_fungus",
            Self::Biome => "biome",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::BuriedTreasure => "Buried Treasure",
            Self::DesertTemple => "Desert Temple",
            Self::EndCity => "End City",
            Self::JungleTemple => "Jungle Temple",
            Self::Monument => "Monument",
            Self::SwampHut => "Swamp Hut",
            Self::Shipwreck => "Shipwreck",
            Self::Outpost => "Pillager Outpost",
            Self::Igloo => "Igloo",
            Self::TrialChambers => "Trial Chambers",
            Self::EndPillars => "End Pillars",
            Self::EndGateway => "End Gateway",
            Self::Dungeon => "Dungeon",
            Self::EmeraldOre => "Emerald Ore",
            Self::DesertWell => "Desert Well",
            Self::WarpedFungus => "Warped Fungus",
            Self::Biome => "Biome",
        }
    }

    pub const fn category(self) -> Category {
        match self {
            Self::BuriedTreasure
            | Self::DesertTemple
            | Self::EndCity
            | Self::JungleTemple
            | Self::Monument
            | Self::SwampHut
            | Self::Shipwreck
            | Self::Outpost
            | Self::Igloo
            | Self::TrialChambers => Category::Structures,
            Self::Biome => Category::Biomes,
            _ => Category::Decorators,
        }
    }

    /// The structure-set name in the game's data, if this finder records a structure start.
    pub const fn structure_set(self) -> Option<&'static str> {
        match self {
            Self::BuriedTreasure => Some("buried_treasures"),
            Self::DesertTemple => Some("desert_pyramids"),
            Self::EndCity => Some("end_cities"),
            Self::JungleTemple => Some("jungle_temples"),
            Self::Monument => Some("ocean_monuments"),
            Self::SwampHut => Some("swamp_huts"),
            Self::Shipwreck => Some("shipwrecks"),
            Self::Outpost => Some("pillager_outposts"),
            Self::Igloo => Some("igloos"),
            Self::TrialChambers => Some("trial_chambers"),
            _ => None,
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        if name == "pillager_outpost" {
            return Some(Self::Outpost);
        }
        Self::ALL.into_iter().find(|kind| kind.key() == name)
    }
}
