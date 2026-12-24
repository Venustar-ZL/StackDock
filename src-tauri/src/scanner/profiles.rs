//! Spring profiles a service can be started with, found in its configuration files.

use std::collections::BTreeSet;

use super::gradle::{parse_gradle_includes, parse_gradle_project_dirs};
use super::maven::parse_pom_xml;
use super::spring::{read_spring_kv, visit_properties, visit_yaml};
use super::*;
use crate::models::{SpringProfiles, SpringProfilesQuery};

/// Configuration files are small; anything larger is not worth reading for a list of names.
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

#[derive(Default)]
pub(crate) struct ProfileCollector {
    names: BTreeSet<String>,
    active: Vec<String>,
}

/// Splits `application-dev.yml` into the profile and whether it is YAML. The profile is empty for
/// the base file, and other files give `None`.
pub(crate) fn spring_config_file(name: &str) -> Option<(&str, bool)> {
    let (stem, ext) = name.rsplit_once('.')?;
    let is_yaml = match ext.to_ascii_lowercase().as_str() {
        "yml" | "yaml" => true,
        "properties" => false,
        _ => return None,
    };
    let rest = stem
        .strip_prefix("application")
        .or_else(|| stem.strip_prefix("bootstrap"))?;
    match rest.strip_prefix('-') {
        Some(profile) if !profile.is_empty() => Some((profile, is_yaml)),
        None if rest.is_empty() => Some(("", is_yaml)),
        _ => None,
    }
}

/// Names in a list or in an expression such as `prod & (eu | us)`.
fn names_in(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(|c: char| c.is_whitespace() || ",&|!()[]\"'".contains(c))
        .filter(|name| is_profile_name(name))
}

fn is_profile_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['$', '{', '}', '@', '*'])
}

impl ProfileCollector {
    pub(crate) fn add_file(&mut self, name: &str, content: &str) {
        let Some((profile, is_yaml)) = spring_config_file(name) else {
            return;
        };
        if is_profile_name(profile) {
            self.names.insert(profile.to_string());
        }
        let mut found: Vec<String> = Vec::new();
        let mut visit = |path: &[&str], value: &str| match path {
            ["spring", "config", "activate", "on-profile"] | ["spring", "profiles"] => {
                found.extend(names_in(value).map(str::to_string));
            }
            // The members of a group are not collected: they have files or sections of their own.
            ["spring", "profiles", "group", group] => {
                // A list index such as `prod[0]` in a properties file.
                let group = group.split('[').next().unwrap_or(group);
                if is_profile_name(group) {
                    found.push(group.to_string());
                }
            }
            _ => {}
        };
        if is_yaml {
            visit_yaml(content, &mut visit);
        } else {
            visit_properties(content, &mut visit);
        }
        self.names.extend(found);

        if profile.is_empty() {
            let active = read_spring_kv(content, is_yaml, &["spring", "profiles", "active"]);
            for name in active.iter().flat_map(|raw| names_in(raw)) {
                if !self.active.iter().any(|x| x == name) {
                    self.active.push(name.to_string());
                }
            }
        }
    }

    fn add_dir(&mut self, dir: &Path) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if spring_config_file(&name).is_none() {
                continue;
            }
            // Follows a link, unlike the metadata of the entry.
            let Ok(meta) = fs::metadata(entry.path()) else {
                continue;
            };
            if meta.is_file() && meta.len() <= MAX_CONFIG_BYTES {
                let content = fs::read(entry.path()).unwrap_or_default();
                self.add_file(&name, &String::from_utf8_lossy(&content));
            }
        }
    }

    pub(crate) fn finish(mut self) -> SpringProfiles {
        self.names.extend(self.active.iter().cloned());
        SpringProfiles {
            profiles: self.names.into_iter().collect(),
            active: self.active,
        }
    }
}

/// The folder of the module a Java service runs, or its root when it names none.
fn module_dir(query: &SpringProfilesQuery) -> PathBuf {
    let root = PathBuf::from(query.root_dir.trim());
    let module = query.module_name.trim();
    if module.is_empty() {
        return root;
    }
    if query.kind == "java_gradle" {
        let spec = format!(":{}", module.trim_start_matches(':'));
        let settings = fs::read_to_string(root.join("settings.gradle.kts"))
            .or_else(|_| fs::read_to_string(root.join("settings.gradle")))
            .unwrap_or_default();
        let spec = parse_gradle_includes(&settings)
            .into_iter()
            .find(|include| {
                include.eq_ignore_ascii_case(&spec)
                    || include
                        .rsplit(':')
                        .next()
                        .is_some_and(|leaf| leaf.eq_ignore_ascii_case(&spec[1..]))
            })
            .unwrap_or(spec);
        let rel = parse_gradle_project_dirs(&settings)
            .remove(&spec)
            .unwrap_or_else(|| spec[1..].replace(':', "/"));
        return root.join(rel);
    }
    let direct = root.join(module);
    if direct.is_dir() {
        return direct;
    }
    // Maven also accepts the artifact id of a module.
    maven_module_by_artifact(&root, module.trim_start_matches(':'), 2).unwrap_or(root)
}

fn maven_module_by_artifact(dir: &Path, artifact: &str, depth: u8) -> Option<PathBuf> {
    let pom = parse_pom_xml(&fs::read_to_string(dir.join("pom.xml")).ok()?);
    pom.modules.iter().find_map(|module| {
        let child = dir.join(module);
        let id = parse_pom_xml(&fs::read_to_string(child.join("pom.xml")).ok()?).artifact_id;
        if id.is_some_and(|id| id.eq_ignore_ascii_case(artifact)) {
            return Some(child);
        }
        (depth > 1)
            .then(|| maven_module_by_artifact(&child, artifact, depth - 1))
            .flatten()
    })
}

/// Read-only: lists the profiles named in the configuration files of a Java service.
pub fn list_spring_profiles(query: &SpringProfilesQuery) -> SpringProfiles {
    let mut found = ProfileCollector::default();
    let working = PathBuf::from(query.working_dir.trim());
    let module = if query.kind == "java_jar" {
        // A JAR usually runs from the build output of its module.
        ["target", "build/libs"]
            .iter()
            .find(|output| working.ends_with(output))
            .and_then(|output| {
                working
                    .ancestors()
                    .nth(Path::new(output).components().count())
            })
            .map(Path::to_path_buf)
            .unwrap_or_else(|| working.clone())
    } else {
        module_dir(query)
    };
    let resources = module.join("src").join("main").join("resources");
    let mut seen = HashSet::new();
    // Spring also reads the folder a service runs in, and `config` below it.
    for dir in [
        resources.join("config"),
        resources,
        module.join("config"),
        module,
        working.join("config"),
        working,
    ] {
        if dir.is_absolute() && seen.insert(normalize_path_key(&dir)) {
            found.add_dir(&dir);
        }
    }
    found.finish()
}
