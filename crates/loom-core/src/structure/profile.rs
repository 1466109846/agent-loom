//! Declared project stack facts extracted from supported package manifests.
use std::collections::BTreeMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::scan::{self, InputFiles};
use crate::{Store, redact::sensitive};

const MAX_DEPENDENCIES_PER_MANIFEST: usize = 256;
const MAX_MANIFESTS: usize = 128;
const MAX_REPORT_MANIFESTS: usize = 64;
const MAX_REPORT_DEPENDENCIES: usize = 200;

#[derive(Clone, Debug)]
struct Dependency {
    name: String,
    kind: &'static str,
    framework: Option<&'static str>,
}

#[derive(Default)]
struct DependencyProbe {
    dependencies: Vec<Dependency>,
    truncated: bool,
}

#[derive(Clone, Debug)]
struct Manifest {
    path: String,
    ecosystem: &'static str,
    state: &'static str,
    digest: String,
    dependencies: Vec<Dependency>,
}

pub(super) struct Inventory {
    manifests: Vec<Manifest>,
    truncated: bool,
    omitted: usize,
}

#[derive(Debug, Serialize)]
pub struct StackDependency {
    pub name: String,
    pub kind: String,
    pub framework: Option<String>,
    pub manifest: String,
}

#[derive(Debug, Serialize)]
pub struct StackManifest {
    pub path: String,
    pub ecosystem: String,
    pub state: String,
    pub verification: &'static str,
    pub dependencies: usize,
    #[serde(skip)]
    digest: String,
}

#[derive(Debug, Serialize)]
pub struct ProjectStack {
    pub snapshot_at: Option<i64>,
    pub languages: Vec<String>,
    pub manifests: Vec<StackManifest>,
    pub manifest_truncated: bool,
    pub dependencies: Vec<StackDependency>,
    pub frameworks: Vec<String>,
    pub omitted_manifests: usize,
    pub omitted_dependencies: usize,
    pub status: &'static str,
}

impl std::fmt::Display for ProjectStack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.status == "not_indexed" {
            return f.write_str("项目技术画像：尚未建立结构快照，请先执行 loom index。\n");
        }
        if self.status == "stale" {
            return f.write_str("项目技术画像：结构快照版本已过期，请先执行 loom index。\n");
        }
        writeln!(f, "项目技术画像：声明清单快照（不是运行时依赖证明）。")?;
        if !self.languages.is_empty() {
            writeln!(f, "索引语言：{}。", self.languages.join("、"))?;
        }
        if let Some(at) = self.snapshot_at {
            writeln!(f, "快照时间：{at}。清单变化后先执行 loom index 更新。")?;
        }
        if self.manifest_truncated {
            writeln!(
                f,
                "受管清单超过扫描上限 {MAX_MANIFESTS}（另省略 {} 份），以上画像不完整。",
                self.omitted_manifests
            )?;
        }
        if self.omitted_manifests > 0 {
            writeln!(
                f,
                "以下依赖与框架汇总涵盖全部已索引清单；超出前 {MAX_REPORT_MANIFESTS} 份明细的清单未做现场核对，声明可能过期，请执行 loom index 更新。"
            )?;
        }
        if self.manifests.is_empty() {
            writeln!(
                f,
                "没有发现受管的 Cargo.toml、go.mod、package.json 或 pyproject.toml。"
            )?;
            return Ok(());
        }
        let current = self
            .manifests
            .iter()
            .filter(|m| m.verification == "same")
            .count();
        let changed = self.manifests.len() - current;
        if changed > 0 {
            writeln!(
                f,
                "有 {changed} 份清单已变化或无法核对，以下内容可能过期；先执行 loom index。"
            )?;
        }
        for manifest in self.manifests.iter().take(MAX_REPORT_MANIFESTS) {
            writeln!(
                f,
                "清单：{} · {} · {} · {} · {} 项声明依赖",
                manifest.path,
                manifest.ecosystem,
                manifest.state,
                match manifest.verification {
                    "same" => "与快照一致",
                    "changed" => "清单已变化，先执行 loom index",
                    "missing" => "清单已消失，先执行 loom index",
                    _ => "无法现场核对",
                },
                manifest.dependencies
            )?;
        }
        if !self.frameworks.is_empty() {
            writeln!(f, "识别到的框架/运行时：{}。", self.frameworks.join("、"))?;
        }
        if self.dependencies.is_empty() {
            writeln!(f, "声明依赖：无或清单未能解析。")?;
        } else {
            writeln!(f, "声明依赖（最多展示 {MAX_REPORT_DEPENDENCIES} 项）：")?;
            for dep in &self.dependencies {
                let framework = dep
                    .framework
                    .as_deref()
                    .map(|name| format!(" · {name}"))
                    .unwrap_or_default();
                writeln!(
                    f,
                    "- {} · {} · {}{}",
                    dep.name, dep.kind, dep.manifest, framework
                )?;
            }
        }
        if self.omitted_dependencies > 0 {
            writeln!(f, "另有 {} 项声明依赖未展示。", self.omitted_dependencies)?;
        }
        Ok(())
    }
}

