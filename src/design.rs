use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Profile {
    Felt,
    Switch,
    Timber,
    Glass,
}

impl Profile {
    pub const ALL: [Self; 4] = [Self::Felt, Self::Switch, Self::Timber, Self::Glass];

    pub fn name(self) -> &'static str {
        match self {
            Self::Felt => "Felt",
            Self::Switch => "Switch",
            Self::Timber => "Timber",
            Self::Glass => "Glass",
        }
    }

    pub fn character(self) -> &'static str {
        match self {
            Self::Felt => "Low, cushioned thuds",
            Self::Switch => "Crisp click with a spring return",
            Self::Timber => "Warm, hollow wooden notes",
            Self::Glass => "Bright chimes with a long release",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    Rings,
    Bars,
    Ribbon,
    Off,
}

impl Effect {
    pub fn name(self) -> &'static str {
        match self {
            Self::Rings => "Rings",
            Self::Bars => "Bars",
            Self::Ribbon => "Ribbon",
            Self::Off => "Off",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Design {
    pub profile: Profile,
    pub volume: u8,
    pub accents: u8,
    pub pitch: i8,
    pub release: u16,
    pub effect: Effect,
    pub color: usize,
    pub strength: u8,
    pub trail: u16,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            profile: Profile::Felt,
            volume: 35,
            accents: 90,
            pitch: 0,
            release: 100,
            effect: Effect::Rings,
            color: 1,
            strength: 75,
            trail: 580,
        }
    }
}

impl Design {
    fn normalize(&mut self) {
        self.volume = self.volume.min(100);
        self.accents = self.accents.min(100);
        self.pitch = self.pitch.clamp(-8, 8);
        self.release = self.release.clamp(40, 180);
        self.color = self.color.min(5);
        self.strength = self.strength.clamp(10, 100);
        self.trail = self.trail.clamp(180, 1200);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub design: Design,
}

// Only the controls and explicitly named presets can be serialized.
#[derive(Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub design: Design,
    pub muted: bool,
    pub reduced: bool,
    pub presets: Vec<Preset>,
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Self::decode(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    fn decode(bytes: &[u8]) -> Result<Self> {
        let mut settings: Self = serde_json::from_slice(bytes)?;
        settings.design.normalize();
        for preset in &mut settings.presets {
            preset.design.normalize();
        }
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        pulse_ui::save(path, serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn add(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        ensure!(
            !name.is_empty() && name.chars().count() <= 40 && !name.contains(char::is_control),
            "Enter a name of 1 to 40 characters."
        );
        ensure!(
            !self
                .presets
                .iter()
                .any(|p| p.name.to_lowercase() == name.to_lowercase()),
            "Name already used. Choose another or use Replace in Presets."
        );
        self.presets.push(Preset {
            name: name.to_owned(),
            design: self.design,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_presets_are_independent_of_current_mix_and_accessibility() {
        let mut settings = Settings::default();
        settings.design.profile = Profile::Glass;
        settings.add("  Late night  ").unwrap();
        settings.design.profile = Profile::Switch;
        settings.muted = true;
        settings.reduced = true;
        assert!(settings.add("late NIGHT").is_err());
        assert!(settings.add("   ").is_err());
        let mut loaded = Settings::decode(&serde_json::to_vec(&settings).unwrap()).unwrap();
        assert_eq!(loaded, settings);
        loaded.design = loaded.presets[0].design;
        assert_eq!(loaded.design.profile, Profile::Glass);
        assert!(loaded.muted && loaded.reduced);
    }

    #[test]
    fn restored_designs_are_bounded_before_use() {
        let loaded = Settings::decode(br#"{"design":{"volume":255,"pitch":-99},"presets":[{"name":"A","design":{"color":77,"release":0}}]}"#).unwrap();
        assert_eq!(loaded.design.volume, 100);
        assert_eq!(loaded.design.pitch, -8);
        assert_eq!(loaded.presets[0].design.color, 5);
        assert!(loaded.presets[0].design.release > 0);
    }
}
