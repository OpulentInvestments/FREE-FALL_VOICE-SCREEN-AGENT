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

#[test]
fn a_task_that_was_paused_does_not_go_on_in_view_mode() {
    let settings = json!({
        "cloud_provider": "local", "cloud_models": {"local": "model-1"}, "cloud_endpoints": {"local": "http://127.0.0.1:9/v1"},
        "local_direct_tasks": true, "onboarded": true, "called": "Ada",
    });
    let mut life = Life::on(settings, 1920, 1080, 1.0);
    life.desk.lives();
    life.desk.hear("Fill the office list for me", true);
    life.wait(0.0);
    assert_eq!(tasks(&life).len(), 1);
    life.desk.hear("wait", true);
    life.desk.hear("and then open Paint", true);
    life.wait(0.1);
    let number = life.desk.tasks.job.as_ref().map_or(0, |job| job.number);
    let told = json!({"ev": "result", "status": "stopped", "summary": "Stopped."});
    life.desk
        .task_told(number, xenode_task::worker::Told::Event(told));
    life.desk.task_told(
        number,
        xenode_task::worker::Told::Ended {
            code: 0,
            reported: true,
        },
    );
    life.wait(0.1);

    life.desk.s.put("mode", json!("view"));
    life.desk.mode_changed();
    life.world.0.borrow().events.borrow_mut().clear();
    for said in ("continue|go on|Click Save|Open Paint and draw a cat").split('|') {
        life.desk.hear(said, true);
        life.wait(3.0);
        assert!(tasks(&life).is_empty(), "“{said}” began {:?}", tasks(&life));
    }
}