fn ecosystem(path: &str) -> Option<&'static str> {
    match path.rsplit('/').next()? {
        "Cargo.toml" => Some("Rust/Cargo"),
        "go.mod" => Some("Go modules"),
        "package.json" => Some("JavaScript/Node.js"),
        "pyproject.toml" => Some("Python"),
        _ => None,
    }
}

fn category(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    Some(match name.as_str() {
        "react" => "React UI framework",
        "vue" => "Vue UI framework",
        "@angular/core" => "Angular UI framework",
        "svelte" | "@sveltejs/kit" => "Svelte framework",
        "next" => "Next.js framework",
        "nuxt" => "Nuxt framework",
        "astro" => "Astro framework",
        "express" => "Express web framework",
        "fastify" => "Fastify web framework",
        "@nestjs/core" => "NestJS framework",
        "django" => "Django web framework",
        "flask" => "Flask web framework",
        "fastapi" => "FastAPI web framework",
        "starlette" => "Starlette ASGI framework",
        "pyramid" => "Pyramid web framework",
        "litestar" => "Litestar ASGI framework",
        "axum" => "Axum web framework",
        "actix-web" => "Actix Web framework",
        "rocket" => "Rocket web framework",
        "tokio" => "Tokio async runtime",
        "gin" | "github.com/gin-gonic/gin" => "Gin web framework",
        "github.com/labstack/echo/v4" => "Echo web framework",
        "github.com/gofiber/fiber/v2" => "Fiber web framework",
        _ => return None,
    })
}

impl DependencyProbe {
    fn add(&mut self, name: &str, kind: &'static str) {
        if self.truncated {
            return;
        }
        let name = name.trim();
        if name.is_empty()
            || name.len() > 256
            || name.chars().any(char::is_control)
            || sensitive(name)
        {
            return;
        }
        if self
            .dependencies
            .iter()
            .any(|dependency| dependency.name == name && dependency.kind == kind)
        {
            return;
        }
        if self.dependencies.len() == MAX_DEPENDENCIES_PER_MANIFEST {
            self.truncated = true;
            return;
        }
        self.dependencies.push(Dependency {
            name: name.to_owned(),
            kind,
            framework: category(name),
        });
    }
}

fn table_deps(value: Option<&toml::Value>, kind: &'static str, out: &mut DependencyProbe) {
    let Some(table) = value.and_then(toml::Value::as_table) else {
        return;
    };
    for (name, value) in table.iter() {
        let actual = value
            .as_table()
            .and_then(|entry| entry.get("package"))
            .and_then(toml::Value::as_str)
            .unwrap_or(name);
        out.add(actual, kind);
        if out.truncated {
            break;
        }
    }
}

fn cargo(text: &str, out: &mut DependencyProbe) -> bool {
    let Ok(value) = toml::de::from_str::<toml::Value>(text) else {
        return false;
    };
    for (key, kind) in [
        ("dependencies", "runtime"),
        ("dev-dependencies", "development"),
        ("build-dependencies", "build"),
    ] {
        table_deps(value.get(key), kind, out);
        if !out.truncated
            && let Some(targets) = value.get("target").and_then(toml::Value::as_table)
        {
            for target in targets.values() {
                table_deps(target.get(key), kind, out);
                if out.truncated {
                    break;
                }
            }
        }
        if out.truncated {
            break;
        }
    }
    if !out.truncated {
        table_deps(
            value.get("workspace").and_then(|w| w.get("dependencies")),
            "workspace",
            out,
        );
    }
    true
}

