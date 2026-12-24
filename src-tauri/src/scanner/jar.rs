//! Executable JARs: finding them in build output, and reading what one needs to run.

use std::io::{Read, Seek};

use zip::ZipArchive;

use super::profiles::{config_rank, spring_config_file, SpringConfigs, MAX_CONFIG_BYTES};
use super::*;
use crate::models::JarInfo;
use crate::process::split_jvm_args;

/// The start command for a JAR in the working directory.
fn jar_command(file_name: &str) -> String {
    let plain = file_name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c));
    if plain {
        format!("java -jar {file_name}")
    } else {
        format!("java -jar \"{file_name}\"")
    }
}

/// The JAR a command starts with `-jar`.
pub(crate) fn command_jar(command: &str, working_dir: &Path) -> Option<PathBuf> {
    let jar = split_jvm_args(command)
        .into_iter()
        .skip_while(|token| token != "-jar")
        .nth(1)?;
    Some(working_dir.join(jar))
}

fn read_entry<R: Read + Seek>(jar: &mut ZipArchive<R>, name: &str, limit: u64) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    jar.by_name(name)
        .ok()?
        .take(limit)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

/// A main attribute of the manifest. Long values continue on lines that start with a space.
fn manifest_value(manifest: &str, key: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for line in manifest.lines().take_while(|line| !line.is_empty()) {
        if let Some(rest) = line.strip_prefix(' ') {
            if let Some(value) = found.as_mut() {
                value.push_str(rest);
            }
        } else if found.is_some() {
            break;
        } else if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case(key) {
                found = Some(value.trim_start().to_string());
            }
        }
    }
    found
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// The Java release a class was compiled for.
fn class_release<R: Read + Seek>(jar: &mut ZipArchive<R>, class: &str) -> Option<u16> {
    let path = format!("{}.class", class.replace('.', "/"));
    let bytes = read_entry(jar, &format!("BOOT-INF/classes/{path}"), 8)
        .or_else(|| read_entry(jar, &path, 8))?;
    match bytes[..] {
        [0xCA, 0xFE, 0xBA, 0xBE, _, _, high, low] => {
            u16::from_be_bytes([high, low]).checked_sub(44)
        }
        _ => None,
    }
}

/// Spring reads the root of the classpath and `config` below it.
fn read_configs<R: Read + Seek>(jar: &mut ZipArchive<R>) -> SpringConfigs {
    let mut found: Vec<(usize, String, String)> = jar
        .file_names()
        .flatten()
        .filter_map(|entry| {
            let (dir, name) = entry.rsplit_once('/').unwrap_or(("", &entry));
            let order = ["", "BOOT-INF/classes", "config", "BOOT-INF/classes/config"]
                .iter()
                .position(|known| *known == dir)?;
            spring_config_file(name)?;
            Some((order, name.to_string(), entry.to_string()))
        })
        .collect();
    found.sort_by_key(|(order, name, _)| (*order, config_rank(name)));
    let mut configs = SpringConfigs::default();
    for (_, name, entry) in found {
        if let Some(bytes) = read_entry(jar, &entry, MAX_CONFIG_BYTES) {
            configs.add(&name, String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    configs
}

fn open_jar(path: &Path) -> Option<ZipArchive<std::io::BufReader<fs::File>>> {
    ZipArchive::new(std::io::BufReader::new(fs::File::open(path).ok()?)).ok()
}

pub(super) fn jar_configs(path: &Path) -> Option<SpringConfigs> {
    Some(read_configs(&mut open_jar(path)?))
}

/// `order-service-1.2.0-SNAPSHOT` without its version.
fn without_version(stem: &str) -> &str {
    static RE_VERSION: OnceLock<Regex> = OnceLock::new();
    let re = RE_VERSION.get_or_init(|| Regex::new(r"[-_]v?\d[\w.+-]*$").unwrap());
    match re.find(stem) {
        Some(found) if found.start() > 0 => &stem[..found.start()],
        _ => stem,
    }
}

/// Read-only: what a chosen JAR needs to run as a service.
pub fn inspect_jar(path: &Path) -> AppResult<JarInfo> {
    let unreadable = || {
        AppError::BadRequest(crate::tf!(
            "无法读取这个 JAR，文件可能已损坏或不存在：{}",
            "Cannot read this JAR. It may be damaged or missing: {}",
            path.display()
        ))
    };
    let (Some(dir), Some(file_name)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
    else {
        return Err(unreadable());
    };
    let mut jar = open_jar(path).ok_or_else(unreadable)?;
    let manifest = read_entry(&mut jar, "META-INF/MANIFEST.MF", MAX_CONFIG_BYTES)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let launcher = manifest_value(&manifest, "Main-Class");
    // Spring Boot starts its own launcher, which then runs this class.
    let start_class = manifest_value(&manifest, "Start-Class");
    let java_version = [&launcher, &start_class]
        .into_iter()
        .flatten()
        .filter_map(|class| class_release(&mut jar, class))
        .max();
    let configs = read_configs(&mut jar);
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    Ok(JarInfo {
        dir: display_path(dir),
        command: jar_command(file_name),
        name: configs
            .value(&["spring", "application", "name"])
            .unwrap_or_else(|| without_version(stem).to_string()),
        runnable: launcher.is_some(),
        java_version,
        port: configs
            .value(&["server", "port"])
            .and_then(|port| port.parse().ok())
            .filter(|port| *port > 0),
    })
}

pub(super) fn scan_jars_in_dir(
    module_dir: &Path,
    project_root: &Path,
    recommend_by_default: bool,
    candidates: &mut Vec<ScannedServiceCandidate>,
    visited_jars: &mut HashSet<String>,
) {
    for rel_sub in ["target", "build/libs"] {
        let jar_dir = module_dir.join(rel_sub);
        let Ok(entries) = fs::read_dir(&jar_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = fname.to_ascii_lowercase();
            if !lower.ends_with(".jar")
                || lower.ends_with("-sources.jar")
                || lower.ends_with("-javadoc.jar")
                || lower.ends_with("-plain.jar")
                || lower.ends_with("-tests.jar")
                || lower.ends_with(".jar.original")
            {
                continue;
            }
            let key = normalize_path_key(&path);
            if !visited_jars.insert(key) {
                continue;
            }

            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(fname)
                .to_string();
            let working_dir = display_path(&jar_dir);
            let root_dir = display_path(project_root);
            let cmd = jar_command(fname);

            candidates.push(ScannedServiceCandidate {
                name: format!("{stem} (JAR)"),
                kind: "java_jar".into(),
                root_dir,
                working_dir,
                module_name: String::new(),
                command: cmd,
                pre_command: String::new(),
                expected_port: detect_spring_port(module_dir),
                description: crate::tf!(
                    "可执行 JAR ({rel_sub}/{fname})",
                    "Executable JAR ({rel_sub}/{fname})"
                ),
                recommended: recommend_by_default,
                runtime_id: None,
            });
        }
    }
}
