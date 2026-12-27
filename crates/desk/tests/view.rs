//! In view mode nothing is done with mouse and keyboard, however a request gets there.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};

/// What was given to task processes.
fn tasks(life: &Life) -> Vec<Value> {
    let events = life.world.0.borrow().events.clone();
    let all = events.borrow();
    all.iter().filter(|one| one[0] == "task").cloned().collect()
}

/// The microphone and the field ask first whether the plan may work at all. The plan itself does not rely on that.
#[test]
fn nothing_is_begun_in_view_mode() {
    for mode in ["drive", "view"] {
        for said in [
            "Click Save",
            "Open Paint and draw a cat",
            "drag Save to Cancel",
        ] {
            let settings = json!({
                "cloud_provider": "local", "cloud_models": {"local": "model-1"}, "cloud_endpoints": {"local": "http://127.0.0.1:9/v1"},
                "local_direct_tasks": true, "onboarded": true, "called": "Ada", "mode": mode,
            });
            let mut life = Life::on(settings, 1920, 1080, 1.0);
            life.desk.lives();
            life.desk.hear(said, true);
            life.wait(3.0);
            let begun = tasks(&life);
            assert_eq!(
                begun.is_empty(),
                mode == "view",
                "“{said}” in {mode} mode began {begun:?}"
            );
        }
    }
}
