// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! A category a rule puts on mail joins the list its mail uses, as one put on by hand does
//! (#2171): a new name in grey, a name the list has in the list's spelling, nothing twice.

use mailcraft_model::{Address, Category, FolderKind, GREY_CATEGORY, Id, Message, Rgb};
use serde_json::{Value, json};

use crate::Session;

/// Wednesday 2026-10-14 16:00 UTC.
const NOW: i64 = 1_791_993_600;
const ME: &str = "me@example.org";
const RED: Rgb = Rgb(0xD1, 0x3B, 0x3B);

/// A session with an account of this computer, which uses the shared list, and its Inbox with
/// two messages about a report.
fn session() -> (Session, Id, [Id; 2]) {
    let mut s = Session::at(Default::default(), NOW, 0);
    s.mailbox.categories = vec![Category { name: "Red category".into(), color: RED }];
    let account = s.run("account.add", &json!({"email": ME})).unwrap()["id"].as_u64().unwrap();
    let inbox = s.mailbox.folder_of_kind(account, FolderKind::Inbox).unwrap();
    let mail = |subject: &str| Message {
        folder: inbox,
        from: Address::new("", "ada@example.org"),
        to: vec![Address::new("Me", ME)],
        subject: subject.into(),
        ..Default::default()
    };
    let ids = [s.mailbox.add_message(mail("Weekly report")).unwrap(), s.mailbox.add_message(mail("Monthly report")).unwrap()];
    (s, inbox, ids)
}

/// A rule of this computer that puts `name` on every message about a report, run over `inbox`.
fn rule_puts(s: &mut Session, inbox: Id, name: &str) -> Value {
    let rule = json!({
        "name": "Reports",
        "conditions": [{"type": "subjectContains", "value": "report"}],
        "actions": [{"type": "categorize", "value": name}],
        "server": false,
    });
    s.run("rules.add", &rule).unwrap();
    s.run("rules.run", &json!({"folder": inbox})).unwrap()
}

/// The list as `category.list` gives it: each name with its colour.
fn listed(s: &mut Session) -> Vec<(String, String)> {
    let list = s.run("category.list", &json!({})).unwrap();
    let names = list["categories"].as_array().cloned().unwrap_or_default();
    names.iter().map(|c| (c["name"].as_str().unwrap().to_string(), c["color"].as_str().unwrap().to_string())).collect()
}

fn carried(s: &Session, id: Id) -> Vec<String> {
    s.mailbox.message(id).unwrap().categories.clone()
}

#[test]
fn a_new_name_a_rule_puts_on_joins_the_list_in_grey() {
    let (mut s, inbox, ids) = session();
    assert_eq!(rule_puts(&mut s, inbox, "Rule Made")["matched"], 2);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Rule Made"]));
    let grey = GREY_CATEGORY.hex();
    assert_eq!(listed(&mut s), [("Red category".to_string(), RED.hex()), ("Rule Made".to_string(), grey.clone())]);
    // It can be given a colour now, as one put on by hand can.
    s.run("category.set", &json!({"name": "Rule Made", "color": "#2E8B57"})).unwrap();
    assert_eq!(s.mailbox.category_color("Rule Made"), Rgb(0x2E, 0x8B, 0x57));
    // The same as a name put on by hand.
    s.run("mail.categorize", &json!({"ids": [ids[0]], "category": "By Hand", "value": true})).unwrap();
    assert_eq!(s.mailbox.category("By Hand").map(|c| c.color), Some(GREY_CATEGORY));
}

#[test]
fn a_name_the_list_has_in_other_capitals_takes_the_lists_spelling() {
    let (mut s, inbox, ids) = session();
    let before = listed(&mut s);
    assert_eq!(rule_puts(&mut s, inbox, "red CATEGORY")["matched"], 2);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Red category"]));
    assert_eq!(listed(&mut s), before);
}

#[test]
fn a_name_the_list_has_is_put_on_and_the_list_stays_as_it_is() {
    let (mut s, inbox, ids) = session();
    let before = listed(&mut s);
    assert_eq!(rule_puts(&mut s, inbox, "Red category")["matched"], 2);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Red category"]));
    assert_eq!(listed(&mut s), before);
    // Run again, it changes nothing: the mail has it already.
    assert_eq!(s.run("rules.run", &json!({"folder": inbox})).unwrap()["matched"], 0);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Red category"]));
}

#[test]
fn a_rule_over_mail_that_has_the_name_already_adds_it_to_no_list_twice() {
    let (mut s, inbox, ids) = session();
    s.mailbox.message_mut(ids[0]).unwrap().categories = vec!["rule made".into()];
    rule_puts(&mut s, inbox, "Rule Made");
    assert_eq!(carried(&s, ids[0]), ["rule made"]);
    assert_eq!(carried(&s, ids[1]), ["Rule Made"]);
    let names: Vec<String> = listed(&mut s).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["Red category", "Rule Made"]);
}
