//! Choose who thinks: the paid plan, an own key, or a model on this PC. The welcome and the settings both show this.
//!
//! Keys go into the Credential Manager of Windows and nowhere else. Nothing gets a task before the user has agreed to what leaves the PC.

use crate::{
    Desk,
    account::spell,
    plans::{self, FOUNDRY, Plan},
    world::{Ask, Home},
};
use serde_json::Value;
use std::path::Path;
use xenode_cloud::{
    endpoint, foundry, keys, provider,
    providers::{FIRST, read_catalog, write_catalog},
    recommended, valid_model,
};
use xenode_kit::item::{
    Choice, Drop, Item, Line, Role, Row, below, beside, button, row, short, words,
};
use xenode_mind::mind::bare;
use xenode_py::{re, text::Str};

/// The line of a list that adds something.
const ADD: &str = "Add a provider of your own…";
const ELSEWHERE: &str = "Another address…";

fn card(plan: Plan) -> [&'static str; 3] {
    match plan {
        Plan::Paid => [
            "Freefall plan",
            "Nothing to set up: an account with credits. No key, and no bill from anybody else.",
            "Paid",
        ],
        Plan::Key => [
            "My own API key",
            "OpenAI, Anthropic, Google and many more, or a provider of your own. You pay them for what you use.",
            "",
        ],
        Plan::Local => [
            "A model on this PC",
            "Free, and nothing leaves your PC. It needs a strong graphics card.",
            "",
        ],
    }
}

/// The key in what was pasted: that may be a whole line of an .env file, such as NAME_API_KEY="…".
pub fn only_key(text: &str) -> &str {
    let text = text.bare();
    let line =
        re!(r#"(?:export\s+)?[A-Z][A-Z0-9_]*(?:KEY|TOKEN|API)\s*[=:]\s*(["']?)(\S+)\1"#).full(text);
    line.map_or(text, |found| found.g(2))
}

/// What is to be done after the eye test, when it works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    /// “Use this”
    Use,
    /// The welcome goes on.
    Next,
}

/// The state of the page.
pub struct Brain {
    /// With its own “Use this”. The welcome goes on with its own button instead.
    button: bool,
    pub plan: Plan,
    /// The provider with a key of one's own.
    pub code: String,
    /// The number of the question that is being asked right now.
    pub job: Option<u64>,
    homes: Option<Vec<Home>>,
    pub adding: bool,
    elsewhere: bool,
    /// What was told last, and whether something went wrong.
    told: Option<(String, bool)>,
    /// The models to choose from, the chosen one, and what is written in the line.
    models: Vec<String>,
    model: Option<usize>,
    written: String,
    /// What the account looked like when the page was made.
    shows: String,
}

impl Brain {
    pub(crate) fn target(&self) -> String {
        self.plan.target(&self.code).to_owned()
    }

    /// Whether models can be chosen here right now.
    fn has_models(&self) -> bool {
        match self.plan {
            Plan::Paid => false,
            Plan::Key => !self.adding,
            Plan::Local => self.homes.is_some(),
        }
    }

    fn has_key(&self) -> bool {
        self.plan == Plan::Key && !self.adding && self.code != FOUNDRY
    }
}

fn line(id: &str, hint: &str, text: &str, name: &str) -> Item {
    Item::Line(Line {
        id: id.to_owned(),
        hint: hint.to_owned(),
        text: text.to_owned(),
        name: name.to_owned(),
        secret: false,
    })
}

fn list(id: &str, name: &str, options: Vec<String>, now: Option<usize>) -> Item {
    Item::Drop(Drop {
        id: id.to_owned(),
        name: name.to_owned(),
        options,
        now,
        writes: false,
        text: String::new(),
        hint: String::new(),
    })
}

impl Desk {
    /// The page as it is at first.
    pub(crate) fn new_brain(&mut self, button: bool) -> Brain {
        let plan = plans::chosen(&self.s);
        let code = self.s.text("cloud_provider");
        let own = plan == Plan::Key && !matches!(code, "" | "local" | "custom");
        Brain {
            button,
            plan,
            code: if own {
                code.to_owned()
            } else {
                FIRST[0].to_owned()
            },
            job: None,
            homes: None,
            adding: false,
            elsewhere: false,
            told: None,
            models: Vec::new(),
            model: None,
            written: String::new(),
            shows: String::new(),
        }
    }