fn package_json(text: &str, out: &mut DependencyProbe) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return false;
    };
    for (key, kind) in [
        ("dependencies", "runtime"),
        ("devDependencies", "development"),
        ("peerDependencies", "peer"),
        ("optionalDependencies", "optional"),
    ] {
        if let Some(table) = value.get(key).and_then(serde_json::Value::as_object) {
            for name in table.keys() {
                out.add(name, kind);
                if out.truncated {
                    break;
                }
            }
        }
        if out.truncated {
            break;
        }
    }
    true
}

fn python_name(requirement: &str) -> &str {
    let requirement = requirement.trim();
    let end = requirement
        .find(['[', '=', '<', '>', '!', '~', ';', ' ', '@'])
        .unwrap_or(requirement.len());
    requirement[..end].trim()
}

fn pyproject(text: &str, out: &mut DependencyProbe) -> bool {
    let Ok(value) = toml::de::from_str::<toml::Value>(text) else {
        return false;
    };
    if let Some(items) = value
        .get("project")
        .and_then(|project| project.get("dependencies"))
        .and_then(toml::Value::as_array)
    {
        for item in items.iter().filter_map(toml::Value::as_str) {
            out.add(python_name(item), "runtime");
            if out.truncated {
                break;
            }
        }
    }
    if !out.truncated
        && let Some(groups) = value
            .get("project")
            .and_then(|project| project.get("optional-dependencies"))
            .and_then(toml::Value::as_table)
    {
        'groups: for items in groups.values().filter_map(toml::Value::as_array) {
            for item in items.iter().filter_map(toml::Value::as_str) {
                out.add(python_name(item), "optional");
                if out.truncated {
                    break 'groups;
                }
            }
        }
    }
    if !out.truncated
        && let Some(deps) = value
            .get("tool")
            .and_then(|tool| tool.get("poetry"))
            .and_then(|poetry| poetry.get("dependencies"))
            .and_then(toml::Value::as_table)
    {
        for name in deps
            .keys()
            .filter(|name| !name.eq_ignore_ascii_case("python"))
        {
            out.add(name, "runtime");
            if out.truncated {
                break;
            }
        }
    }
    true
}

fn go_mod(text: &str, out: &mut DependencyProbe) -> bool {
    let mut requires = false;
    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if requires {
            if line.starts_with("require") {
                return false;
            }
            if line == ")" {
                requires = false;
                continue;
            }
            if line.is_empty() {
                continue;
            }
            if line.split_whitespace().count() < 2 {
                return false;
            }
            if let Some(name) = line.split_whitespace().next() {
                out.add(name, "runtime");
            }
        } else if line.starts_with("require") {
            if line == "require (" {
                requires = true;
                continue;
            }
            let Some(item) = line.strip_prefix("require ") else {
                return false;
            };
            if item.split_whitespace().count() < 2 {
                return false;
            }
            if let Some(name) = item.split_whitespace().next() {
                out.add(name, "runtime");
            }
        }
    }
    !requires
}

fn parse(path: &str, text: &str) -> (&'static str, Vec<Dependency>) {
    let mut probe = DependencyProbe::default();
    let parsed = match path.rsplit('/').next().unwrap_or(path) {
        "Cargo.toml" => cargo(text, &mut probe),
        "go.mod" => go_mod(text, &mut probe),
        "package.json" => package_json(text, &mut probe),
        "pyproject.toml" => pyproject(text, &mut probe),
        _ => false,
    };
    if !parsed {
        probe.dependencies.clear();
        probe.truncated = false;
    }
    let state = match (parsed, probe.truncated) {
        (false, _) => "parse_error",
        (true, true) => "dependencies_limited",
        (true, false) => "indexed",
    };
    (state, probe.dependencies)
}

/// Read package manifests already admitted by the project's source-scope rules.
pub(super) fn collect(
    inventory: &mut BTreeMap<String, std::path::PathBuf>,
    inputs: &mut InputFiles,
) -> Inventory {
    let mut manifests = Vec::new();
    let mut truncated = false;
    let mut omitted = 0;
    for (path, real) in inventory.iter() {
        let Some(ecosystem) = ecosystem(path) else {
            continue;
        };
        if manifests.len() >= MAX_MANIFESTS {
            truncated = true;
            omitted += 1;
            continue;
        }
        let input = scan::read(real);
        inputs.insert(("manifest", path.clone()), input.hash.clone());
        let (state, dependencies) = if let Some(text) = input.text.as_deref() {
            parse(path, text)
        } else {
            (input.state, Vec::new())
        };
        manifests.push(Manifest {
            path: path.clone(),
            ecosystem,
            state,
            digest: input.hash,
            dependencies,
        });
    }
    inventory.retain(|path, _| {
        !matches!(
            path.rsplit('/').next(),
            Some("package.json" | "pyproject.toml")
        )
    });
    Inventory {
        manifests,
        truncated,
        omitted,
    }
}

