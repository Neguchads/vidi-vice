// worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.

//! Bounded, data-only storage model for named vehicle builds.

pub const INITIAL_CAPACITY: usize = 10;
pub const MAX_CAPACITY: usize = 200;
pub const MAX_NAME_BYTES: usize = 64;
pub const MAX_SLOTS_PER_BUILD: usize = 256;
pub const MAX_LOOSE_PARTS_PER_BUILD: usize = 256;
pub const MAX_FILE_BYTES: usize = 256 * 1024;
const VERSION_V1: &str = "vidi-vehicle-builds=1";
const VERSION: &str = "vidi-vehicle-builds=2";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleBuild {
    pub name: String,
    pub model_hash: u64,
    pub kit_hash: Option<u32>,
    pub preset_hash: Option<u32>,
    pub dirt_bits: Option<u32>,
    /// `None` is a known empty slot. Unknown slots are omitted and make `complete` false.
    pub slots: Vec<SlotState>,
    /// Installed mod items that are not represented by a slot in the active kit.
    pub loose_parts: Vec<u32>,
    pub complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotState {
    pub slot_hash: u32,
    pub item_hash: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleBuildLibrary {
    pub capacity: usize,
    pub builds: Vec<VehicleBuild>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid(&'static str),
    Full,
    NotFound,
    DuplicateName,
}

impl Default for VehicleBuildLibrary {
    fn default() -> Self {
        Self {
            capacity: INITIAL_CAPACITY,
            builds: Vec::new(),
        }
    }
}

impl VehicleBuildLibrary {
    pub fn expand(&mut self) -> Result<usize, Error> {
        if self.capacity >= MAX_CAPACITY {
            return Err(Error::Full);
        }
        self.capacity = (self.capacity + 10).min(MAX_CAPACITY);
        Ok(self.capacity)
    }

    /// Adds a build in the first available logical slot. Duplicate names are rejected
    /// case-insensitively so UI lookup and persistence stay unambiguous.
    pub fn save(&mut self, mut build: VehicleBuild) -> Result<usize, Error> {
        normalize_build(&mut build)?;
        if self
            .builds
            .iter()
            .any(|old| old.name.eq_ignore_ascii_case(&build.name))
        {
            return Err(Error::DuplicateName);
        }
        if self.builds.len() >= self.capacity {
            return Err(Error::Full);
        }
        self.builds.push(build);
        Ok(self.builds.len() - 1)
    }

    pub fn replace(&mut self, index: usize, mut build: VehicleBuild) -> Result<(), Error> {
        let old = self.builds.get(index).ok_or(Error::NotFound)?;
        normalize_build(&mut build)?;
        if self
            .builds
            .iter()
            .enumerate()
            .any(|(i, entry)| i != index && entry.name.eq_ignore_ascii_case(&build.name))
        {
            return Err(Error::DuplicateName);
        }
        let _ = old;
        self.builds[index] = build;
        Ok(())
    }

    pub fn rename(&mut self, index: usize, name: &str) -> Result<(), Error> {
        let name = sanitize_name(name)?;
        if self
            .builds
            .iter()
            .enumerate()
            .any(|(i, entry)| i != index && entry.name.eq_ignore_ascii_case(&name))
        {
            return Err(Error::DuplicateName);
        }
        self.builds.get_mut(index).ok_or(Error::NotFound)?.name = name;
        Ok(())
    }

    pub fn delete(&mut self, index: usize) -> Result<VehicleBuild, Error> {
        if index >= self.builds.len() {
            return Err(Error::NotFound);
        }
        Ok(self.builds.remove(index))
    }

    pub fn serialize(&self) -> Result<String, Error> {
        validate_library(self)?;
        let mut out = format!("{VERSION}\ncapacity={}\n", self.capacity);
        for (index, build) in self.builds.iter().enumerate() {
            out.push_str(&format!(
                "build={index}|{}|{:016x}|{}|{}|{}|{}\n",
                hex_encode(build.name.as_bytes()),
                build.model_hash,
                opt_hex(build.kit_hash),
                opt_hex(build.preset_hash),
                opt_hex(build.dirt_bits),
                u8::from(build.complete)
            ));
            for slot in &build.slots {
                out.push_str(&format!(
                    "slot={index}|{:08x}|{}\n",
                    slot.slot_hash,
                    slot.item_hash
                        .map_or_else(|| "-".to_string(), |v| format!("{v:08x}"))
                ));
            }
            for part in &build.loose_parts {
                out.push_str(&format!("loose={index}|{part:08x}\n"));
            }
            out.push_str("end\n");
        }
        if out.len() > MAX_FILE_BYTES {
            return Err(Error::Invalid("file too large"));
        }
        Ok(out)
    }

    /// Strict parser. Callers should replace live state only after this returns `Ok`.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > MAX_FILE_BYTES {
            return Err(Error::Invalid("file too large"));
        }
        let mut lines = text.lines();
        let supports_loose_parts = match lines.next() {
            Some(VERSION) => true,
            Some(VERSION_V1) => false,
            _ => return Err(Error::Invalid("unsupported version")),
        };
        let capacity = lines
            .next()
            .and_then(|line| line.strip_prefix("capacity="))
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|n| valid_capacity(*n))
            .ok_or(Error::Invalid("invalid capacity"))?;
        let mut builds = Vec::new();
        let mut current: Option<VehicleBuild> = None;
        for line in lines {
            if line == "end" {
                let build = current.take().ok_or(Error::Invalid("unexpected end"))?;
                builds.push(build);
                if builds.len() > capacity {
                    return Err(Error::Invalid("capacity exceeded"));
                }
                continue;
            }
            if let Some(value) = line.strip_prefix("build=") {
                if current.is_some() {
                    return Err(Error::Invalid("nested build"));
                }
                let fields: Vec<_> = value.split('|').collect();
                if fields.len() != 7 || fields[0].parse::<usize>().ok() != Some(builds.len()) {
                    return Err(Error::Invalid("invalid build record"));
                }
                let name = String::from_utf8(hex_decode(fields[1])?)
                    .map_err(|_| Error::Invalid("invalid name encoding"))?;
                let name = sanitize_name(&name)?;
                let model_hash = u64::from_str_radix(fields[2], 16)
                    .map_err(|_| Error::Invalid("invalid model hash"))?;
                if model_hash == 0 {
                    return Err(Error::Invalid("zero model hash"));
                }
                current = Some(VehicleBuild {
                    name,
                    model_hash,
                    kit_hash: parse_opt_hex(fields[3])?,
                    preset_hash: parse_opt_hex(fields[4])?,
                    dirt_bits: parse_opt_hex(fields[5])?,
                    complete: match fields[6] {
                        "0" => false,
                        "1" => true,
                        _ => return Err(Error::Invalid("invalid completeness")),
                    },
                    slots: Vec::new(),
                    loose_parts: Vec::new(),
                });
                continue;
            }
            if let Some(value) = line.strip_prefix("loose=") {
                if !supports_loose_parts {
                    return Err(Error::Invalid("loose parts in v1 record"));
                }
                let build = current
                    .as_mut()
                    .ok_or(Error::Invalid("loose part outside build"))?;
                let fields: Vec<_> = value.split('|').collect();
                if fields.len() != 2 || fields[0].parse::<usize>().ok() != Some(builds.len()) {
                    return Err(Error::Invalid("invalid loose part record"));
                }
                let item = u32::from_str_radix(fields[1], 16)
                    .map_err(|_| Error::Invalid("invalid loose part hash"))?;
                if item == 0
                    || build.loose_parts.contains(&item)
                    || build.loose_parts.len() >= MAX_LOOSE_PARTS_PER_BUILD
                {
                    return Err(Error::Invalid("duplicate or invalid loose part"));
                }
                build.loose_parts.push(item);
                continue;
            }
            if let Some(value) = line.strip_prefix("slot=") {
                let build = current
                    .as_mut()
                    .ok_or(Error::Invalid("slot outside build"))?;
                let fields: Vec<_> = value.split('|').collect();
                if fields.len() != 3 || fields[0].parse::<usize>().ok() != Some(builds.len()) {
                    return Err(Error::Invalid("invalid slot record"));
                }
                let slot = u32::from_str_radix(fields[1], 16)
                    .map_err(|_| Error::Invalid("invalid slot hash"))?;
                let item = if fields[2] == "-" {
                    None
                } else {
                    Some(
                        u32::from_str_radix(fields[2], 16)
                            .map_err(|_| Error::Invalid("invalid item hash"))?,
                    )
                };
                if slot == 0
                    || item == Some(0)
                    || build.slots.iter().any(|old| old.slot_hash == slot)
                    || build.slots.len() >= MAX_SLOTS_PER_BUILD
                {
                    return Err(Error::Invalid("duplicate or invalid slot"));
                }
                build.slots.push(SlotState {
                    slot_hash: slot,
                    item_hash: item,
                });
                continue;
            }
            return Err(Error::Invalid("unknown record"));
        }
        if current.is_some() {
            return Err(Error::Invalid("unterminated build"));
        }
        let library = Self { capacity, builds };
        validate_library(&library)?;
        Ok(library)
    }
}