    fn brain(&mut self) -> Option<&mut Brain> {
        self.window.as_mut()?.brain_mut()
    }

    fn brain_target(&self) -> Option<String> {
        Some(self.window.as_ref()?.brain()?.target())
    }

    /// What is still missing before this one can work. "" when nothing is.
    pub(crate) fn brain_missing(&self, one: &Brain) -> String {
        plans::why_not(&self.s, one.plan, &one.code)
    }

    /// Whether the chosen one is what works already.
    fn brain_active(&self, one: &Brain) -> bool {
        self.s.text("cloud_mode") == "Cloud"
            && self.s.text("cloud_provider") == one.target()
            && self.allowed()
            && plans::chosen(&self.s) == one.plan
    }

    // ---- what is shown

    pub(crate) fn brain_items(&self, one: &Brain) -> Item {
        let in_use = one.button && self.brain_active(one);
        let mut all: Vec<(Item, i32)> = plans::offered()
            .into_iter()
            .map(|plan| {
                let [title, detail, note] = card(plan);
                // The card that is in use keeps its remark while another one is looked at
                let uses = one.button && plan == plans::chosen(&self.s) && self.plan_in_use();
                let card = Choice {
                    id: format!("ai/plan/{}", plan.name()),
                    title: title.to_owned(),
                    detail: detail.to_owned(),
                    note: if uses { "In use" } else { note }.to_owned(),
                    on: plan == one.plan,
                    name: String::new(),
                };
                (card.into(), 0)
            })
            .collect();
        let mut inside: Vec<Item> = match one.plan {
            Plan::Paid => vec![Item::Group(vec![self.brain_paid(one)])],
            Plan::Key => self.brain_key(one),
            Plan::Local => vec![Item::Group(self.brain_local(one))],
        };
        let adds = one.plan == Plan::Key && one.adding;
        let goes = if adds {
            String::new()
        } else {
            plans::what_goes(&self.s, &one.target())
        };
        inside.push(words(&goes, Role::Small));
        if one.button && !in_use && !adds {
            let ready = self.brain_missing(one).is_empty() && one.job.is_none();
            inside.push(beside(vec![
                button("ai/use", "Use this").main().enabled(ready).into(),
                Item::Stretch(1),
            ]));
        } else if one.button {
            // The row stays, with nothing in it
            inside.push(Item::Across {
                gap: 8,
                items: vec![(Item::Stretch(1), 0)],
            });
        }
        all.push((
            Item::Column {
                gap: 10,
                air: [0, 4, 0, 0],
                items: inside.into_iter().map(|one| (one, 0)).collect(),
            },
            0,
        ));
        Item::Column {
            gap: 10,
            air: [0; 4],
            items: all,
        }
    }

    /// Whether tasks go to somebody already.
    fn plan_in_use(&self) -> bool {
        let plan = plans::chosen(&self.s);
        self.s.text("cloud_mode") == "Cloud"
            && self.allowed()
            && plan.target(self.s.text("cloud_provider")) == self.s.text("cloud_provider")
    }

    fn brain_paid(&self, one: &Brain) -> Item {
        let missing = self.brain_missing(one);
        let code = &self.account.code;
        if missing.is_empty() {
            let known = self.known()["name"].as_str().filter(|name| !name.is_empty());
            let detail = if self.pays() {
                self.account_words()
            } else {
                format!("{}: {}", known.unwrap_or("Your account"), self.have())
            };
            row("Connected", &detail, vec![])
        } else if !code.is_empty() {
            row(
                "Waiting for your browser",
                &format!("Sign in there, and check that it shows the code {}.", spell(code)),
                vec![button("plan/open", "Open the page again").into()],
            )
        } else if plans::there() {
            row(
                "Your account",
                "Your browser opens a page on which you sign in. New accounts begin with free credits.",
                vec![button("plan/connect", "Connect my account").into()],
            )
        } else {
            row("Not open yet", &missing, vec![])
        }
        .into()
    }

    fn brain_told(one: &Brain) -> Option<Item> {
        let (text, bad) = one.told.as_ref().filter(|told| !told.0.is_empty())?;
        Some(words(text, if *bad { Role::Bad } else { Role::Small }))
    }

