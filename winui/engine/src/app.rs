use anyhow::{Context, Result, bail, ensure};
use rusty_keys_engine::{
    design::{Design, Effect, Profile, Settings},
    output::Output,
    synth::Stroke,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(PartialEq, Eq)]
struct Revision {
    length: u64,
    created: u64,
    modified: u64,
}

fn revision(path: &Path) -> Result<Option<Revision>> {
    let meta = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    ensure!(meta.is_file(), "The design file is not a regular file.");
    ensure!(
        meta.len() <= 8 * 1024 * 1024,
        "The design file exceeds 8 MiB."
    );
    Ok(Some(Revision {
        length: meta.len(),
        created: meta.creation_time(),
        modified: meta.last_write_time(),
    }))
}

fn backup(path: &Path, expected: &Revision) -> Result<PathBuf> {
    ensure!(
        revision(path)?.as_ref() == Some(expected) && Settings::load(path).is_err(),
        "The original design changed. Reload it before enabling saving."
    );
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let name = path.with_extension(format!("backup-{timestamp}.json"));
    let mut file = fs::File::create_new(&name)?;
    file.write_all(&fs::read(path)?)?;
    file.sync_all()?;
    Ok(name)
}

pub struct Engine {
    output: Output,
    settings: Settings,
    loaded: bool,
    previous: Option<Revision>,
    problem: Option<String>,
    temporary_changes: bool,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            output: Output::new(&()),
            settings: Settings {
                muted: true,
                ..Settings::default()
            },
            loaded: false,
            previous: None,
            problem: None,
            temporary_changes: false,
        }
    }
}

fn stroke(request: &Value) -> Result<Stroke> {
    match request["stroke"].as_str() {
        Some("Tap") => Ok(Stroke::Tap),
        Some("Space") => Ok(Stroke::Space),
        Some("Enter") => Ok(Stroke::Return),
        Some("Erase") => Ok(Stroke::Erase),
        _ => bail!("Choose a preview strike."),
    }
}

fn edit(settings: &mut Settings, request: &Value) -> Result<()> {
    let op = request["op"].as_str().context("Missing action.")?;
    if op == "mix" {
        let d: Design = serde_json::from_value(request["design"].clone())?;
        ensure!(
            d.volume <= 100
                && d.accents <= 100
                && (-8..=8).contains(&d.pitch)
                && (40..=180).contains(&d.release)
                && d.color < 6
                && (10..=100).contains(&d.strength)
                && (180..=1200).contains(&d.trail),
            "A control is outside its supported range."
        );
        let muted = request["muted"]
            .as_bool()
            .context("Missing mute setting.")?;
        let reduced = request["reduced"]
            .as_bool()
            .context("Missing motion setting.")?;
        settings.design = d;
        settings.muted = muted;
        settings.reduced = reduced;
        return Ok(());
    }
    let name = request["name"].as_str().context("Enter a preset name.")?;
    if op == "save" {
        return settings.add(name);
    }
    let index = settings
        .presets
        .iter()
        .position(|p| p.name == name)
        .context("Preset no longer exists. Refresh the list.")?;
    ensure!(
        request["expected"] == json!(settings.presets[index].design),
        "The selected preset changed. Review it again."
    );
    ensure!(
        op == "apply" || request["confirmed"] == true,
        "Confirm the preset change first."
    );
    match op {
        "apply" => settings.design = settings.presets[index].design,
        "replace" => settings.presets[index].design = settings.design,
        "delete" => {
            settings.presets.remove(index);
        }
        _ => bail!("Unknown design action."),
    }
    Ok(())
}

impl Engine {
    fn read(&mut self, path: &Path) {
        self.output.hush();
        self.loaded = true;
        self.problem = None;
        self.previous = None;
        self.temporary_changes = false;
        let result = revision(path).and_then(|stamp| {
            self.previous = stamp;
            Settings::load(path)
        });
        self.settings = result.unwrap_or_else(|error| {
            self.problem = Some(format!(
                "Temporary controls only. Could not load design.json: {error:#}"
            ));
            Settings {
                muted: true,
                ..Settings::default()
            }
        });
    }

