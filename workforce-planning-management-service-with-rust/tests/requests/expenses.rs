//! Expense claims: a draft built from validated items, submitted, decided,
//! reimbursed; duplicates flagged; the manager told and the claimant told of the
//! outcome without any amount; exported, and on erasure the text goes but the
//! amounts stay. (Who may do what under enforcement is in `tests/enforcement/persona_matrix.rs`.)
use serde_json::{Value, json};
use serial_test::serial;

use super::{activate, an_org, seed_worker};
use sqlx::Row;

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_claim_goes_from_draft_to_reimbursed() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let boss = seed_worker!(&request, &org, "EX-M", None).await;
        let worker = seed_worker!(&request, &org, "EX-1", None).await;
        for w in [&boss, &worker] {
            activate!(&request, w).await;
        }
        request
            .put(&format!("/api/workers/{worker}"))
            .json(&json!({ "manager_pid": boss }))
            .await
            .assert_status_ok();
        let today = workforce_planning_management::dates::today();
        let url = format!("/api/workers/{worker}/expense-claims");

        // Bad claims: no title, a lower-case or short currency.
        for bad in [
            json!({ "title": " ", "currency": "GBP" }),
            json!({ "title": "Trip", "currency": "gbp" }),
            json!({ "title": "Trip", "currency": "GB" }),
            json!({ "title": "Trip", "currency": "ZZZ" }),
            json!({ "title": "Trip", "currency": "XAU" }),
        ] {
            assert_eq!(
                request.post(&url).json(&bad).await.status_code(),
                422,
                "{bad}"
            );
        }
        let claim: Value = request
            .post(&url)
            .json(&json!({ "title": "Leeds client visit", "currency": "GBP",
                           "description": "train and lunch" }))
            .await
            .json();
        let pid = claim["pid"].as_str().unwrap().to_string();
        assert_eq!(claim["status"], "draft");
        assert_eq!(claim["total_minor"], 0);
        let items = format!("/api/expense-claims/{pid}/items");

        // An empty claim cannot be submitted.
        assert_eq!(
            request
                .post(&format!("/api/expense-claims/{pid}/submit"))
                .await
                .status_code(),
            422
        );

        // Items are validated: category, amount, future date.
        for bad in [
            json!({ "incurred_on": today.to_string(), "category": "yacht", "amount_minor": 500 }),
            json!({ "incurred_on": today.to_string(), "category": "travel", "amount_minor": 0 }),
            json!({ "incurred_on": today.to_string(), "category": "travel", "amount_minor": -5 }),
            json!({ "incurred_on": (today + workforce_planning_management::dates::days(1)).to_string(),
                    "category": "travel", "amount_minor": 500 }),
        ] {
            assert_eq!(
                request.post(&items).json(&bad).await.status_code(),
                422,
                "{bad}"
            );
        }
        let day = (today - workforce_planning_management::dates::days(3)).to_string();
        for (cat, amount) in [("travel", 4_250), ("meals", 1_250), ("meals", 1_250)] {
            request
                .post(&items)
                .json(
                    &json!({ "incurred_on": day, "category": cat, "amount_minor": amount,
                               "description": "ticket", "receipt_ref": "R-100" }),
                )
                .await
                .assert_status_ok();
        }

        // The total is the sum; the repeated lunch is *flagged*, not refused.
        let full: Value = request
            .get(&format!("/api/expense-claims/{pid}"))
            .await
            .json();
        assert_eq!(full["total_minor"], 6_750);
        assert_eq!(full["item_count"], 3);
        let flags: Vec<bool> = full["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["possible_duplicate"].as_bool().unwrap())
            .collect();
        assert_eq!(flags.iter().filter(|f| **f).count(), 2, "{flags:?}");
        assert_eq!(full["can"]["submit"], true);
        assert_eq!(full["can"]["decide"], false, "a draft is not yet decidable");

        // Remove one lunch, then submit.
        let dup = full["items"]
            .as_array()
            .unwrap()
            .iter()
            .rfind(|i| i["category"] == "meals")
            .unwrap()["pid"]
            .as_str()
            .unwrap()
            .to_string();
        request
            .delete(&format!("/api/expense-items/{dup}"))
            .await
            .assert_status_success();
        let submitted: Value = request
            .post(&format!("/api/expense-claims/{pid}/submit"))
            .await
            .json();
        assert_eq!(submitted["status"], "submitted");
        assert_eq!(submitted["total_minor"], 5_500);

        // Frozen once submitted: no more items, no second submit.
        assert_eq!(
            request
                .post(&items)
                .json(&json!({ "incurred_on": day,
            "category": "travel", "amount_minor": 100 }))
                .await
                .status_code(),
            422
        );
        assert_eq!(
            request
                .post(&format!("/api/expense-claims/{pid}/submit"))
                .await
                .status_code(),
            422
        );

        // The manager was told, without any amount or title.
        let told: Value = request
            .get(&format!("/api/workers/{boss}/notifications"))
            .await
            .json();
        let note = told
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["kind"] == "expense_submitted")
            .expect("the manager is told");
        let all = super::text_without_ids(note);
        for leak in ["5500", "55.00", "Leeds", "£", "train"] {
            assert!(!all.contains(leak), "{leak} leaked: {all}");
        }

        // The decision queue lists it; rejecting needs a reason; approve it.
        let queue: Value = request
            .get("/api/expense-claims?status=submitted")
            .await
            .json();
        assert!(
            queue
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["pid"] == pid.as_str())
        );
        assert_eq!(
            request
                .get("/api/expense-claims?status=nope")
                .await
                .status_code(),
            422
        );
        assert_eq!(
            request
                .post(&format!("/api/expense-claims/{pid}/reject"))
                .await
                .status_code(),
            422,
            "a rejection needs a note"
        );
        // Reimbursing before approval is refused.
        assert_eq!(
            request
                .post(&format!("/api/expense-claims/{pid}/reimburse"))
                .await
                .status_code(),
            422
        );
        let approved: Value = request
            .post(&format!("/api/expense-claims/{pid}/approve"))
            .json(&json!({ "note": "fine" }))
            .await
            .json();
        assert_eq!(approved["status"], "approved");
        // A decided claim cannot be decided again or cancelled.
        for verb in ["approve", "reject", "cancel", "withdraw"] {
            assert_eq!(
                request
                    .post(&format!("/api/expense-claims/{pid}/{verb}"))
                    .json(&json!({ "note": "x" }))
                    .await
                    .status_code(),
                422,
                "{verb}"
            );
        }
        // A future reimbursement date is refused; then reimburse.
        assert_eq!(
            request
                .post(&format!("/api/expense-claims/{pid}/reimburse"))
                .json(&json!({ "reimbursed_on": (today + workforce_planning_management::dates::days(2)).to_string() }))
                .await
                .status_code(),
            422
        );
        let paid: Value = request
            .post(&format!("/api/expense-claims/{pid}/reimburse"))
            .await
            .json();
        assert_eq!(paid["status"], "reimbursed");
        assert_eq!(paid["reimbursed_on"], today.to_string());

        // The claimant was told each outcome, naming no amount.
        let own: Value = request
            .get(&format!("/api/workers/{worker}/notifications"))
            .await
            .json();
        let decided: Vec<&Value> = own
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["kind"] == "expense_decided")
            .collect();
        assert_eq!(decided.len(), 2, "approved and reimbursed");
        assert!(!names_figure(
            &serde_json::to_string(&decided).unwrap(),
            "5500"
        ));

        // Audit: events recorded, no amount or title.
        let audit = serde_json::to_string(
            &request
                .get(&format!("/api/audits/{pid}"))
                .await
                .json::<Value>(),
        )
        .unwrap();
        assert!(audit.contains("expense_item_added"), "{audit}");
        assert!(audit.contains("expense_claim_reimbursed"), "{audit}");
        assert!(
            !names_figure(&audit, "5500") && !audit.contains("Leeds"),
            "{audit}"
        );

        // Rejection path on a second claim, and a cancelled draft.
        let second: Value = request
            .post(&url)
            .json(&json!({ "title": "Conference", "currency": "EUR" }))
            .await
            .json();
        let p2 = second["pid"].as_str().unwrap().to_string();
        request
            .post(&format!("/api/expense-claims/{p2}/items"))
            .json(&json!({ "incurred_on": day, "category": "training", "amount_minor": 90_000 }))
            .await
            .assert_status_ok();
        request
            .post(&format!("/api/expense-claims/{p2}/submit"))
            .await
            .assert_status_ok();
        let rejected: Value = request
            .post(&format!("/api/expense-claims/{p2}/reject"))
            .json(&json!({ "note": "not in budget" }))
            .await
            .json();
        assert_eq!(rejected["status"], "rejected");
        assert_eq!(rejected["decision_note"], "not in budget");
        let third: Value = request
            .post(&url)
            .json(&json!({ "title": "Oops", "currency": "GBP" }))
            .await
            .json();
        let cancelled: Value = request
            .post(&format!(
                "/api/expense-claims/{}/cancel",
                third["pid"].as_str().unwrap()
            ))
            .await
            .json();
        assert_eq!(cancelled["status"], "cancelled");

        // The list shows all three with their totals, newest first.
        let list: Value = request.get(&url).await.json();
        let statuses: Vec<&str> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["status"].as_str().unwrap())
            .collect();
        assert_eq!(statuses, ["cancelled", "rejected", "reimbursed"]);
        assert_eq!(list[1]["total_minor"], 90_000);
        assert_eq!(list[1]["currency"], "EUR");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