    fn brain_key(&self, one: &Brain) -> Vec<Item> {
        let (s, code) = (&self.s, one.code.as_str());
        let known = plans::providers(s);
        let mut names: Vec<String> = known.iter().map(|one| one.1.clone()).collect();
        let now = if one.adding {
            Some(known.len() + 1)
        } else {
            known.iter().position(|one| one.0 == code)
        };
        names.extend([String::new(), ADD.to_owned()]);
        let mut first = below(
            "Provider",
            "",
            vec![(list("ai/who", "Provider", names, now), 1)],
        );
        let mut rows: Vec<Row> = Vec::new();
        if one.adding {
            rows.push(below(
                "Your provider",
                "It has to understand the API of OpenAI: most of them do. A server on this PC may begin with http://localhost.",
                vec![
                    (line("ai/name", "Name", "", "Name of the provider"), 2),
                    (line("ai/where", "https://…/v1", "", "Address of the provider"), 3),
                    (button("ai/add", "Add").into(), 0),
                ],
            ));
            let all = std::iter::once(first).chain(rows).map(Item::Row).collect();
            return std::iter::once(Item::Group(all))
                .chain(Desk::brain_told(one))
                .collect();
        }
        let own = s.get("custom_providers")[code].is_object();
        let place = s.of("cloud_endpoints", code);
        if own {
            first.more.push(beside(vec![
                short(place, Role::Small),
                Item::Stretch(1),
                button("ai/remove", "Remove this provider").quiet().into(),
            ]));
        } else if code == FOUNDRY {
            rows.push(row(
                "Settings file",
                "The .env file of your Foundry project. Requests are billed to that Azure account.",
                vec![button("ai/file", "Choose the file…").into()],
            ));
        } else if provider(code).is_none_or(|one| one.base.is_empty()) {
            rows.push(below(
                "Address",
                "The address of your own resource there.",
                vec![(line("ai/address", "https://…", place, "Address"), 1)],
            ));
        }
        if code != FOUNDRY {
            let saved = self.has_key(code);
            let hint = if saved {
                "Saved in Windows. Paste another one to replace it"
            } else if xenode_home::key_in_file(code).is_some() {
                "Found in .env.local. Paste another one to use that instead"
            } else {
                "Paste your key"
            };
            let key = Item::Line(Line {
                id: "ai/key".into(),
                hint: hint.into(),
                text: String::new(),
                name: "API key".into(),
                secret: true,
            });
            let mut things = vec![(key, 1), (button("ai/save", "Save").into(), 0)];
            if saved {
                things.push((button("ai/unsave", "Remove key").quiet().into(), 0));
            }
            let more = if own {
                " Leave it empty when your provider wants none."
            } else {
                ""
            };
            rows.push(below(
                "Key",
                &format!("It is kept in the Credential Manager of Windows.{more}"),
                things,
            ));
        }
        rows.push(self.brain_models(one));
        vec![Item::Group(
            std::iter::once(first).chain(rows).map(Item::Row).collect(),
        )]
    }

    fn brain_local(&self, one: &Brain) -> Vec<Item> {
        let Some(homes) = &one.homes else {
            return vec![row("Looking for a model server on this PC…", "", vec![]).into()];
        };
        let now = self.s.of("cloud_endpoints", "local");
        let mut names: Vec<String> = homes
            .iter()
            .map(|one| {
                let host = one
                    .base
                    .partition("//")
                    .2
                    .partition("/")
                    .0
                    .replace("127.0.0.1", "localhost");
                format!("{}   ·   {host}", one.name)
            })
            .collect();
        names.push(ELSEWHERE.into());
        let at = self.brain_home(one);
        let detail = if homes.is_empty() {
            "None is running on this PC. Install Ollama or LM Studio, load a model that sees pictures, such as qwen3-vl, give it 32,000 tokens of context, and look again."
        } else {
            ""
        };
        let mut rows: Vec<Item> = vec![
            below(
                "Model server",
                detail,
                vec![
                    (list("ai/home", "Model server", names, Some(at)), 1),
                    (button("ai/again", "Look again").into(), 0),
                ],
            )
            .into(),
        ];
        if at == homes.len() {
            rows.push(
                below(
                    "Address",
                    "On this PC, or on another one in your home network.",
                    vec![(
                        line(
                            "ai/place",
                            "http://localhost:11434/v1",
                            now,
                            "Address of the model server",
                        ),
                        1,
                    )],
                )
                .into(),
            );
        }
        rows.push(self.brain_models(one).into());
        rows
    }

