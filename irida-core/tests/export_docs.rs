mod common;

use std::fs;
use std::path::Path;

use common::{TestEnv, fixture_text, palette};
use irida_core::export::{ExportReport, ExportRequest, ExportStatus, export};
use irida_core::export_docs::{
    README_BEGIN, README_END, SHOWCASE_BEGIN, SHOWCASE_END, readme_block, readme_names,
    readme_skeleton, rice_toml, showcase_block,
};
use irida_core::palette::Palette;
use irida_core::role::Role;
use irida_core::write::{BlockError, replace_marked};

fn run(env: &TestEnv, p: &Palette, pair: Option<&Palette>, folder: &Path) -> ExportReport {
    export(
        &env.dirs,
        &ExportRequest {
            palette: p,
            pair,
            folder,
        },
    )
    .unwrap()
}

fn status<'a>(r: &'a ExportReport, path: &str) -> Vec<&'a ExportStatus> {
    r.lines
        .iter()
        .filter(|l| l.path == path)
        .map(|l| &l.status)
        .collect()
}

/// The lines from the role table header through the last pair-table row.
fn tables(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| *l == "| Role | Color | Hex |")
        .expect("role table");
    let pair = start
        + lines[start..]
            .iter()
            .position(|l| l.starts_with("| Role | ") && *l != "| Role | Color | Hex |")
            .expect("pair table");
    let end = pair
        + lines[pair..]
            .iter()
            .position(|l| !l.starts_with('|'))
            .unwrap_or(lines.len() - pair);
    lines[start..end].iter().map(|l| l.to_string()).collect()
}

#[test]
fn readme_block_matches() {
    for (slug, other) in [("ember", "emberday"), ("emberday", "ember")] {
        let want: Vec<String> = tables(&fixture_text(&format!(
            "rices/cosmic-{slug}-theme/README.md"
        )))
        .into_iter()
        .map(|l| {
            if l == "`python3 scripts/contrast.py`." {
                "`irida check .`.".to_string()
            } else {
                l
            }
        })
        .collect();
        let got = tables(&readme_block(&palette(slug), Some(&palette(other))));
        assert_eq!(got, want, "{slug}");
    }
}

/// Ember's display names without the ones equal to their capitalised role.
fn ember_named() -> std::collections::BTreeMap<Role, String> {
    let mut want = palette("ember").names;
    for role in [Role::Pane, Role::Muted, Role::Comment] {
        want.remove(&role);
    }
    want
}

#[test]
fn readme_names_round_trip() {
    let ember = palette("ember");
    let emberday = palette("emberday");
    let want = ember_named();
    assert_eq!(want.len(), 10);
    let text = format!(
        "{README_BEGIN}\n{}{README_END}\n",
        readme_block(&ember, Some(&emberday))
    );
    assert_eq!(readme_names(&text), want);
    assert!(readme_names(&readme_block(&ember, None)).is_empty());

    let wrapped = format!(
        "# Title\n\n{README_BEGIN}\n\n{}\n{README_END}\n\nfooter\n",
        readme_block(&ember, None)
    );
    assert_eq!(readme_names(&wrapped), want);

    let mut noted = ember.clone();
    noted.notes = Some("Warm greys.\n\nA second paragraph.".into());
    let text = format!(
        "{README_BEGIN}\n\n{}\n{README_END}\n",
        readme_block(&noted, None)
    );
    assert_eq!(readme_names(&text), want);

    let broken = format!(
        "{README_BEGIN}\n| Role | Color | Hex |\n|---|---|---|\n| Nope | ![#15171C](x) Night | `#15171C` |\n{README_END}\n"
    );
    assert!(readme_names(&broken).is_empty());
    assert!(readme_names(&format!("{README_BEGIN}\nno end\n")).is_empty());
}

