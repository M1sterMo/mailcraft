// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! A category a rule puts on mail joins the list its mail uses, as one put on by hand does
//! (#2171): a new name in grey, a name the list has in the list's spelling, nothing twice; the
//! list is the one of the account the mail, and each copy of it, ends up in.

use mailcraft_model::remote::CategoriesDownload;
use mailcraft_model::{Address, Category, FolderKind, GREY_CATEGORY, Id, MAX_CATEGORIES_MADE, Message, Rgb};
use serde_json::{Value, json};

use crate::Session;

/// Wednesday 2026-10-14 16:00 UTC.
const NOW: i64 = 1_791_993_600;
const ME: &str = "me@example.org";
const OTHER: &str = "other@example.org";
const RED: Rgb = Rgb(0xD1, 0x3B, 0x3B);
const WINE: Rgb = Rgb(0x5A, 0x00, 0x1E);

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

/// A second account, with a list of its own holding `own`, and its Inbox.
fn other_account(s: &mut Session, own: Vec<Category>) -> (Id, Id) {
    let account = s.run("account.add", &json!({"email": OTHER})).unwrap()["id"].as_u64().unwrap();
    s.mailbox.account_categories.insert(account, own);
    (account, s.mailbox.folder_of_kind(account, FolderKind::Inbox).unwrap())
}

/// A rule of this computer that puts `name` on every message about a report (and does `then`
/// too), run over `inbox`.
fn rule_does(s: &mut Session, inbox: Id, name: &str, then: &[Value]) -> Value {
    let account = s.mailbox.folder(inbox).unwrap().account;
    let actions: Vec<Value> = std::iter::once(json!({"type": "categorize", "value": name})).chain(then.iter().cloned()).collect();
    let rule = json!({
        "name": "Reports",
        "conditions": [{"type": "subjectContains", "value": "report"}],
        "actions": actions,
        "account": account,
        "server": false,
    });
    s.run("rules.add", &rule).unwrap();
    s.run("rules.run", &json!({"folder": inbox})).unwrap()
}

/// A second rule for the mail about a report, which does `actions` alone.
fn and_a_rule(s: &mut Session, inbox: Id, actions: Value) {
    let account = s.mailbox.folder(inbox).unwrap().account;
    let rule = json!({
        "name": "Then",
        "conditions": [{"type": "subjectContains", "value": "report"}],
        "actions": actions,
        "account": account,
        "server": false,
    });
    s.run("rules.add", &rule).unwrap();
}

fn rule_puts(s: &mut Session, inbox: Id, name: &str) -> Value {
    rule_does(s, inbox, name, &[])
}

/// The list as `category.list` gives it (`account`'s, or with none the shared one): each name
/// with its colour.
fn listed_of(s: &mut Session, account: Option<Id>) -> Vec<(String, String)> {
    let params = account.map_or_else(|| json!({}), |a| json!({"account": a}));
    let list = s.run("category.list", &params).unwrap();
    let names = list["categories"].as_array().cloned().unwrap_or_default();
    names.iter().map(|c| (c["name"].as_str().unwrap().to_string(), c["color"].as_str().unwrap().to_string())).collect()
}

fn listed(s: &mut Session) -> Vec<(String, String)> {
    listed_of(s, None)
}

fn names_of(s: &mut Session, account: Option<Id>) -> Vec<String> {
    listed_of(s, account).into_iter().map(|(name, _)| name).collect()
}

fn carried(s: &Session, id: Id) -> Vec<String> {
    s.mailbox.message(id).unwrap().categories.clone()
}