    /// Which line of the list of servers is chosen: the last one is another address.
    fn brain_home(&self, one: &Brain) -> usize {
        let homes = one.homes.as_deref().unwrap_or_default();
        let now = self.s.of("cloud_endpoints", "local");
        let found = homes
            .iter()
            .position(|one| one.base == now)
            .filter(|_| !one.elsewhere);
        found.unwrap_or(if !now.is_empty() || one.elsewhere || homes.is_empty() {
            homes.len()
        } else {
            0
        })
    }

    fn brain_models(&self, one: &Brain) -> Row {
        let models = Item::Drop(Drop {
            id: "ai/models".into(),
            name: "Model".into(),
            options: one.models.clone(),
            now: one.model,
            writes: true,
            text: one.written.clone(),
            hint: "Name of the model".into(),
        });
        let mut row = below(
            "Model",
            "It should be able to see pictures.",
            vec![
                (models, 1),
                (
                    button("ai/refresh", "Refresh")
                        .about("Get the list of models")
                        .into(),
                    0,
                ),
                (button("ai/test", "Test it").into(), 0),
            ],
        );
        row.more.extend(Desk::brain_told(one));
        row
    }

    // ---- what is changed

    /// Everything below the cards, anew.
    pub(crate) fn brain_fill(&mut self) {
        let shows = self.account_state();
        let Some(one) = self.brain() else { return };
        (one.job, one.told, one.shows) = (None, None, shows);
        let (plan, code, adding, homes) = (one.plan, one.target(), one.adding, one.homes.clone());
        self.forget_typed("ai/");
        match plan {
            Plan::Paid => {}
            Plan::Key if adding => {}
            Plan::Local if homes.is_none() => {
                let work = self.world.servers();
                self.aside(work, |desk, found| {
                    if let Some(one) = desk.brain() {
                        one.homes = Some(found);
                        if one.plan == Plan::Local {
                            desk.brain_fill();
                        }
                    }
                });
            }
            _ => {
                if plan == Plan::Local && self.s.of("cloud_endpoints", "local").is_empty() {
                    let base = self.brain().and_then(|one| {
                        let homes = one.homes.as_deref().unwrap_or_default();
                        homes
                            .first()
                            .filter(|_| !one.elsewhere)
                            .map(|one| one.base.clone())
                    });
                    if let Some(base) = base {
                        self.brain_settle(&base, true);
                    }
                }
                let ids = self.brain_known(&code);
                self.brain_offer(ids);
                let way = plans::sight(&self.s, &code);
                let told = match way.as_str() {
                    "pixels" | "norm1000" => "Tested: it sees pictures.",
                    "none" => "Tested: it cannot see pictures.",
                    _ => "",
                };
                self.brain_tell(told, false);
            }
        }
        self.redo();
    }

    pub(crate) fn brain_tell(&mut self, text: &str, bad: bool) {
        if let Some(one) = self.brain() {
            one.told = Some((text.to_owned(), bad));
        }
        self.redo();
    }

    /// The models that are known already, without asking anybody.
    fn brain_known(&mut self, code: &str) -> Vec<String> {
        if code == "local" {
            let now = self.s.of("cloud_endpoints", "local").to_owned();
            let homes = self.brain().and_then(|one| one.homes.as_ref());
            let home = homes.and_then(|all| all.iter().find(|one| one.base == now));
            return home.map_or(Vec::new(), |one| one.models.clone());
        }
        plans::address(&self.s, code).map_or(Vec::new(), |base| read_catalog(code, &base))
    }

    fn brain_offer(&mut self, mut ids: Vec<String>) {
        let Some(target) = self.brain_target() else {
            return;
        };
        let (now, best) = (plans::model(&self.s, &target), recommended(&target));
        ids.sort_by(|a, b| {
            let key = |one: &String| (*one != now, one != best, one.clone());
            key(a).cmp(&key(b))
        });
        let likely = plans::likely(&ids).to_owned();
        let first = if now.is_empty() { best } else { &now };
        if ids.is_empty() && !first.is_empty() {
            ids.push(first.to_owned());
        }
        let Some(one) = self.brain() else { return };
        one.model = (!ids.is_empty()).then_some(0);
        one.models = ids;
        one.written = match (now.is_empty(), one.plan) {
            (false, _) => now.clone(),
            (true, Plan::Local) => likely,
            _ => String::new(),
        };
        let written = one.written.clone();
        self.forget_typed("ai/models");
        if now.is_empty() && !written.is_empty() {
            self.brain_keep_model(&written);
        }
    }