pub(super) fn publish(conn: &Connection, inventory: &Inventory) -> Result<()> {
    conn.execute("DELETE FROM structure_stack_dependencies", [])?;
    conn.execute("DELETE FROM structure_stack_manifests", [])?;
    conn.execute(
        "INSERT OR REPLACE INTO structure_stack_meta(singleton,truncated,omitted) VALUES(1,?1,?2)",
        params![inventory.truncated, i64::try_from(inventory.omitted)?],
    )?;
    let mut manifest = conn.prepare_cached(
        "INSERT INTO structure_stack_manifests(path,ecosystem,state,digest) VALUES(?1,?2,?3,?4)",
    )?;
    let mut dependency = conn.prepare_cached(
        "INSERT INTO structure_stack_dependencies(manifest_path,name,kind,framework) VALUES(?1,?2,?3,?4)",
    )?;
    for entry in &inventory.manifests {
        manifest.execute(params![
            entry.path,
            entry.ecosystem,
            entry.state,
            entry.digest
        ])?;
        for dep in &entry.dependencies {
            dependency.execute(params![entry.path, dep.name, dep.kind, dep.framework])?;
        }
    }
    Ok(())
}

impl Store {
    /// Read the latest indexed dependency manifests. This does not scan or refresh source files.
    pub fn project_stack(&self) -> Result<ProjectStack> {
        let project = self.project().cloned();
        if let Some(project) = &project {
            project.verify_live_root()?;
        }
        let mut stack = self.savepoint(|db| project_stack_snapshot(db, project.as_ref()))?;
        if let Some(project) = &project {
            project.verify_live_root()?;
        }
        if stack.status != "indexed" {
            return Ok(stack);
        }
        let Some(project) = project else {
            return Ok(stack);
        };
        project.verify_live_root()?;
        let database = self.conn.path().context("项目库没有磁盘位置")?;
        let mut inspector = crate::note::source::Inspector::new(&project, Some(database)).ok();
        for manifest in &mut stack.manifests {
            manifest.verification = match inspector.as_mut().map(|inspector| {
                inspector.file(&manifest.path, crate::note::source::ReadAs::Digest)
            }) {
                Some(crate::note::source::Live::Read(current)) if current == manifest.digest => {
                    "same"
                }
                Some(crate::note::source::Live::Read(_)) => "changed",
                Some(crate::note::source::Live::Missing) => "missing",
                _ => "unverifiable",
            };
        }
        project.verify_live_root()?;
        Ok(stack)
    }
}

fn empty_stack(snapshot_at: Option<i64>, status: &'static str) -> ProjectStack {
    ProjectStack {
        snapshot_at,
        languages: Vec::new(),
        manifests: Vec::new(),
        manifest_truncated: false,
        dependencies: Vec::new(),
        frameworks: Vec::new(),
        omitted_manifests: 0,
        omitted_dependencies: 0,
        status,
    }
}