fn normalize_build(build: &mut VehicleBuild) -> Result<(), Error> {
    build.name = sanitize_name(&build.name)?;
    if build.model_hash == 0 {
        return Err(Error::Invalid("zero model hash"));
    }
    if build.slots.len() > MAX_SLOTS_PER_BUILD
        || build
            .slots
            .iter()
            .any(|slot| slot.slot_hash == 0 || slot.item_hash == Some(0))
    {
        return Err(Error::Invalid("invalid slots"));
    }
    if build.loose_parts.len() > MAX_LOOSE_PARTS_PER_BUILD || build.loose_parts.contains(&0) {
        return Err(Error::Invalid("invalid loose parts"));
    }
    build.slots.sort_unstable_by_key(|slot| slot.slot_hash);
    build.loose_parts.sort_unstable();
    if build
        .slots
        .windows(2)
        .any(|pair| pair[0].slot_hash == pair[1].slot_hash)
    {
        return Err(Error::Invalid("duplicate slots"));
    }
    if build.loose_parts.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(Error::Invalid("duplicate loose parts"));
    }
    Ok(())
}

fn validate_library(library: &VehicleBuildLibrary) -> Result<(), Error> {
    if !valid_capacity(library.capacity) || library.builds.len() > library.capacity {
        return Err(Error::Invalid("invalid library capacity"));
    }
    let mut names = Vec::new();
    for build in &library.builds {
        let mut copy = build.clone();
        normalize_build(&mut copy)?;
        if copy != *build {
            return Err(Error::Invalid("build is not normalized"));
        }
        if names
            .iter()
            .any(|name: &String| name.eq_ignore_ascii_case(&build.name))
        {
            return Err(Error::DuplicateName);
        }
        names.push(build.name.clone());
    }
    Ok(())
}