    pub(crate) fn brain_keep_model(&mut self, name: &str) {
        let name = name.bare().to_owned();
        if !name.is_empty() && !valid_model(&name) {
            return self.brain_tell("That is no name of a model.", true);
        }
        let Some(target) = self.brain_target() else {
            return;
        };
        let saved = self.s.get("cloud_models")[&target]
            .as_str()
            .map(str::to_owned);
        if saved.as_deref() != Some(&name) {
            if let Some(one) = self.brain() {
                one.written = name.clone();
            }
            self.s.put_of("cloud_models", &target, name);
            self.save();
            self.brain_tell("", false);
        }
    }

    pub(crate) fn has_key(&self, code: &str) -> bool {
        let base = plans::address(&self.s, code);
        base.is_ok_and(|base| matches!(keys::saved(code, &base), Ok(Some(key)) if key != "none"))
    }

    fn brain_change_key(&mut self, key: Option<&str>) {
        let Some(code) = self.brain().map(|one| one.code.clone()) else {
            return;
        };
        self.write_line("ai/key", "");
        let done = plans::address(&self.s, &code).and_then(|base| match key {
            Some(key) => keys::save(&code, &base, only_key(key)),
            None => keys::remove(&code, &base),
        });
        if let Err(problem) = done {
            return self.brain_tell(&problem.text, true);
        }
        self.brain_fill();
        if key.is_some() {
            self.brain_refresh();
        }
    }

    /// Another address for a provider that gives everybody their own.
    fn brain_move(&mut self, text: &str) {
        let Some(target) = self.brain_target() else {
            return;
        };
        if text.bare().is_empty() {
            return;
        }
        match endpoint(&target, text.bare()) {
            Err(problem) => self.brain_tell(&problem.text, true),
            Ok(base) => {
                self.s.put_of("cloud_endpoints", &target, base);
                self.save();
                self.brain_tell("", false);
            }
        }
    }

    fn brain_choose_file(&mut self) {
        let work = self
            .world
            .choose_file("The settings file of your Foundry project");
        self.aside(work, |desk, file| {
            if let Some(file) = file {
                desk.brain_file(&file);
            }
        });
    }

    fn brain_file(&mut self, file: &Path) {
        let found = foundry::config(Some(file))
            .and_then(|one| Ok((endpoint(FOUNDRY, &one.base)?, one.model)));
        match found {
            Err(problem) => self.brain_tell(&problem.detail, true),
            Ok((base, model)) => {
                foundry::choose(Some(file.to_owned()));
                self.s
                    .put("foundry_env", file.to_string_lossy().into_owned());
                self.s.put_of("cloud_endpoints", FOUNDRY, base);
                if self.s.of("cloud_models", FOUNDRY).is_empty() {
                    self.s.put_of("cloud_models", FOUNDRY, model);
                }
                self.save();
                self.brain_fill();
            }
        }
    }

    /// The model server at this address is meant from now on.
    fn brain_settle(&mut self, base: &str, quiet: bool) {
        let text = base.bare();
        if text.is_empty() || text == self.s.of("cloud_endpoints", "local") {
            return;
        }
        match endpoint("local", text) {
            Err(problem) => self.brain_tell(&problem.text, true),
            Ok(base) => {
                self.s.put_of("cloud_endpoints", "local", base);
                self.s.drop_of("cloud_models", "local");
                self.save();
                if !quiet {
                    self.brain_fill();
                }
            }
        }
    }

    // ---- asking the provider

    fn brain_ask(
        &mut self,
        ask: Ask,
        then: impl FnOnce(&mut Desk, Result<Value, String>) + Send + 'static,
    ) {
        let Some(target) = self.brain_target() else {
            return;
        };
        let base = match plans::address(&self.s, &target) {
            Ok(base) => base,
            Err(problem) => return self.brain_tell(&problem.text, true),
        };
        self.jobs += 1;
        let number = self.jobs;
        let Some(one) = self.brain() else { return };
        one.job = Some(number);
        let work = self.world.ask(&target, &base, ask);
        self.aside(work, move |desk, result| {
            if let Some(one) = desk.brain()
                && one.job == Some(number)
            {
                one.job = None;
                then(desk, result);
                desk.redo();
            }
        });
        self.redo();
    }