async fn a_claim_is_exported_and_erased_keeping_the_amounts() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "EX-2", None).await;
        activate!(&request, &worker).await;
        let day = (workforce_planning_management::dates::today() - workforce_planning_management::dates::days(2)).to_string();
        let paid: Value = request
            .post(&format!("/api/workers/{worker}/expense-claims"))
            .json(&json!({ "title": "Secret errand", "currency": "GBP", "description": "private detail" }))
            .await
            .json();
        let pid = paid["pid"].as_str().unwrap().to_string();
        request
            .post(&format!("/api/expense-claims/{pid}/items"))
            .json(&json!({ "incurred_on": day, "category": "equipment", "amount_minor": 12_345,
                           "description": "a thing", "receipt_ref": "RCPT-9" }))
            .await
            .assert_status_ok();
        for verb in ["submit", "approve", "reimburse"] {
            request.post(&format!("/api/expense-claims/{pid}/{verb}")).await.assert_status_ok();
        }
        // A second claim left as a draft.
        let draft: Value = request
            .post(&format!("/api/workers/{worker}/expense-claims"))
            .json(&json!({ "title": "Unfinished", "currency": "GBP" }))
            .await
            .json();
        let draft_pid = draft["pid"].as_str().unwrap().to_string();

        let export: Value = request.get(&format!("/api/workers/{worker}/subject-access")).await.json();
        assert_eq!(export["expense_claims"].as_array().unwrap().len(), 2);
        assert_eq!(export["expense_items"][0]["amount_minor"], 12_345);

        for to in ["offboarding", "terminated"] {
            request
                .post(&format!("/api/workers/{worker}/status"))
                .json(&json!({ "to": to }))
                .await
                .assert_status_ok();
        }
        assert_eq!(request.post(&format!("/api/workers/{worker}/erase")).await.status_code(), 200);

        let query = |sql: String| {
            let ctx = &ctx;
            async move {
                sqlx::query(sqlx::AssertSqlSafe(&*sql)).fetch_optional(workforce_planning_management::db::pool(ctx))
                    .await
                    .unwrap()
                    .unwrap()
            }
        };
        // Free text is gone; the amount and the reimbursed claim stay.
        let item = query(format!(
            "SELECT amount_minor, description, receipt_ref FROM expense_items WHERE claim_pid = '{pid}'"
        ))
        .await;
        assert_eq!(item.try_get::<i64, _>(0).unwrap(), 12_345);
        assert_eq!(item.try_get::<Option<String>, _>(1).unwrap(), None);
        assert_eq!(item.try_get::<Option<String>, _>(2).unwrap(), None);
        let claim = query(format!(
            "SELECT title, description, status FROM expense_claims WHERE pid = '{pid}'"
        ))
        .await;
        assert_eq!(claim.try_get::<String, _>(0).unwrap(), "erased");
        assert_eq!(claim.try_get::<Option<String>, _>(1).unwrap(), None);
        assert_eq!(claim.try_get::<String, _>(2).unwrap(), "reimbursed");
        // The unfinished draft is closed, not left dangling.
        let closed = query(format!("SELECT status FROM expense_claims WHERE pid = '{draft_pid}'")).await;
        assert_eq!(closed.try_get::<String, _>(0).unwrap(), "cancelled");
    })
    .await;
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
/// WPM-T400: a currency the ISO 4217 table does not hold is refused wherever the API takes one, and a code whose
/// Unicode CLDR display digits differ from its ISO minor unit (HUF: CLDR 0, ISO 2) is taken and kept in ISO minor units.
async fn currencies_are_checked_against_the_iso_4217_table() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(&request, &org, "CUR-1", None).await;
        activate!(&request, &worker).await;

        let url = format!("/api/workers/{worker}/expense-claims");
        let claim: Value = request
            .post(&url)
            .json(&json!({ "title": "Budapest visit", "currency": "HUF" }))
            .await
            .json();
        let pid = claim["pid"].as_str().unwrap().to_string();
        let day = (workforce_planning_management::dates::today() - workforce_planning_management::dates::days(1)).to_string();
        // 1,500.00 forint is 150,000 fillér: the amount is kept as sent, never rescaled.
        request
            .post(&format!("/api/expense-claims/{pid}/items"))
            .json(&json!({ "incurred_on": day, "category": "travel", "amount_minor": 150_000 }))
            .await
            .assert_status_ok();
        let full: Value = request.get(&format!("/api/expense-claims/{pid}")).await.json();
        assert_eq!(full["currency"], "HUF");
        assert_eq!(full["total_minor"], 150_000);

        // A salary: a known code is taken, an unknown or a metal refused.
        for (code, status) in [("IDR", 200), ("ZZZ", 422), ("XAU", 422), ("jpy", 422)] {
            assert_eq!(
                request
                    .put(&format!("/api/workers/{worker}"))
                    .json(&json!({ "salary_minor": 100, "salary_currency": code }))
                    .await
                    .status_code(),
                status,
                "{code}"
            );
        }
        // A benchmark and a benefit plan likewise.
        let bench = |code: &str| {
            json!({ "job_title": "Engineer", "currency": code, "min_minor": 1, "median_minor": 2,
                    "max_minor": 3, "source": "survey", "as_of": "2026-04-01" })
        };
        assert_eq!(request.post("/api/benchmarks").json(&bench("ZZZ")).await.status_code(), 422);
        request.post("/api/benchmarks").json(&bench("COP")).await.assert_status_ok();
        let plan = |code: &str| {
            json!({ "name": "Cover", "kind": "health", "provider": "Example", "currency": code,
                    "worker_cost_minor": 0, "employer_cost_minor": 0 })
        };
        assert_eq!(request.post("/api/benefit-plans").json(&plan("ZZZ")).await.status_code(), 422);
        request.post("/api/benefit-plans").json(&plan("IQD")).await.assert_status_ok();
        // A requisition's salary range.
        let requisition = |code: &str| {
            json!({ "organization_ref": org, "department": "engineering", "job_title": "Engineer",
                    "headcount": 1, "salary_min_minor": 1, "salary_max_minor": 2, "salary_currency": code })
        };
        assert_eq!(request.post("/api/requisitions").json(&requisition("ZZZ")).await.status_code(), 422);
        request.post("/api/requisitions").json(&requisition("PKR")).await.assert_status_ok();
    })
    .await;
}

