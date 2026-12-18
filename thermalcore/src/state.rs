use serde::{ Deserialize, Serialize };

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ThermalState {
    Normal,
    Rising,
    Controlled,
    Critical,
    Recovery,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub enum MitigationTier {
    None,
    Gentle,
    Moderate,
    Emergency,
}