    /// Which models there are.
    fn brain_refresh(&mut self) {
        let Some(target) = self.brain_target() else {
            return;
        };
        if !provider(&target).is_some_and(|one| one.discovery) {
            let told = "This provider has no list. Write the name of the model as it stands on their website.";
            return self.brain_tell(told, false);
        }
        if !plans::keyed(&self.s, &target) {
            let told = format!("{} still needs your key.", plans::named(&self.s, &target));
            return self.brain_tell(&told, true);
        }
        self.brain_tell("Getting the list…", false);
        self.brain_ask(Ask::Models, move |desk, result| match result {
            Err(why) => desk.brain_tell(&why, true),
            Ok(rows) => {
                let rows = rows.as_array().cloned().unwrap_or_default();
                if let Ok(base) = plans::address(&desk.s, &target) {
                    _ = write_catalog(&target, &base, &rows);
                }
                let ids = rows
                    .iter()
                    .filter_map(|one| one["id"].as_str())
                    .map(str::to_owned)
                    .collect();
                desk.brain_offer(ids);
                desk.brain_tell(
                    &format!("{} models. Choose one that sees pictures.", rows.len()),
                    false,
                );
            }
        });
    }

    /// Whether it answers and sees, before it gets a task. `anew`: also when that is known already.
    pub(crate) fn brain_check(&mut self, then: After, anew: bool) {
        let Some(one) = self.window.as_ref().and_then(|one| one.brain()) else {
            return;
        };
        let (code, missing) = (one.target(), self.brain_missing(one));
        if !missing.is_empty() {
            return self.brain_tell(&missing, true);
        }
        let known = matches!(code.as_str(), plans::BEHIND | FOUNDRY | "openai")
            || !plans::sight(&self.s, &code).is_empty();
        if !anew && known {
            return self.brain_checked(then);
        }
        let home = " The first time a model at home has to be loaded, that can take a minute.";
        let more = if code == "local" { home } else { "" };
        self.brain_tell(&format!("Testing it with a small picture…{more}"), false);
        let model = plans::model(&self.s, &code);
        self.brain_ask(Ask::Sight { model }, move |desk, result| match result {
            Err(why) => desk.brain_tell(&why, true),
            Ok(result) => {
                let way = result["sight"].as_str().unwrap_or("none").to_owned();
                plans::seen(&mut desk.s, &code, &way);
                desk.record_use(&result["usage"]);
                desk.save();
                let took = format!("{:.1} s", result["ms"].as_f64().unwrap_or(0.0) / 1000.0);
                let told = if way == "none" {
                    format!("It answers in {took}, but it cannot see pictures. Freefall then goes by the names of buttons and texts only: games, maps and photos will not work.")
                } else {
                    format!("It works. An answer took {took}, and it sees pictures.")
                };
                desk.brain_tell(&told, false);
                desk.brain_checked(then);
            }
        });
    }

    fn brain_checked(&mut self, then: After) {
        match then {
            After::Nothing => {}
            After::Next => self.welcome_checked(),
            After::Use => {
                let Some((plan, code)) = self.brain().map(|one| (one.plan, one.code.clone()))
                else {
                    return;
                };
                self.use_plan(plan, &code);
                self.brain_tell("From now on Freefall uses this.", false);
            }
        }
    }

    /// It was connected in the browser, or there are more credits.
    pub(crate) fn brain_account_changed(&mut self) {
        let state = self.account_state();
        if self
            .brain()
            .is_some_and(|one| one.plan == Plan::Paid && one.shows != state)
        {
            self.brain_fill();
        }
    }

    // ---- what the user does with it