    fn profile(&mut self, path: &Path, request: &Value) -> Result<Value> {
        let op = request["op"].as_str().context("Missing action.")?;
        let mut backed_up = None;
        if op == "load" || op == "reload" {
            if op == "reload" {
                ensure!(
                    request["confirmed"] == true,
                    "Review unsaved changes first."
                );
            }
            if !self.loaded || op == "reload" {
                self.read(path);
            }
        } else {
            ensure!(self.loaded, "Reload your design before making changes.");
            let mut next = Settings {
                design: self.settings.design,
                muted: self.settings.muted,
                reduced: self.settings.reduced,
                presets: self.settings.presets.clone(),
            };
            if op == "recover" {
                ensure!(
                    self.problem.is_some() && request["confirmed"] == true,
                    "Review and confirm the backup first."
                );
                let stamp = self
                    .previous
                    .as_ref()
                    .context("Move or repair design.json first, then reload.")?;
                backed_up =
                    Some(backup(path, stamp).context("Could not back up the original file")?);
            } else {
                edit(&mut next, request)?;
            }
            if self.problem.is_none() || op == "recover" {
                ensure!(
                    revision(path)? == self.previous,
                    "Designs changed elsewhere. Reload them in Presets before saving."
                );
                ensure!(
                    serde_json::to_vec_pretty(&next)?.len() <= 8 * 1024 * 1024,
                    "The design file is full. Delete an unused preset."
                );
                next.save(path).context("Could not save design changes")?;
                self.previous = revision(path)?;
                self.problem = None;
                self.temporary_changes = false;
            } else {
                self.temporary_changes |= next != self.settings;
            }
            self.settings = next;
        }
        if self.settings.muted || self.settings.design.volume == 0 || op == "apply" {
            self.output.hush();
        }
        let mut result = json!({"temporary_changes":self.temporary_changes});
        if op != "mix" {
            let effects = [Effect::Rings, Effect::Bars, Effect::Ribbon, Effect::Off];
            result["settings"] = json!(self.settings);
            result["profiles"] =
                json!(Profile::ALL.map(|p| json!({"name":p.name(), "character":p.character()})));
            result["effects"] = json!(effects.map(Effect::name));
            result["problem"] = json!(self.problem);
            result["can_recover"] = json!(self.problem.is_some() && self.previous.is_some());
            result["backup"] = json!(backed_up);
            result["path"] = json!(path);
        }
        Ok(result)
    }

    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        let op = request["op"].as_str().context("Missing action.")?;
        if matches!(op, "hit" | "status") {
            if let Some(Err(error)) = self.output.status() {
                bail!("Check Windows sound output. {error}");
            }
            if op == "hit" {
                let stroke = stroke(request)?;
                if stroke.audible(self.settings.design, self.settings.muted) {
                    self.output.hit(self.settings.design, stroke);
                }
            }
            return Ok(Value::Null);
        }
        if op == "hush" {
            self.output.hush();
            return Ok(Value::Null);
        }
        if op == "mix" && (request["muted"] == true || request["design"]["volume"] == 0) {
            self.output.hush();
            self.settings.muted = true;
        }
        let path = crate::data_dir()?.join("design.json");
        self.profile(&path, request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_round_trip_keeps_preferences_separate_and_never_serializes_pad_data() {
        let mut settings = Settings::default();
        edit(
            &mut settings,
            &json!({"op":"save","name":" Dawn ","pad":"not a setting"}),
        )
        .unwrap();
        let mut mix = json!({"op":"mix","design":Design::default(),"muted":true,"reduced":true});
        mix["design"]["profile"] = json!("Glass");
        edit(&mut settings, &mix).unwrap();
        assert!(edit(&mut settings, &json!({"op":"save","name":"DAWN"})).is_err());
        edit(
            &mut settings,
            &json!({"op":"apply","name":"Dawn","expected":Design::default()}),
        )
        .unwrap();
        assert_eq!(settings.design.profile, Profile::Felt);
        assert!(settings.muted && settings.reduced);
        assert!(
            !serde_json::to_string(&settings)
                .unwrap()
                .contains("not a setting")
        );
    }

    #[test]
    fn invalid_or_missing_target_never_overwrites_a_design() {
        let mut settings = Settings::default();
        settings.add("Keep").unwrap();
        let mut mix = json!({"op":"mix","design":Design::default(),"muted":true,"reduced":false});
        mix["design"]["release"] = json!(0);
        assert!(edit(&mut settings, &mix).is_err());
        assert!(edit(&mut settings, &json!({"op":"delete","name":"Gone"})).is_err());
        assert!(
            edit(
                &mut settings,
                &json!({"op":"delete","name":"Keep","expected":Design::default()})
            )
            .is_err()
        );
        assert!(
            edit(
                &mut settings,
                &json!({"op":"replace","name":"Keep","confirmed":true,"expected":{}})
            )
            .is_err()
        );
        assert_eq!(settings.presets[0].design, settings.design);
        assert!(!settings.muted);
    }

    #[test]
    fn idle_output_only_accepts_generic_strike_categories() {
        let mut engine = Engine::default();
        assert!(engine.handle(&json!({"op":"hit","stroke":"x"})).is_err());
        assert!(engine.handle(&json!({"op":"hit","stroke":"Enter"})).is_ok());
        assert!(engine.output.status().is_none());
    }

    #[test]
    fn damaged_file_keeps_changes_in_memory_until_confirmed_backup() -> Result<()> {
        let path =
            std::env::current_dir()?.join(format!("keys-{}-fixture.json", std::process::id()));
        fs::File::create_new(&path)?;
        let damaged = b"broken design";
        fs::write(&path, damaged)?;
        let mut engine = Engine::default();
        let load = json!({"op":"load"});
        let first = engine.profile(&path, &load)?;
        assert_eq!(first["settings"]["muted"], true);
        assert_eq!(first["can_recover"], true);
        engine.profile(&path, &json!({"op":"save","name":"Soft"}))?;
        let next = engine.profile(&path, &load)?;
        assert_eq!(next["temporary_changes"], true);
        assert_eq!(next["settings"]["presets"][0]["name"], "Soft");
        assert!(engine.profile(&path, &json!({"op":"recover"})).is_err());
        assert_eq!(fs::read(&path)?, damaged);
        let result = engine.profile(&path, &json!({"op":"recover","confirmed":true}))?;
        let backup = PathBuf::from(result["backup"].as_str().unwrap());
        assert_eq!(fs::read(&backup)?, damaged);
        assert_eq!(Settings::load(&path)?.presets[0].name, "Soft");
        fs::remove_file(backup)?;
        fs::remove_file(path)?;
        Ok(())
    }

    #[test]
    fn repaired_design_cannot_be_replaced_from_a_stale_recovery_prompt() -> Result<()> {
        let path =
            std::env::current_dir()?.join(format!("keys-{}-repair.json", std::process::id()));
        fs::File::create_new(&path)?;
        let mut engine = Engine::default();
        engine.profile(&path, &json!({"op":"load"}))?;
        let mut repaired = Settings::default();
        repaired.add("New")?;
        repaired.save(&path)?;
        assert!(
            engine
                .profile(&path, &json!({"op":"recover","confirmed":true}))
                .is_err()
        );
        assert_eq!(Settings::load(&path)?, repaired);
        fs::remove_file(path)?;
        Ok(())
    }
}