/// The messages in `folder`, with their categories.
fn in_folder(s: &Session, folder: Id) -> Vec<Vec<String>> {
    s.mailbox.messages.values().filter(|m| m.folder == folder).map(|m| m.categories.clone()).collect()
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
fn a_name_the_mail_carries_in_other_capitals_joins_the_list_as_the_rule_spells_it() {
    // The rule puts nothing on: the mail is left as it came, and the list takes the rule's
    // spelling, as Categorize lists the name the owner gives, never one the sender chose.
    let (mut s, inbox, ids) = session();
    s.mailbox.message_mut(ids[0]).unwrap().categories = vec!["rule made".into()];
    s.mailbox.message_mut(ids[1]).unwrap().subject = "Lunch".into();
    assert_eq!(rule_puts(&mut s, inbox, "Rule Made")["matched"], 0);
    assert_eq!(carried(&s, ids[0]), ["rule made"]);
    assert_eq!(names_of(&mut s, None), ["Red category", "Rule Made"]);
    // A message the rule puts it on later takes the list's spelling.
    s.mailbox.message_mut(ids[1]).unwrap().subject = "Weekly report".into();
    assert_eq!(s.run("rules.run", &json!({"folder": inbox})).unwrap()["matched"], 1);
    assert_eq!(carried(&s, ids[1]), ["Rule Made"]);
    assert_eq!(carried(&s, ids[0]), ["rule made"]);
    assert_eq!(names_of(&mut s, None), ["Red category", "Rule Made"]);
}

#[test]
fn a_rule_over_mail_that_all_has_the_name_still_puts_it_on_the_list() {
    // Mail a rule categorized before the list took its names: run again, it lists the name, as
    // Categorize does over mail that has it, and changes no message.
    let (mut s, inbox, ids) = session();
    for id in ids {
        s.mailbox.message_mut(id).unwrap().categories = vec!["Rule Made".into()];
    }
    assert_eq!(rule_puts(&mut s, inbox, "Rule Made")["matched"], 0);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Rule Made"]));
    assert_eq!(listed(&mut s), [("Red category".to_string(), RED.hex()), ("Rule Made".to_string(), GREY_CATEGORY.hex())]);
}

#[test]
fn mail_moved_into_another_account_takes_that_accounts_list() {
    // A name the shared list has in other capitals and the other account's list doesn't: the mail
    // there carries it as the rule gives it, and that is what joins that list.
    let (mut s, inbox, ids) = session();
    let (other, other_inbox) = other_account(&mut s, Vec::new());
    let shared = listed(&mut s);
    rule_does(&mut s, inbox, "RED category", &[json!({"type": "moveTo", "value": other_inbox})]);
    assert!(ids.iter().all(|id| s.mailbox.message(*id).unwrap().folder == other_inbox));
    assert!(ids.iter().all(|id| carried(&s, *id) == ["RED category"]));
    assert_eq!(listed_of(&mut s, Some(other)), [("RED category".to_string(), GREY_CATEGORY.hex())]);
    assert_eq!(listed(&mut s), shared);
}

#[test]
fn mail_moved_into_an_account_whose_list_has_the_name_takes_its_spelling() {
    let (mut s, inbox, ids) = session();
    let (other, other_inbox) = other_account(&mut s, vec![Category { name: "Zed".into(), color: WINE }]);
    let shared = listed(&mut s);
    rule_does(&mut s, inbox, "ZED", &[json!({"type": "moveTo", "value": other_inbox})]);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Zed"]));
    assert_eq!(listed_of(&mut s, Some(other)), [("Zed".to_string(), WINE.hex())]);
    // The shared list isn't the moved mail's any more: it takes nothing.
    assert_eq!(listed(&mut s), shared);
}

#[test]
fn a_copy_takes_the_list_of_its_account_and_the_message_its_own() {
    let (mut s, inbox, ids) = session();
    let (other, other_inbox) = other_account(&mut s, vec![Category { name: "Zed".into(), color: WINE }]);
    rule_does(&mut s, inbox, "ZED", &[json!({"type": "copyTo", "value": other_inbox})]);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["ZED"]));
    assert_eq!(names_of(&mut s, None), ["Red category", "ZED"]);
    assert_eq!(in_folder(&s, other_inbox), [vec!["Zed".to_string()], vec!["Zed".to_string()]]);
    assert_eq!(listed_of(&mut s, Some(other)), [("Zed".to_string(), WINE.hex())]);
}

#[test]
fn a_copy_made_before_a_later_rule_puts_the_name_on_again_keeps_it_as_it_came() {
    // The mail carries "zed" when a rule copies it into an account whose list spells it "Zed";
    // later rules clear the message's categories and put "zed" back on. The copy came with the
    // name, so it keeps it as it was; the message, which a rule put it on, takes its own list's.
    let (mut s, inbox, ids) = session();
    let (other, other_inbox) = other_account(&mut s, vec![Category { name: "Zed".into(), color: WINE }]);
    s.mailbox.message_mut(ids[0]).unwrap().categories = vec!["zed".into()];
    s.mailbox.message_mut(ids[1]).unwrap().subject = "Lunch".into();
    and_a_rule(&mut s, inbox, json!([{"type": "copyTo", "value": other_inbox}]));
    and_a_rule(&mut s, inbox, json!([{"type": "clearCategories"}]));
    and_a_rule(&mut s, inbox, json!([{"type": "categorize", "value": "zed"}]));
    s.run("rules.run", &json!({"folder": inbox})).unwrap();
    assert_eq!(in_folder(&s, other_inbox), [vec!["zed".to_string()]]);
    assert_eq!(listed_of(&mut s, Some(other)), [("Zed".to_string(), WINE.hex())]);
    assert_eq!(carried(&s, ids[0]), ["zed"]);
    assert_eq!(names_of(&mut s, None), ["Red category", "zed"]);
    // A copy made after a rule put the name on takes its list's spelling, as before.
    let (mut s, inbox, ids) = session();
    let (_, other_inbox) = other_account(&mut s, vec![Category { name: "Zed".into(), color: WINE }]);
    s.mailbox.message_mut(ids[1]).unwrap().subject = "Lunch".into();
    and_a_rule(&mut s, inbox, json!([{"type": "categorize", "value": "zed"}]));
    and_a_rule(&mut s, inbox, json!([{"type": "copyTo", "value": other_inbox}]));
    s.run("rules.run", &json!({"folder": inbox})).unwrap();
    assert_eq!(in_folder(&s, other_inbox), [vec!["Zed".to_string()]]);
}