    pub(crate) fn brain_pressed(&mut self, id: &str) {
        match id {
            "add" => {
                let (name, place) = (self.typed("ai/name"), self.typed("ai/where"));
                match plans::add(&mut self.s, &name, &place) {
                    Err(problem) => self.brain_tell(&problem.text, true),
                    Ok(code) => {
                        if let Some(one) = self.brain() {
                            (one.code, one.adding) = (code, false);
                        }
                        self.save();
                        self.brain_fill();
                    }
                }
            }
            "remove" => {
                if let Some(code) = self
                    .brain()
                    .map(|one| std::mem::replace(&mut one.code, FIRST[0].into()))
                {
                    plans::drop(&mut self.s, &code);
                    self.save();
                    self.brain_fill();
                }
            }
            "file" => self.brain_choose_file(),
            "save" => self.brain_save_key(),
            "unsave" => self.brain_change_key(None),
            "refresh" => self.brain_refresh(),
            "test" => self.brain_check(After::Nothing, true),
            "use" => self.brain_check(After::Use, false),
            "again" => {
                if let Some(one) = self.brain() {
                    one.homes = None;
                }
                self.brain_fill();
            }
            _ => {
                if let Some(plan) = plans::offered()
                    .into_iter()
                    .find(|one| Some(one.name()) == id.strip_prefix("plan/"))
                    && let Some(one) = self.brain()
                {
                    (one.plan, one.adding) = (plan, false);
                    self.brain_fill();
                }
            }
        }
    }

    fn brain_save_key(&mut self) {
        let key = self.typed("ai/key");
        if !key.bare().is_empty() {
            self.brain_change_key(Some(&key));
        }
    }

    pub(crate) fn brain_picked(&mut self, id: &str, n: usize) {
        match id {
            "who" => {
                let known = plans::providers(&self.s);
                let Some(one) = self.brain() else { return };
                one.adding = n > known.len();
                if let Some((code, _)) = known.get(n) {
                    one.code = code.clone();
                }
                self.brain_fill();
            }
            "home" => {
                let Some(one) = self.brain() else { return };
                let base = one
                    .homes
                    .as_ref()
                    .and_then(|all| all.get(n))
                    .map(|one| one.base.clone());
                one.elsewhere = base.is_none();
                match base {
                    Some(base) => self.brain_settle(&base, false),
                    None => self.brain_fill(),
                }
            }
            "models" => {
                let Some(one) = self.brain() else { return };
                one.model = Some(n);
                let name = one.models.get(n).cloned().unwrap_or_default();
                one.written = name.clone();
                self.forget_typed("ai/models");
                self.brain_keep_model(&name);
                self.redo();
            }
            _ => {}
        }
    }

    /// A line is filled in: Enter was pressed, or the keyboard has left it.
    pub(crate) fn brain_filled(&mut self, id: &str, enter: bool) {
        let text = self.typed(&format!("ai/{id}"));
        match id {
            "where" if enter => self.brain_pressed("add"),
            "key" if enter => self.brain_save_key(),
            "address" => self.brain_move(&text),
            "place" => self.brain_settle(&text, false),
            "models" => self.brain_keep_model(&text),
            _ => {}
        }
    }

    // ---- by voice

    /// “OpenAI”, “use Groq”, “paste”, “the model qwen”. True when it was for this page.
    pub(crate) fn brain_said(&mut self, key: &str) -> bool {
        let Some(one) = self.brain() else {
            return false;
        };
        let (plan, adding, has_key, has_models) =
            (one.plan, one.adding, one.has_key(), one.has_models());
        if has_key && re!(r"paste(?: (?:it|this|that|(?:the|my) key))?(?: here)?").is(key) {
            let key = self.float.stage.paste();
            self.write_line("ai/key", key.bare());
            self.brain_save_key();
            return true;
        }
        let order = re!(r"^(?:(?:please|use|take|choose|select|pick|i (?:want|have|use)|switch to|change to|the|provider|my|key|from) )+").sub("", key);
        let words = order.words();
        if plan == Plan::Key && !adding && (1..5).contains(&words.len()) {
            let known = plans::providers(&self.s);
            let mut hits = known.iter().filter(|(_, name)| {
                let name = bare(name);
                let first = name.words().first().copied().unwrap_or("").to_owned();
                order == name || order == first || words[0] == first && order.size() > 3
            });
            if let (Some((code, _)), None) = (hits.next(), hits.next()) {
                let code = code.clone();
                if let Some(one) = self.brain() {
                    one.code = code;
                }
                self.brain_fill();
                return true;
            }
        }
        if has_models && let Some(found) = re!(r"(?:use )?(?:the )?model (.{2,40})").full(key) {
            let flat = |text: &str| re!(r"\W").sub("", text);
            let wanted = flat(found.g(1));
            let models = self
                .brain()
                .map(|one| one.models.clone())
                .unwrap_or_default();
            if let Some(n) = models
                .iter()
                .position(|one| flat(&one.to_lowercase()).contains(&wanted))
            {
                self.brain_picked("models", n);
                return true;
            }
        }
        false
    }
}