#[test]
fn readme_names_with_pipes_and_slashes_round_trip() {
    let mut ember = palette("ember");
    ember.names.insert(Role::Container, "Soot / Ash".into());
    ember.names.insert(Role::Pane, "Deep|Pane".into());
    ember.names.insert(Role::Text, r"Fog \| mist/haze\".into());
    ember.names.insert(Role::Accent, "a | b".into());
    let mut want = ember.names.clone();
    for role in [Role::Muted, Role::Comment] {
        want.remove(&role);
    }
    let block = readme_block(&ember, None);
    let text = format!("{README_BEGIN}\n\n{block}\n{README_END}\n");
    assert_eq!(readme_names(&text), want);
    for line in block.lines().filter(|l| l.starts_with('|')) {
        let unescaped = line.replace(r"\\", "").replace(r"\|", "");
        assert_eq!(unescaped.matches('|').count(), 4, "{line}");
    }
    let showcase = showcase_block(&ember);
    let row = showcase.lines().find(|l| l.contains(", accent")).unwrap();
    assert!(row.starts_with(r"| a \| b, accent |"), "{row}");
}

#[test]
fn readme_block_transparent_and_alone() {
    let mut p = palette("ember");
    p.pins
        .set(
            irida_core::slot::Slot::Background,
            irida_core::slot::PinValue::None,
        )
        .expect("background can be none");
    let block = readme_block(&p, None);
    assert!(
        block.contains(" Pane, transparent | `#1B1E24` |"),
        "{block}"
    );
    assert!(!block.contains("| Role | Ember |"), "{block}");
    assert!(block.ends_with("`irida check .`.\n"), "{block}");
}

#[test]
fn showcase_rows() {
    let ember = showcase_block(&palette("ember"));
    assert!(
        ember.starts_with(
            "Every text colour is checked against the window background `#15171C` and the\nterminal pane `#1B1E24`.\n\n| Role | Hex | On background | On pane | Minimum |\n|------|-----|---------------|---------|---------|\n"
        ),
        "{ember}"
    );
    assert!(
        ember.contains("| Brick, error | `#D85A5A` | 4.7:1 | 4.4:1 (fail) | 4.5:1 |\n"),
        "{ember}"
    );
    assert!(
        ember.contains("| Comment | `#5A6070` | 2.9:1 | 2.7:1 | - |\n"),
        "{ember}"
    );
    let dossier = showcase_block(&palette("dossier"));
    assert!(
        dossier.contains("| Success | `#51573B` | 4.9:1 | 4.45:1 (fail) | 4.5:1 |\n"),
        "{dossier}"
    );
}

#[test]
fn rice_toml_settings() {
    let env = TestEnv::new();
    let parent = env.tmp.path().join("out");
    let report = run(&env, &palette("ember"), None, &parent);
    assert_eq!(
        fs::read_to_string(report.repo.join("rice.toml")).unwrap(),
        "name = \"Ember\"\nmode = \"dark\"\ntheme = \"Ember.ron\"\npair = \"emberday\"\nterminal = \"Ember-term.ron\"\nbtop = \"Ember\"\n"
    );
    assert_eq!(status(&report, "rice.toml"), [&ExportStatus::Created]);
    assert!(!report.repo.join("scripts/switch.sh").exists());

    let mut copper = palette("ember");
    copper.name = "Copper Tide".into();
    copper.slug = "coppertide".into();
    copper.pair = None;
    assert_eq!(
        rice_toml(&copper),
        "name = \"Copper Tide\"\nmode = \"dark\"\ntheme = \"CopperTide.ron\"\nterminal = \"CopperTide-term.ron\"\nbtop = \"CopperTide\"\n"
    );
    assert!(rice_toml(&palette("emberday")).contains("\nmode = \"light\"\n"));
}

#[test]
fn replace_marked_rules() {
    let (b, e) = (README_BEGIN, README_END);
    assert_eq!(replace_marked("# Title\n", b, e, "x\n"), Ok(None));
    assert_eq!(
        replace_marked(&format!("top\n{b}\nold\nold\n{e}\nbottom"), b, e, "new\n"),
        Ok(Some(format!("top\n{b}\nnew\n{e}\nbottom")))
    );
    for broken in [
        format!("{b}\nno end\n"),
        format!("no begin\n{e}\n"),
        format!("{e}\n{b}\n"),
        format!("{b}\n{e}\n{b}\n{e}\n"),
    ] {
        assert_eq!(
            replace_marked(&broken, b, e, "new\n"),
            Err(BlockError::Broken),
            "{broken}"
        );
    }
}

#[test]
fn docs_in_export() {
    let env = TestEnv::new();
    let ember = palette("ember");
    let emberday = palette("emberday");
    let parent = env.tmp.path().join("out");
    let report = run(&env, &ember, Some(&emberday), &parent);
    let repo = report.repo.clone();

    let readme = fs::read_to_string(repo.join("README.md")).unwrap();
    let block = readme_block(&ember, Some(&emberday));
    assert!(readme.starts_with("# COSMIC · Ember\n"), "{readme}");
    assert!(
        readme.contains(&format!("\n\n{README_BEGIN}\n\n{block}\n{README_END}\n\n")),
        "{readme}"
    );
    assert!(readme.contains("`themebox switch ember`"), "{readme}");
    assert!(readme.contains("## License"), "{readme}");
    let showcase = fs::read_to_string(repo.join("docs/showcase.md")).unwrap();
    assert!(
        showcase.starts_with("# Ember\n\n> The dark half of Ember / Ember Day.\n\n## Palette\n\n"),
        "{showcase}"
    );
    assert!(
        showcase.ends_with(&format!(
            "{SHOWCASE_BEGIN}\n\n{}\n{SHOWCASE_END}\n",
            showcase_block(&ember)
        )),
        "{showcase}"
    );
    for rel in ["README.md", "docs/showcase.md"] {
        assert_eq!(status(&report, rel), [&ExportStatus::Created], "{rel}");
    }

    let again = run(&env, &ember, Some(&emberday), &parent);
    for rel in ["README.md", "docs/showcase.md", "rice.toml"] {
        assert_eq!(status(&again, rel), [&ExportStatus::Unchanged], "{rel}");
    }

    let plain = "# Mine\n\nNo markers here.\n";
    fs::write(repo.join("README.md"), plain).unwrap();
    let report = run(&env, &ember, Some(&emberday), &parent);
    assert_eq!(fs::read_to_string(repo.join("README.md")).unwrap(), plain);
    assert_eq!(
        status(&report, "README.md"),
        [&ExportStatus::Skipped("no irida markers".into())]
    );

    let broken = format!("# Mine\n\n{README_BEGIN}\nold\n");
    fs::write(repo.join("README.md"), &broken).unwrap();
    let report = run(&env, &ember, Some(&emberday), &parent);
    assert_eq!(fs::read_to_string(repo.join("README.md")).unwrap(), broken);
    assert_eq!(
        status(&report, "README.md"),
        [&ExportStatus::Skipped("irida markers are broken".into())]
    );

    let mine = format!("# Mine\n\nintro\n\n{README_BEGIN}\nold\n{README_END}\n\nfooter\n");
    fs::write(repo.join("README.md"), &mine).unwrap();
    let report = run(&env, &ember, None, &parent);
    assert_eq!(
        fs::read_to_string(repo.join("README.md")).unwrap(),
        format!(
            "# Mine\n\nintro\n\n{README_BEGIN}\n\n{}\n{README_END}\n\nfooter\n",
            readme_block(&ember, None)
        )
    );
    assert_eq!(status(&report, "README.md"), [&ExportStatus::Updated]);
}

#[test]
fn user_target_cannot_take_an_unmarked_readme() {
    let env = TestEnv::new();
    let dir = env.dirs.config.join("irida/targets/mine");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("target.toml"),
        "name = \"mine\"\n\n[[rice]]\npath = \"README.md\"\ntemplate = \"t.tmpl\"\n",
    )
    .unwrap();
    fs::write(dir.join("t.tmpl"), "mine\n").unwrap();
    let repo = env.tmp.path().join("cosmic-ember-theme");
    fs::create_dir_all(&repo).unwrap();
    fs::write(repo.join("README.md"), "# Mine\n").unwrap();

    let report = run(&env, &palette("ember"), None, &repo);
    assert_eq!(
        fs::read_to_string(repo.join("README.md")).unwrap(),
        "# Mine\n"
    );
    let st = status(&report, "README.md");
    assert!(
        st.contains(&&ExportStatus::Skipped("no irida markers".into())),
        "{st:?}"
    );
    assert!(
        st.contains(&&ExportStatus::Skipped("already written by irida".into())),
        "{st:?}"
    );
}

#[test]
fn skeleton_lists_every_install_script() {
    let text = readme_skeleton(&palette("ember"), "x");
    let env = TestEnv::new();
    let mut apps = 0;
    for t in irida_core::target::load_targets(&env.dirs) {
        let target = t.result.unwrap();
        for r in &target.def.rice {
            if let Some(app) = r.path.strip_suffix("/install.sh") {
                apps += 1;
                assert!(
                    text.contains(&format!("`./{app}/install.sh`")),
                    "{app}: {text}"
                );
            }
        }
    }
    assert!(apps >= 14, "{apps}");
}