pub fn sanitize_name(value: &str) -> Result<String, Error> {
    let name: String = value
        .chars()
        .filter(|c| !c.is_control() && *c != '|' && *c != '\n' && *c != '\r')
        .collect();
    let name = name.trim();
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return Err(Error::Invalid("invalid name"));
    }
    Ok(name.to_string())
}

fn valid_capacity(capacity: usize) -> bool {
    (INITIAL_CAPACITY..=MAX_CAPACITY).contains(&capacity) && capacity % 10 == 0
}
fn opt_hex(value: Option<u32>) -> String {
    value.map_or_else(|| "-".to_string(), |v| format!("{v:08x}"))
}
fn parse_opt_hex(value: &str) -> Result<Option<u32>, Error> {
    if value == "-" {
        Ok(None)
    } else {
        u32::from_str_radix(value, 16)
            .map(Some)
            .map_err(|_| Error::Invalid("invalid optional hash"))
    }
}
fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn hex_decode(value: &str) -> Result<Vec<u8>, Error> {
    if value.len() % 2 != 0 || value.len() > MAX_NAME_BYTES * 2 {
        return Err(Error::Invalid("invalid name encoding"));
    }
    (0..value.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&value[i..i + 2], 16)
                .map_err(|_| Error::Invalid("invalid name encoding"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> VehicleBuild {
        VehicleBuild {
            name: "Vice GT".into(),
            model_hash: 0x1234,
            kit_hash: Some(7),
            preset_hash: Some(0x89ab_cdef),
            dirt_bits: Some(0x3f800000),
            slots: vec![
                SlotState {
                    slot_hash: 10,
                    item_hash: Some(20),
                },
                SlotState {
                    slot_hash: 11,
                    item_hash: None,
                },
            ],
            loose_parts: vec![30],
            complete: true,
        }
    }
    #[test]
    fn round_trip_and_empty_slots_are_explicit() {
        let mut library = VehicleBuildLibrary::default();
        library.save(sample()).unwrap();
        let text = library.serialize().unwrap();
        assert!(text.contains("slot=0|0000000b|-"));
        assert!(text.contains("00000007|89abcdef|3f800000"));
        assert_eq!(VehicleBuildLibrary::parse(&text).unwrap(), library);
    }

    #[test]
    fn version_one_builds_load_without_loose_parts_and_save_as_version_two() {
        let legacy = concat!(
            "vidi-vehicle-builds=1\n",
            "capacity=10\n",
            "build=0|56696365204754|0000000000001234|00000007|-|3f800000|0\n",
            "slot=0|0000000a|00000014\n",
            "end\n",
        );
        let library = VehicleBuildLibrary::parse(legacy).unwrap();
        assert!(library.builds[0].loose_parts.is_empty());
        assert!(library.serialize().unwrap().starts_with(VERSION));
    }
    #[test]
    fn malformed_input_does_not_mutate_existing_library() {
        let mut library = VehicleBuildLibrary::default();
        library.save(sample()).unwrap();
        let before = library.clone();
        for text in [
            "",
            "vidi-vehicle-builds=99\ncapacity=10\n",
            "vidi-vehicle-builds=1\ncapacity=10\nbuild=0|41|0000000000000000|-|-|-|1\nend\n",
            &"x".repeat(MAX_FILE_BYTES + 1),
        ] {
            assert!(VehicleBuildLibrary::parse(text).is_err());
            assert_eq!(library, before);
        }
    }
    #[test]
    fn names_are_sanitized_and_unique() {
        assert_eq!(sanitize_name("  GT\n  ").unwrap(), "GT");
        assert!(sanitize_name("\n\t").is_err());
        let mut library = VehicleBuildLibrary::default();
        library.save(sample()).unwrap();
        let mut duplicate = sample();
        duplicate.name = "vice gt".into();
        assert_eq!(library.save(duplicate), Err(Error::DuplicateName));
    }
    #[test]
    fn capacity_expands_from_ten_to_two_hundred() {
        let mut library = VehicleBuildLibrary::default();
        for expected in (20..=200).step_by(10) {
            assert_eq!(library.expand().unwrap(), expected);
        }
        assert_eq!(library.expand(), Err(Error::Full));
    }
    #[test]
    fn failed_rename_replace_and_delete_leave_entries_intact() {
        let mut library = VehicleBuildLibrary::default();
        library.save(sample()).unwrap();
        let before = library.clone();
        assert!(library.rename(4, "missing").is_err());
        assert!(library.replace(4, sample()).is_err());
        assert!(library.delete(4).is_err());
        assert_eq!(library, before);
    }
}
