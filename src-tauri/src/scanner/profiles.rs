//! Spring profiles a service can be started with, found in its configuration files.

use std::collections::{BTreeMap, BTreeSet};

use super::gradle::{parse_gradle_includes, parse_gradle_project_dirs};
use super::jar::{command_jar, jar_configs};
use super::maven::parse_pom_xml;
use super::spring::{read_spring_kv, visit_properties, visit_yaml};
use super::*;
use crate::models::{SpringProfiles, SpringProfilesQuery};

/// Configuration files are small; anything larger is not worth reading for a few values.
pub(super) const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// The Spring configuration of a service. Later parts override earlier ones.
#[derive(Default)]
pub(super) struct SpringConfigs {
    parts: Vec<ConfigPart>,
}

/// One document of a configuration file. A file has several when `---` divides it.
struct ConfigPart {
    /// The profile in the file name, empty for the base file.
    profile: String,
    /// The profiles a section is for, none if they cannot be told. `None` without a condition.
    section: Option<Vec<String>>,
    is_yaml: bool,
    content: String,
}

impl ConfigPart {
    fn get(&self, path: &[&str]) -> Option<String> {
        read_spring_kv(&self.content, self.is_yaml, path)
    }
}

fn split_documents(content: &str, is_yaml: bool) -> Vec<String> {
    let mut documents = vec![String::new()];
    for line in content.lines() {
        let divider = match line.trim_end() {
            "---" => is_yaml,
            "#---" | "!---" => !is_yaml,
            _ => false,
        };
        if divider {
            documents.push(String::new());
        } else if let Some(document) = documents.last_mut() {
            document.push_str(line);
            document.push('\n');
        }
    }
    documents
}