#[test]
fn undo_takes_the_names_off_the_lists_and_the_mail_and_redo_puts_them_back() {
    let (mut s, inbox, ids) = session();
    let (other, other_inbox) = other_account(&mut s, Vec::new());
    let shared = names_of(&mut s, None);
    rule_does(&mut s, inbox, "Rule Made", &[json!({"type": "copyTo", "value": other_inbox})]);
    let after = |s: &mut Session| {
        assert!(ids.iter().all(|id| carried(s, *id) == ["Rule Made"]));
        assert_eq!(in_folder(s, other_inbox), [vec!["Rule Made".to_string()], vec!["Rule Made".to_string()]]);
        assert_eq!(names_of(s, None), ["Red category", "Rule Made"]);
        assert_eq!(names_of(s, Some(other)), ["Rule Made"]);
    };
    after(&mut s);
    assert!(s.undo());
    assert!(ids.iter().all(|id| carried(&s, *id).is_empty()));
    assert!(in_folder(&s, other_inbox).is_empty());
    assert_eq!(names_of(&mut s, None), shared);
    assert!(names_of(&mut s, Some(other)).is_empty());
    assert!(s.redo());
    after(&mut s);
}

#[test]
fn a_rule_after_the_one_that_categorizes_moves_the_mail_and_its_list_takes_the_name() {
    let (mut s, inbox, ids) = session();
    let (other, other_inbox) = other_account(&mut s, Vec::new());
    let shared = names_of(&mut s, None);
    and_a_rule(&mut s, inbox, json!([{"type": "categorize", "value": "Project"}]));
    and_a_rule(&mut s, inbox, json!([{"type": "moveTo", "value": other_inbox}]));
    assert_eq!(s.run("rules.run", &json!({"folder": inbox})).unwrap()["matched"], 2);
    assert!(ids.iter().all(|id| s.mailbox.message(*id).unwrap().folder == other_inbox));
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Project"]));
    assert_eq!(listed_of(&mut s, Some(other)), [("Project".to_string(), GREY_CATEGORY.hex())]);
    assert_eq!(names_of(&mut s, None), shared);
}

#[test]
fn a_full_list_takes_no_name_and_the_rule_still_puts_it_on() {
    let (mut s, inbox, ids) = session();
    s.mailbox.categories = (0..MAX_CATEGORIES_MADE).map(|i| Category { name: format!("c{i}"), color: RED }).collect();
    let before = listed(&mut s);
    assert_eq!(rule_puts(&mut s, inbox, "Brand New")["matched"], 2);
    assert!(ids.iter().all(|id| carried(&s, *id) == ["Brand New"]));
    assert_eq!(listed(&mut s), before);
}

#[test]
fn a_list_read_only_here_takes_no_name_and_the_rule_still_puts_it_on() {
    let mut s = Session::at(Default::default(), NOW, 0);
    let work = s.run("account.add", &json!({"email": "work@example.org", "kind": "microsoft"})).unwrap()["id"].as_u64().unwrap();
    // Its server's list, read with a sign-in that doesn't cover changing it.
    let categories = vec![Category { name: "Zed".into(), color: RED }];
    let download = CategoriesDownload { account: work, email: "work@example.org".into(), categories, complete: true };
    s.run("sync.applyCategories", &json!({"download": download})).unwrap();
    assert!(s.mailbox.categories_read_only(work).is_some());
    let inbox = s.mailbox.folder_of_kind(work, FolderKind::Inbox).unwrap();
    let mail = Message { folder: inbox, subject: "Weekly report".into(), ..Default::default() };
    let id = s.mailbox.add_message(mail).unwrap();
    let before = names_of(&mut s, Some(work));
    assert_eq!(rule_puts(&mut s, inbox, "Brand New")["matched"], 1);
    assert_eq!(carried(&s, id), ["Brand New"]);
    assert_eq!(names_of(&mut s, Some(work)), before);
}