fn project_stack_snapshot(
    conn: &Connection,
    project: Option<&crate::project::ProjectIdentity>,
) -> Result<ProjectStack> {
    if let Some(project) = project {
        anyhow::ensure!(
            crate::note::binding_matches(conn, project)?,
            "项目绑定已改变；未加载技术画像"
        );
    }
    let has_snapshot_table: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='structure_snapshot')",
            [],
            |row| row.get(0),
        )?;
    if !has_snapshot_table {
        return Ok(empty_stack(None, "not_indexed"));
    }
    let snapshot = conn
        .query_row(
            "SELECT revision,finished_at FROM structure_snapshot WHERE singleton=1",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let Some((revision, snapshot_at)) = snapshot else {
        return Ok(empty_stack(None, "not_indexed"));
    };
    if revision != super::REVISION {
        return Ok(empty_stack(Some(snapshot_at), "stale"));
    }
    let has_stack_table: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='structure_stack_manifests')",
            [],
            |row| row.get(0),
        )?;
    if !has_stack_table {
        return Ok(empty_stack(Some(snapshot_at), "stale"));
    }
    let languages = {
        let mut stmt = conn.prepare_cached(
            "SELECT DISTINCT lang FROM files WHERE lang IS NOT NULL ORDER BY lang",
        )?;
        stmt.query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let total_manifests: i64 = conn.query_row(
        "SELECT count(*) FROM structure_stack_manifests",
        [],
        |row| row.get(0),
    )?;
    let (manifest_truncated, manifest_overflow) = conn
        .query_row(
            "SELECT truncated,omitted FROM structure_stack_meta WHERE singleton=1",
            [],
            |row| Ok((row.get::<_, bool>(0)?, row.get::<_, i64>(1)? as usize)),
        )
        .unwrap_or((total_manifests as usize >= MAX_MANIFESTS, 0));
    let (rows, omitted_manifests) = {
        let mut stmt = conn.prepare_cached(
                "SELECT m.path,m.ecosystem,m.state,m.digest,count(d.name) FROM structure_stack_manifests m LEFT JOIN structure_stack_dependencies d ON d.manifest_path=m.path GROUP BY m.path ORDER BY m.path LIMIT ?1",
            )?;
        let rows = stmt
            .query_map([MAX_REPORT_MANIFESTS as i64 + 1], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)? as usize,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let total: i64 = conn.query_row(
            "SELECT count(*) FROM structure_stack_manifests",
            [],
            |row| row.get(0),
        )?;
        (
            rows.into_iter()
                .take(MAX_REPORT_MANIFESTS)
                .collect::<Vec<_>>(),
            usize::try_from(total)
                .unwrap_or(0)
                .saturating_sub(MAX_REPORT_MANIFESTS)
                .saturating_add(manifest_overflow),
        )
    };
    let mut manifests = Vec::new();
    for (path, ecosystem, state, _digest, count) in rows {
        manifests.push(StackManifest {
            path,
            ecosystem,
            state,
            verification: "unverifiable",
            dependencies: count,
            digest: _digest,
        });
    }
    let total_dependencies: i64 = conn.query_row(
        "SELECT count(*) FROM structure_stack_dependencies",
        [],
        |row| row.get(0),
    )?;
    let dependencies = {
        let mut stmt = conn.prepare_cached(
                "SELECT d.name,d.kind,d.framework,d.manifest_path FROM structure_stack_dependencies d ORDER BY d.framework IS NULL,d.framework,d.name,d.manifest_path LIMIT ?1",
            )?;
        stmt.query_map([MAX_REPORT_DEPENDENCIES as i64], |row| {
            Ok(StackDependency {
                name: row.get(0)?,
                kind: row.get(1)?,
                framework: row.get(2)?,
                manifest: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let frameworks = {
        let mut stmt = conn.prepare_cached(
                "SELECT DISTINCT framework FROM structure_stack_dependencies WHERE framework IS NOT NULL ORDER BY framework LIMIT 64",
            )?;
        stmt.query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    Ok(ProjectStack {
        snapshot_at: Some(snapshot_at),
        languages,
        manifests,
        manifest_truncated,
        dependencies,
        frameworks,
        omitted_manifests,
        omitted_dependencies: usize::try_from(total_dependencies)
            .unwrap_or(0)
            .saturating_sub(MAX_REPORT_DEPENDENCIES),
        status: "indexed",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_report_discloses_unverified_manifest_detail_omissions() {
        let stack = ProjectStack {
            snapshot_at: Some(1),
            languages: Vec::new(),
            manifests: Vec::new(),
            manifest_truncated: false,
            dependencies: vec![StackDependency {
                name: "axum".into(),
                kind: "runtime".into(),
                framework: Some("Axum web framework".into()),
                manifest: "Cargo.toml".into(),
            }],
            frameworks: vec!["Axum web framework".into()],
            omitted_manifests: 1,
            omitted_dependencies: 0,
            status: "indexed",
        };

        let report = stack.to_string();
        assert!(report.contains("未做现场核对"));
        assert!(report.contains("声明可能过期"));
    }

    #[test]
    fn extracts_dependency_names_without_versions_or_custom_metadata() {
        let (state, deps) = parse(
            "package.json",
            r#"{
            "dependencies": {"react": "^19.0.0", "express": "5"},
            "devDependencies": {"vite": "latest"}
        }"#,
        );
        assert_eq!(state, "indexed");
        assert!(
            deps.iter()
                .any(|dep| dep.name == "react" && dep.framework == Some("React UI framework"))
        );
        assert!(
            deps.iter()
                .all(|dep| !dep.name.contains('^') && !dep.name.contains('5'))
        );
    }

    #[test]
    fn preserves_manifest_failure_states_and_dependency_limits() {
        let (state, deps) = parse("package.json", "{broken");
        assert_eq!(state, "parse_error");
        assert!(deps.is_empty());
        let (state, deps) = parse(
            "go.mod",
            "module demo\nrequire (\n  example.org/lib v1.0.0\n",
        );
        assert_eq!(state, "parse_error");
        assert!(deps.is_empty());
        let deps = (0..=MAX_DEPENDENCIES_PER_MANIFEST)
            .map(|i| {
                (
                    format!("package-{i}"),
                    serde_json::Value::String("1".into()),
                )
            })
            .collect::<serde_json::Map<_, _>>();
        let manifest = serde_json::json!({"dependencies": deps}).to_string();
        let (state, deps) = parse("package.json", &manifest);
        assert_eq!(state, "dependencies_limited");
        assert_eq!(deps.len(), MAX_DEPENDENCIES_PER_MANIFEST);

        let deps = (0..MAX_DEPENDENCIES_PER_MANIFEST)
            .map(|i| {
                (
                    format!("package-{i}"),
                    serde_json::Value::String("1".into()),
                )
            })
            .collect::<serde_json::Map<_, _>>();
        let exact_limit = serde_json::json!({"dependencies": deps}).to_string();
        let (state, deps) = parse("package.json", &exact_limit);
        assert_eq!(state, "indexed");
        assert_eq!(deps.len(), MAX_DEPENDENCIES_PER_MANIFEST);
    }

    #[test]
    fn duplicate_cargo_renames_do_not_consume_the_dependency_limit() {
        let mut manifest =
            String::from("[package]\nname=\"demo\"\nversion=\"0.1.0\"\n[dependencies]\n");
        for index in 0..MAX_DEPENDENCIES_PER_MANIFEST {
            manifest.push_str(&format!(
                "alias-{index} = {{ package = \"shared-{index}\", version = \"1\" }}\n"
            ));
        }
        manifest.push_str(
            "duplicate-a = { package = \"shared-0\", version = \"1\" }\nduplicate-b = { package = \"shared-1\", version = \"1\" }\n",
        );

        let (state, dependencies) = parse("Cargo.toml", &manifest);
        assert_eq!(state, "indexed");
        assert_eq!(dependencies.len(), MAX_DEPENDENCIES_PER_MANIFEST);

        manifest.push_str(
            "duplicate-c = { package = \"shared-2\", version = \"1\" }\nextra = { package = \"extra\", version = \"1\" }\n",
        );
        let (state, dependencies) = parse("Cargo.toml", &manifest);
        assert_eq!(state, "dependencies_limited");
        assert_eq!(dependencies.len(), MAX_DEPENDENCIES_PER_MANIFEST);
    }

    #[test]
    fn skipped_dependency_names_do_not_hide_later_valid_names() {
        let mut dependencies = serde_json::Map::new();
        dependencies.insert(String::new(), serde_json::Value::String("1".into()));
        dependencies.insert("safe".into(), serde_json::Value::String("1".into()));
        let (state, parsed) = parse(
            "package.json",
            &serde_json::json!({"dependencies": dependencies}).to_string(),
        );
        assert_eq!(state, "indexed");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "safe");
    }

    #[test]
    fn parses_cargo_renames_and_python_requirement_names() {
        let manifest = "[package]\nname=\"demo\"\nversion=\"0.1.0\"\n[dependencies]\nweb = { package = \"axum\", version=\"0.7\" }\n";
        let (cargo_state, cargo) = parse("Cargo.toml", manifest);
        assert_eq!(cargo_state, "indexed");
        assert!(
            cargo
                .iter()
                .any(|dep| dep.name == "axum" && dep.framework.is_some()),
            "{cargo:?}"
        );
        let (python_state, python) = parse(
            "pyproject.toml",
            "[project]\ndependencies=['fastapi[standard]>=0.1', 'httpx==1', 'demo @ https://example.invalid/demo.whl', 'compact@https://example.invalid/compact.whl']\n",
        );
        assert_eq!(python_state, "indexed");
        assert!(python.iter().any(|dep| dep.name == "fastapi"));
        assert!(python.iter().any(|dep| dep.name == "demo"));
        assert!(python.iter().any(|dep| dep.name == "compact"));
        assert!(python.iter().all(|dep| {
            !dep.name.contains('>') && !dep.name.contains('=') && !dep.name.contains("https://")
        }));
    }
}