/// Splits `application-dev.yml` into the profile and whether it is YAML. The profile is empty for
/// the base file, and other files give `None`.
pub(super) fn spring_config_file(name: &str) -> Option<(&str, bool)> {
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

/// In one folder `application` overrides `bootstrap`, and `.properties` overrides YAML.
pub(super) fn config_rank(name: &str) -> (bool, bool) {
    (
        name.starts_with("application"),
        name.to_ascii_lowercase().ends_with(".properties"),
    )
}

impl SpringConfigs {
    /// Files of one folder, sorted by [`config_rank`], from the lowest precedence to the highest.
    pub(super) fn add(&mut self, name: &str, content: &str) {
        let Some((profile, is_yaml)) = spring_config_file(name) else {
            return;
        };
        for content in split_documents(content, is_yaml) {
            let condition = read_spring_kv(
                &content,
                is_yaml,
                &["spring", "config", "activate", "on-profile"],
            )
            .or_else(|| read_spring_kv(&content, is_yaml, &["spring", "profiles"]));
            self.parts.push(ConfigPart {
                profile: profile.to_string(),
                section: condition.map(|names| {
                    if names.contains(['!', '&']) {
                        Vec::new()
                    } else {
                        names_in(&names).map(str::to_string).collect()
                    }
                }),
                is_yaml,
                content,
            });
        }
    }

    fn add_dir(&mut self, dir: &Path) {
        let mut names: Vec<String> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| spring_config_file(name).is_some())
            .collect();
        names.sort_by_key(|name| config_rank(name));
        for name in names {
            let path = dir.join(&name);
            if fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_CONFIG_BYTES) {
                let content = fs::read(&path).unwrap_or_default();
                self.add(&name, &String::from_utf8_lossy(&content));
            }
        }
    }

    /// The last value for a key among the files of one profile, or the base files for `""`. Files
    /// named after the profile come before sections in the base files.
    fn value_in(&self, profile: &str, path: &[&str]) -> Option<String> {
        self.parts
            .iter()
            .rev()
            .find_map(|part| {
                (part.profile == profile && part.section.is_none())
                    .then(|| part.get(path))
                    .flatten()
            })
            .or_else(|| {
                self.parts.iter().rev().find_map(|part| {
                    let names = part.section.as_ref()?;
                    (part.profile.is_empty() && names.iter().any(|name| name == profile))
                        .then(|| part.get(path))
                        .flatten()
                })
            })
    }

    fn port_in(&self, profile: &str) -> Option<u16> {
        self.value_in(profile, &["server", "port"])?
            .parse()
            .ok()
            .filter(|port| *port > 0)
    }

    /// The profiles the project activates itself.
    pub(super) fn active(&self) -> Vec<String> {
        let raw = self
            .value_in("", &["spring", "profiles", "active"])
            .unwrap_or_default();
        let mut active: Vec<String> = Vec::new();
        for name in names_in(&raw) {
            if !active.iter().any(|x| x == name) {
                active.push(name.to_string());
            }
        }
        active
    }

    /// A value as the service sees it with the profiles the project activates.
    pub(super) fn value(&self, path: &[&str]) -> Option<String> {
        self.active()
            .iter()
            .rev()
            .find_map(|profile| self.value_in(profile, path))
            .or_else(|| self.value_in("", path))
    }

    pub(super) fn profiles(&self) -> SpringProfiles {
        let active = self.active();
        let mut names: BTreeSet<String> = active.iter().cloned().collect();
        for part in &self.parts {
            if is_profile_name(&part.profile) {
                names.insert(part.profile.clone());
            }
            let mut visit = |path: &[&str], value: &str| match path {
                ["spring", "config", "activate", "on-profile"] | ["spring", "profiles"] => {
                    names.extend(names_in(value).map(str::to_string));
                }
                // The members of a group are not collected: they have files or sections of
                // their own.
                ["spring", "profiles", "group", group] => {
                    // A list index such as `prod[0]` in a properties file.
                    let group = group.split('[').next().unwrap_or(group);
                    if is_profile_name(group) {
                        names.insert(group.to_string());
                    }
                }
                _ => {}
            };
            if part.is_yaml {
                visit_yaml(&part.content, &mut visit);
            } else {
                visit_properties(&part.content, &mut visit);
            }
        }
        let ports: BTreeMap<String, u16> = names
            .iter()
            .filter_map(|name| Some((name.clone(), self.port_in(name)?)))
            .collect();
        SpringProfiles {
            port: self.port_in(""),
            ports,
            profiles: names.into_iter().collect(),
            active,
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

/// The module a JAR was built in, when it still lies in the build output.
fn module_of_output(dir: &Path) -> Option<&Path> {
    if dir.ends_with("target") {
        dir.parent()
    } else if dir.ends_with("build/libs") {
        dir.parent()?.parent()
    } else {
        None
    }
}

/// Read-only: lists the profiles named in the configuration files of a Java service.
pub fn list_spring_profiles(query: &SpringProfilesQuery) -> SpringProfiles {
    let working = PathBuf::from(query.working_dir.trim());
    let jar = (query.kind == "java_jar")
        .then(|| command_jar(&query.command, &working))
        .flatten()
        .and_then(|path| jar_configs(&path));
    let mut dirs = Vec::new();
    let mut configs = match jar {
        // What was packed counts, not what the sources say by now.
        Some(configs) => configs,
        None => {
            let module = if query.kind == "java_jar" {
                module_of_output(&working).map(Path::to_path_buf)
            } else {
                Some(module_dir(query))
            };
            if let Some(module) = module {
                let resources = module.join("src").join("main").join("resources");
                dirs.extend([resources.clone(), resources.join("config")]);
                dirs.extend([module.clone(), module.join("config")]);
            }
            SpringConfigs::default()
        }
    };
    // Spring also reads the folder a service runs in, and `config` below it.
    dirs.extend([working.clone(), working.join("config")]);
    let mut seen = HashSet::new();
    for dir in dirs {
        if dir.is_absolute() && seen.insert(normalize_path_key(&dir)) {
            configs.add_dir(&dir);
        }
    }
    configs.profiles()
}