/// Whether `text` holds `figure` as a token of its own: not inside a hash, a UUID or a longer number, where four
/// hex digits occur by chance (the audit trail's chain hashes once held "5500", turning CI red).
fn names_figure(text: &str, figure: &str) -> bool {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '-';
    text.match_indices(figure).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + figure.len()..].chars().next();
        !before.is_some_and(part) && !after.is_some_and(part)
    })
}

#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL (`DATABASE_URL`); run with `cargo test -- --ignored`"]
// A claim holds at most 50 items; a submitted claim's items cannot be changed; a withdrawn claim is a draft again.
async fn a_claim_holds_fifty_items_and_only_a_draft_changes() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let worker = seed_worker!(
            &request,
            &org,
            format!("EX-{}", uuid::Uuid::new_v4().simple()),
            None
        )
        .await;
        activate!(&request, &worker).await;
        let claim: Value = request
            .post(&format!("/api/workers/{worker}/expense-claims"))
            .json(&json!({ "title": "Many receipts", "currency": "GBP" }))
            .await
            .json();
        let pid = claim["pid"].as_str().unwrap().to_string();
        let items = format!("/api/expense-claims/{pid}/items");
        let item =
            json!({ "incurred_on": "2026-10-01", "category": "travel", "amount_minor": 100 });
        let mut first = String::new();
        for i in 0..50 {
            let added = request.post(&items).json(&item).await;
            assert_eq!(added.status_code(), 200, "item {i}: {}", added.text());
            if i == 0 {
                let body: Value = added.json();
                first = body["items"][0]["pid"]
                    .as_str()
                    .or_else(|| body["pid"].as_str())
                    .unwrap()
                    .to_string();
            }
        }
        let over = request.post(&items).json(&item).await;
        assert_eq!(over.status_code(), 422, "the 51st: {}", over.text());

        request
            .post(&format!("/api/expense-claims/{pid}/submit"))
            .await
            .assert_status_ok();
        let locked = request.delete(&format!("/api/expense-items/{first}")).await;
        assert_eq!(locked.status_code(), 422, "{}", locked.text());
        let withdrawn: Value = request
            .post(&format!("/api/expense-claims/{pid}/withdraw"))
            .await
            .json();
        assert_eq!(withdrawn["status"], "draft");
        request
            .delete(&format!("/api/expense-items/{first}"))
            .await
            .assert_status_ok();
    })
    .await;
}
