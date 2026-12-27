//! What has to stay on this PC, and what the names of apps and sites mean: the same as in Python.

use serde_json::{Value, json};
use xenode_fixtures::{Fixtures, set};
use xenode_mind::{
    launcher::{self, Apps, Way},
    privacy::{self, Shown},
    withheld,
};

fn shown(all: &Value) -> Vec<Shown> {
    let all = all.as_array().unwrap();
    all.iter()
        .map(|e| Shown {
            title: e["title"].as_str().unwrap_or("").into(),
            rect: serde_json::from_value(e["rect"].clone()).ok(),
            role: e["role"].as_str().unwrap_or("").into(),
            locked: e["locked"].as_bool().unwrap_or(false),
            name: e["name"].as_str().map(Into::into),
        })
        .collect()
}

fn pairs(all: &Value) -> Vec<(String, String)> {
    serde_json::from_value(all.clone()).unwrap()
}

fn lines(all: &Value) -> Vec<String> {
    serde_json::from_value(all.clone()).unwrap()
}

#[test]
fn same_as_python() {
    for all in Fixtures::every("private", &["cloud.", "cloud_drive.", "launcher."]) {
        same_as_python_of(all);
    }
}

fn same_as_python_of(all: Fixtures) {
    all.check("cloud.withheld", |c| {
        json!(withheld::withheld(
            c.text(0),
            c.arg(1, "before").as_str().unwrap_or("")
        ))
    });
    all.check("cloud._numbers", |c| json!(withheld::numbers(c.text(0))));
    all.check("cloud._spelled", |c| json!(withheld::spelled(c.text(0))));
    all.check("cloud.valued", |c| json!(withheld::valued(c.text(0))));
    all.check("cloud._runs", |c| {
        let text = c.text(0);
        json!(
            withheld::runs(text)
                .into_iter()
                .map(|(run, at)| (run, text[..at].chars().count()))
                .collect::<Vec<_>>()
        )
    });
    all.check("cloud_drive.secret", |c| json!(privacy::secret(c.text(0))));
    all.check("cloud_drive.tells", |c| json!(privacy::tells(c.text(0))));
    all.check("cloud_drive.veiled", |c| json!(privacy::veiled(c.text(0))));
    all.check("cloud_drive.bare", |c| json!(privacy::bare(c.text(0))));
    all.check("cloud_drive.theirs", |c| json!(privacy::theirs(c.text(0))));
    all.check("cloud_drive.speaks", |c| json!(privacy::speaks(c.text(0))));
    all.check("cloud_drive.masked", |c| {
        json!(privacy::masked(
            c.text(0),
            c.arg(1, "near").as_bool().unwrap_or(false)
        ))
    });
    all.check("cloud_drive.without_codes", |c| {
        json!(privacy::without_codes(&lines(&c.args()[0])))
    });
    all.check("cloud_drive.codes", |c| {
        json!(privacy::codes(&shown(&c.args()[0])))
    });
    all.check("cloud_drive.hidden", |c| {
        json!(privacy::hidden(
            &shown(&c.args()[0]),
            c.arg(1, "words").as_bool().unwrap_or(true)
        ))
    });
    all.check("cloud_drive.safe_context", |c| {
        json!(privacy::safe_context(c.text(0)))
    });
    all.check("cloud_drive.named_apps", |c| {
        set(privacy::named_apps(c.text(0)))
    });
    all.check("launcher.normalize", |c| {
        json!(launcher::normalize(c.text(0)))
    });
    all.check("launcher.resolve_url", |c| {
        json!(launcher::resolve_url(c.text(0)))
    });
    all.check("launcher.valid_https", |c| {
        json!(launcher::valid_https(c.text(0)))
    });
    all.check("launcher.search_url", |c| {
        json!(launcher::search_url(c.text(0), c.text(1)))
    });
    all.check("launcher.resolve_app", |c| {
        let mut apps = Apps::new(pairs(&c.args()[2]).into_iter().chain(pairs(&c.args()[3])));
        apps.allowed.extend(lines(&c.args()[1]));
        json!(apps.resolve(c.text(0)).map(|(way, target, owner)| (
            if way == Way::Exe { "exe" } else { "appid" },
            target,
            owner
        )))
    });
    all.check("launcher.closed_app", |c| {
        let apps = Apps::new(pairs(&c.args()[1]).into_iter().chain(pairs(&c.args()[2])));
        json!(apps.closed_app(c.text(0)))
    });
    all.over();
}
