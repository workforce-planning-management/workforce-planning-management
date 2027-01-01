//! Request tests for what the second pass of the audit of 2026-12-31 left in capacity, planning and the audit chain
//! (WPM-R258, WPM-R259, WPM-R260, WPM-R261, WPM-R265, WPM-R271; WPM-T920–T927).

use axa::prelude::*;
use axa::task::Vars;
use serde_json::{Value, json};
use serial_test::serial;
use uuid::Uuid;

use super::{activate, an_org};

async fn put(request: &axa_test::TestServer, url: &str, body: Value) -> Value {
    let response = request.put(url).json(&body).await;
    assert_eq!(
        response.status_code(),
        200,
        "PUT {url}: {}",
        response.text()
    );
    response.json()
}

async fn post(request: &axa_test::TestServer, url: &str, body: Value) -> Value {
    let response = request.post(url).json(&body).await;
    assert_eq!(
        response.status_code(),
        200,
        "POST {url}: {}",
        response.text()
    );
    response.json()
}

async fn get(request: &axa_test::TestServer, url: &str) -> Value {
    let response = request.get(url).await;
    assert_eq!(
        response.status_code(),
        200,
        "GET {url}: {}",
        response.text()
    );
    response.json()
}

fn pid_of(value: &Value) -> String {
    value["pid"].as_str().expect("pid").to_string()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("an array, not {value}"))
        .iter()
        .map(|v| v.as_str().expect("text").to_string())
        .collect()
}

async fn a_pool(request: &axa_test::TestServer, org: &str, name: &str, reserved_bp: i32) -> String {
    let body =
        json!({ "organization_ref": org, "name": name, "operations_reservation_bp": reserved_bp });
    pid_of(&post(request, "/api/skill-pools", body).await)
}

async fn add_member(request: &axa_test::TestServer, pool: &str, role: &str) {
    let url = format!("/api/skill-pools/{pool}/members");
    post(request, &url, json!({ "role_profile_pid": role })).await;
}

async fn a_role(request: &axa_test::TestServer, title: &str) -> String {
    pid_of(&post(request, "/api/role-profiles", json!({ "job_title": title })).await)
}

/// An active full-time worker of `department` with a job title.
async fn a_worker(
    request: &axa_test::TestServer,
    org: &str,
    department: &str,
    title: &str,
    salary_minor: Option<i64>,
) -> String {
    let body = json!({
        "person_ref": crate::requests::a_person(), "organization_ref": org,
        "worker_number": format!("SP-{}", Uuid::new_v4().simple()), "display_name": "Worker",
        "employment_type": "permanent", "department": department, "job_title": title,
        "hired_on": "2025-01-01", "fte_percent": 100,
        "salary_minor": salary_minor, "salary_currency": salary_minor.map(|_| "GBP"),
    });
    let pid = pid_of(&post(request, "/api/workers", body).await);
    activate!(request, &pid).await;
    pid
}

/// An active claim on a pool for January 2027.
async fn claim(
    request: &axa_test::TestServer,
    org: &str,
    pool: &str,
    source: &str,
    fte_centi: i64,
) {
    let body = json!({ "programme_ref": source, "pool_pid": pool, "month": "2027-01-01", "fte_centi": fte_centi });
    put(request, "/api/programme-demands", body).await;
    let decision = json!({ "organization_ref": org, "programme_ref": source, "decision": "proceed", "reason": "test" });
    post(request, "/api/capacity/start-decisions", decision).await;
}

fn a_source(kind: &str) -> String {
    format!("{kind}:{}", Uuid::new_v4())
}

async fn signals(request: &axa_test::TestServer, org: &str) -> Value {
    let url = format!("/api/capacity/signals?organization={org}&from=2027-01-01&months=1");
    get(request, &url).await
}

/// A 2027 plan with no attrition, so the supply is the staff there are.
async fn a_plan(request: &axa_test::TestServer, org: &str, extra: Value) -> String {
    let mut body = json!({ "name": "Second pass", "organization_ref": org, "attrition_bp": 0,
        "horizon_start": "2027-01-01", "horizon_end": "2027-12-31" });
    for (key, value) in extra.as_object().expect("an object") {
        body[key] = value.clone();
    }
    pid_of(&post(request, "/api/workforce-plans", body).await)
}

async fn a_line(
    request: &axa_test::TestServer,
    plan: &str,
    target_on: &str,
    heads: i32,
    extra: Value,
) {
    let mut body =
        json!({ "department": "engineering", "target_on": target_on, "target_headcount": heads });
    for (key, value) in extra.as_object().expect("an object") {
        body[key] = value.clone();
    }
    put(
        request,
        &format!("/api/workforce-plans/{plan}/demand-lines"),
        body,
    )
    .await;
}

async fn publish(request: &axa_test::TestServer, plan: &str) -> Value {
    let url = format!("/api/workforce-plans/{plan}/versions/publish");
    let response = request.post(&url).await;
    assert_eq!(response.status_code(), 200, "{}", response.text());
    response.json::<Value>()
}

async fn set_levers(request: &axa_test::TestServer, plan: &str, levers: Value) -> Value {
    put(
        request,
        &format!("/api/workforce-plans/{plan}/levers"),
        levers,
    )
    .await["forecast_preview"]
        .clone()
}

fn lag(months: u32) -> Value {
    json!([{ "scope": { "scope": "default" }, "lag_months": months }])
}

/// WPM-R259: the suggestions add up. One person's free time is not offered to two over-committed pools.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn suggestions_do_not_offer_the_same_free_time_twice() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let tag = Uuid::new_v4().simple().to_string();
        let skill = pid_of(
            &post(
                &request,
                "/api/skills",
                json!({ "name": format!("S {tag}"), "category": "technical" }),
            )
            .await,
        );
        let mut over = Vec::new();
        for name in ["A", "B"] {
            let title = format!("{name} lead {tag}");
            let role = a_role(&request, &title).await;
            put(
                &request,
                &format!("/api/role-profiles/{role}/requirements"),
                json!({ "skill_pid": skill, "min_proficiency": 3, "importance": "critical" }),
            )
            .await;
            a_worker(&request, &org, "platform", &title, None).await;
            let pool = a_pool(&request, &org, &format!("{name} over {tag}"), 0).await;
            add_member(&request, &pool, &role).await;
            claim(&request, &org, &pool, &a_source("programme"), 180).await;
            over.push(pool);
        }
        let title = format!("Data engineer {tag}");
        let role = a_role(&request, &title).await;
        let qualified = a_worker(&request, &org, "data", &title, None).await;
        put(
            &request,
            &format!("/api/workers/{qualified}/skills"),
            json!({ "skill_pid": skill, "proficiency": 4 }),
        )
        .await;
        a_worker(&request, &org, "data", &title, None).await;
        let donor = a_pool(&request, &org, &format!("C donor {tag}"), 0).await;
        add_member(&request, &donor, &role).await;
        claim(&request, &org, &donor, &a_source("programme"), 20).await;

        let answer = signals(&request, &org).await;
        let offered: i64 = answer["reallocation_suggestions"]
            .as_array()
            .expect("suggestions")
            .iter()
            .filter(|s| over.iter().any(|p| s["to_pool_pid"] == p.as_str()))
            .map(|s| s["movable_fte_centi"].as_i64().expect("a figure"))
            .try_fold(0_i64, i64::checked_add)
            .expect("a total");
        assert_eq!(
            offered, 100,
            "one qualified person has 1.00 FTE to give: {answer}"
        );
    })
    .await;
}

/// WPM-R258: what is reserved for a service counts toward that service's own floor, and toward no other's.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn a_services_own_reservation_counts_toward_its_floor() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let title = format!("Nurse {}", Uuid::new_v4().simple());
        let role = a_role(&request, &title).await;
        for _ in 0..10 {
            a_worker(&request, &org, "emergency", &title, None).await;
        }
        let pool = a_pool(&request, &org, &title, 4000).await;
        add_member(&request, &pool, &role).await;
        let (ed, lab) = (a_source("service"), a_source("service"));
        put(&request, &format!("/api/skill-pools/{pool}/service-reservations"),
            json!({ "slices": [{ "service_ref": ed, "reservation_bp": 4000 }] })).await;
        for service in [&ed, &lab] {
            put(&request, "/api/service-floors",
                json!({ "service_ref": service, "pool_pid": pool, "critical": true, "minimum_fte_centi": 300 })).await;
        }
        claim(&request, &org, &pool, &a_source("programme"), 500).await;

        let view = get(&request, &format!("/api/capacity?organization={org}&from=2027-01-01&months=1")).await;
        let floors = &view["pools"][0]["cells"][0]["service_floors"];
        let of = |service: &str| {
            floors.as_array().expect("floors").iter().find(|f| f["service_ref"] == service).expect("the service")
        };
        assert_eq!(of(&ed)["standing"], "met", "1.00 left and 4.00 held for it: {view}");
        assert_eq!(of(&ed)["own_reservation_centi"], 400, "{view}");
        assert_eq!(of(&lab)["standing"], "below_floor", "{view}");
        assert_eq!(of(&lab)["own_reservation_centi"], 0, "{view}");

        let answer = signals(&request, &org).await;
        let conflicts = answer["critical_conflicts"].as_array().expect("conflicts");
        assert!(conflicts.iter().all(|c| c["service_ref"] != ed.as_str()), "{answer}");
        assert!(conflicts.iter().any(|c| c["service_ref"] == lab.as_str()), "{answer}");
    })
    .await;
}

/// WPM-R258, WPM-R260: `programme:x` and `thing:x` are one programme.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn programme_and_thing_references_name_one_programme() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let pool = a_pool(&request, &org, "One programme", 0).await;
        let id = Uuid::new_v4();
        let (typed, thing) = (format!("programme:{id}"), format!("thing:{id}"));
        for (source, fte) in [(&thing, 100), (&typed, 150)] {
            put(&request, "/api/programme-demands",
                json!({ "programme_ref": source, "pool_pid": pool, "month": "2027-01-01", "fte_centi": fte })).await;
        }
        for filter in [&typed, &thing] {
            let listed = get(&request, &format!("/api/programme-demands?pool={pool}&programme={filter}")).await;
            let rows = listed.as_array().expect("claims");
            assert_eq!(rows.len(), 1, "{filter}: {listed}");
            assert_eq!(rows[0]["programme_ref"], thing.as_str(), "{listed}");
            assert_eq!(rows[0]["fte_centi"], 150, "{listed}");
        }
        post(&request, "/api/capacity/start-decisions",
            json!({ "organization_ref": org, "programme_ref": typed, "decision": "proceed", "reason": "test" })).await;
        put(&request, "/api/capacity/actuals",
            json!({ "pool_pid": pool, "source_ref": typed, "month": "2027-01-01", "actual_fte_centi": 90, "source": "pool_owner" })).await;
        for filter in ["", typed.as_str(), thing.as_str()] {
            let mut url = format!("/api/capacity/planned-vs-actual?organization={org}&from=2027-01-01&months=1");
            if !filter.is_empty() {
                url.push_str(&format!("&source={filter}"));
            }
            let seen = get(&request, &url).await;
            let series = seen["series"].as_array().expect("series");
            assert_eq!(series.len(), 1, "one programme, one series: {seen}");
            assert_eq!(series[0]["months"][0]["planned_fte_centi"], 150, "{seen}");
            assert_eq!(series[0]["months"][0]["actual_fte_centi"], 90, "{seen}");
        }
    })
    .await;
}

/// WPM-R261: with no lag set, the observed time to fill is used where there is enough of it.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn an_unset_recruitment_lag_is_the_observed_time_to_fill_where_there_is_enough() {
    crate::requests::request_open(|request, ctx| async move {
        let db = workforce_planning_management::db::pool(&ctx);
        for (filled, expected_unmet) in [(5, 0), (4, 200)] {
            let org = an_org();
            for _ in 0..filled {
                // 45 days: a month and a half, so two months.
                sqlx::query(
                    "INSERT INTO requisitions (pid, organization_ref, department, job_title, headcount, status, opened_on, filled_on)
                     VALUES (gen_random_uuid(), $1, 'engineering', 'Engineer', 1, 'filled', CURRENT_DATE - 100, CURRENT_DATE - 55)",
                )
                .bind(&org)
                .execute(db)
                .await
                .expect("requisition");
            }
            a_worker(&request, &org, "engineering", "Engineer", None).await;
            let plan = a_plan(&request, &org, json!({})).await;
            a_line(&request, &plan, "2027-06-01", 3, json!({})).await;
            let snapshot = publish(&request, &plan).await["forecast_snapshot"].clone();
            assert_eq!(snapshot["total_unmet_centi"], expected_unmet, "{filled} filled: {snapshot}");
            let applied = strings(&snapshot["levers_applied"]);
            assert_eq!(
                applied.iter().any(|l| l.starts_with("recruitment_lag:observed_time_to_fill:months:2:from:unit")),
                filled >= 5,
                "{snapshot}"
            );
            // A lag a person states wins.
            let stated = set_levers(&request, &plan, json!({ "recruitment_lags": lag(12) })).await;
            assert_eq!(stated["total_unmet_centi"], 200, "{stated}");
        }
    })
    .await;
}

/// WPM-R261: a budget change acts where every hire can be costed, and the lines past it are unmet.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn a_budget_change_decides_which_hires_are_funded() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        for _ in 0..10 {
            a_worker(&request, &org, "engineering", "Engineer", Some(1_200_000)).await;
        }
        // Ten hires at 1,200,000 is 12,000,000 a year.
        let budget = json!({ "budget_minor": 12_000_000, "budget_currency": "GBP" });
        let plan = a_plan(&request, &org, budget.clone()).await;
        a_line(&request, &plan, "2027-06-01", 20, json!({})).await;
        for (delta_bp, unmet) in [(0, 0), (-5000, 500), (-10000, 1000)] {
            let preview = set_levers(&request, &plan, json!({
                "budget": { "kind": "change_percent", "delta_bp": delta_bp, "from_month": "2027-01-01" },
                "recruitment_lags": lag(1),
            }))
            .await;
            assert_eq!(preview["total_unmet_centi"], unmet, "{delta_bp}: {preview}");
            let applied = strings(&preview["levers_applied"]);
            assert!(applied.iter().any(|l| l.starts_with("budget_change_bp:")), "{preview}");
        }

        // Four salaried people are too few to average, and there is no benchmark: the lever says it did not act.
        let small = an_org();
        for _ in 0..4 {
            a_worker(&request, &small, "engineering", "Engineer", Some(1_200_000)).await;
        }
        let plan = a_plan(&request, &small, budget).await;
        a_line(&request, &plan, "2027-06-01", 20, json!({})).await;
        let preview = set_levers(&request, &plan, json!({
            "budget": { "kind": "change_percent", "delta_bp": -10000, "from_month": "2027-01-01" },
            "recruitment_lags": lag(1),
        }))
        .await;
        assert_eq!(preview["total_unmet_centi"], 0, "{preview}");
        let not_applied = strings(&preview["levers_not_applied"]);
        assert!(not_applied.iter().any(|l| l.starts_with("budget_change_bp:")), "{preview}");
    })
    .await;
}

/// WPM-R261: a shortage in a skill pool falls on the lines whose role the pool lists.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn a_skill_pool_shortage_falls_on_the_roles_the_pool_lists() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        let title = format!("Welder {}", Uuid::new_v4().simple());
        let role = a_role(&request, &title).await;
        for _ in 0..10 {
            a_worker(&request, &org, "engineering", &title, None).await;
        }
        let pool = a_pool(&request, &org, &title, 0).await;
        add_member(&request, &pool, &role).await;
        let plan = a_plan(&request, &org, json!({})).await;
        a_line(&request, &plan, "2027-06-01", 10, json!({ "role_profile_pid": role })).await;
        let preview = set_levers(&request, &plan, json!({
            "shortages": [{ "scope": { "scope": "pool", "pool_pid": pool }, "from_month": "2027-01-01",
                            "loss_fte_centi": 300, "label": "supplier" }],
        }))
        .await;
        assert_eq!(preview["total_unmet_centi"], 300, "{preview}");
        let applied = strings(&preview["levers_applied"]);
        assert!(applied.iter().any(|l| l.starts_with("shortage:")), "{preview}");
    })
    .await;
}

/// WPM-R261: a seat short at two dates is one seat, and a person hired for the earlier date is there for the later.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn hires_carry_from_one_target_date_to_the_next() {
    crate::requests::request_open(|request, _ctx| async move {
        let org = an_org();
        for _ in 0..5 {
            a_worker(&request, &org, "engineering", "Engineer", None).await;
        }
        let plan = a_plan(&request, &org, json!({})).await;
        a_line(&request, &plan, "2027-03-01", 10, json!({})).await;
        a_line(&request, &plan, "2027-06-01", 10, json!({})).await;
        // Nobody can be hired: five seats short, in March and still in June.
        let none = set_levers(&request, &plan, json!({})).await;
        assert_eq!(none["total_unmet_centi"], 500, "{none}");
        // Four months to hire: short in March, filled by June.
        let late = set_levers(&request, &plan, json!({ "recruitment_lags": lag(4) })).await;
        assert_eq!(late["total_unmet_centi"], 500, "{late}");
        // One month: five hires for March serve June too.
        let early = set_levers(&request, &plan, json!({ "recruitment_lags": lag(1) })).await;
        let hired: i64 = early["lever_forecast"]["lines"]
            .as_array()
            .expect("lines")
            .iter()
            .map(|l| l["new_hires_centi"].as_i64().expect("a figure"))
            .try_fold(0_i64, i64::checked_add)
            .expect("a total");
        assert_eq!(
            (early["total_unmet_centi"].as_i64(), hired),
            (Some(0), 500),
            "{early}"
        );
    })
    .await;
}

/// WPM-R265: a version also has its supply after levers scored.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn accuracy_scores_the_supply_after_levers_as_well_as_the_baseline() {
    crate::requests::request_open(|request, ctx| async move {
        let org = an_org();
        for _ in 0..10 {
            a_worker(&request, &org, "engineering", "Engineer", None).await;
        }
        let plan = a_plan(&request, &org, json!({})).await;
        let months = ["2027-01-31", "2027-02-28", "2027-03-31"];
        for target_on in months {
            a_line(&request, &plan, target_on, 10, json!({})).await;
        }
        set_levers(&request, &plan, json!({
            "shortages": [{ "scope": { "scope": "unit", "name": "engineering" }, "from_month": "2027-01-01",
                            "loss_fte_centi": 200, "label": "industrial action" }],
        }))
        .await;
        let version = pid_of(&publish(&request, &plan).await);
        for as_of in months {
            sqlx::query(
                "INSERT INTO headcount_snapshots (pid, organization_ref, department, as_of, headcount, fte_percent_total)
                 VALUES (gen_random_uuid(), $1, 'engineering', $2::date, 8, 800)",
            )
            .bind(&org)
            .bind(as_of)
            .execute(workforce_planning_management::db::pool(&ctx))
            .await
            .expect("snapshot");
        }
        let accuracy = get(&request, &format!("/api/workforce-plans/versions/{version}/accuracy")).await;
        assert_eq!(accuracy["units"][0]["mae_headcount_centi"], 200, "{accuracy}");
        assert_eq!(accuracy["with_levers"]["units"][0]["mae_headcount_centi"], 0, "{accuracy}");
    })
    .await;
}

/// WPM-R271: the task checks the chain against an anchor kept outside the database.
#[tokio::test]
#[serial]
#[ignore = "requires PostgreSQL"]
async fn the_audit_chain_task_checks_a_signed_anchor() {
    use workforce_planning_management::tasks::verify_audit_chain::{VerifyAuditChain, signed_head};
    use workforce_planning_management_domain::audit_anchor::sign_anchor;

    crate::requests::request_open(|request, ctx| async move {
        // Something to chain.
        a_pool(&request, &an_org(), "Anchored", 0).await;
        let (seq, hash): (i64, String) = sqlx::query_as(
            "SELECT chain_seq, entry_hash FROM audit_logs ORDER BY chain_seq DESC LIMIT 1",
        )
        .fetch_one(workforce_planning_management::db::pool(&ctx))
        .await
        .expect("a head");
        let dir = std::env::temp_dir().join(format!("wpm-anchor-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let key = b"a test key that is long enough to sign";
        let key_file = dir.join("key");
        std::fs::write(&key_file, [key.as_slice(), b"\n"].concat()).expect("key file");
        let run = |seq: i64, hash: String, file: &str| {
            let anchor =
                sign_anchor(seq, &hash, jiff::Timestamp::now(), "test", key).expect("an anchor");
            let path = dir.join(file);
            std::fs::write(&path, serde_json::to_string(&anchor).expect("json"))
                .expect("anchor file");
            let vars = Vars::from_cli_args(vec![
                ("anchor".to_string(), path.display().to_string()),
                ("key_file".to_string(), key_file.display().to_string()),
            ]);
            let ctx = ctx.clone();
            async move { VerifyAuditChain.run(&ctx, &vars).await }
        };
        run(seq, hash.clone(), "good")
            .await
            .expect("the chain agrees with its anchor");
        let rewritten = run(seq, "0".repeat(64), "rewritten")
            .await
            .expect_err("another hash");
        assert!(rewritten.to_string().contains("rewritten"), "{rewritten}");
        let truncated = run(seq + 1000, hash, "truncated")
            .await
            .expect_err("a shorter chain");
        assert!(truncated.to_string().contains("truncated"), "{truncated}");
        // An anchor the task signs itself is one it accepts, and a key too short or missing is said.
        let signed = signed_head(&ctx, "test", key).await.expect("signed");
        run(signed.chain_seq, signed.entry_hash.clone(), "signed")
            .await
            .expect("its own anchor");
        let vars = |pairs: &[(&str, &str)]| {
            Vars::from_cli_args(
                pairs
                    .iter()
                    .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                    .collect(),
            )
        };
        let path = key_file.display().to_string();
        VerifyAuditChain
            .run(
                &ctx,
                &vars(&[("sign", "true"), ("key_id", "test"), ("key_file", &path)]),
            )
            .await
            .expect("signs");
        let unnamed = VerifyAuditChain
            .run(&ctx, &vars(&[("sign", "true"), ("key_file", &path)]))
            .await
            .expect_err("no key name");
        assert!(unnamed.to_string().contains("key_id"), "{unnamed}");
        std::fs::write(&key_file, "short").expect("key file");
        let short = VerifyAuditChain
            .run(
                &ctx,
                &vars(&[("sign", "true"), ("key_id", "test"), ("key_file", &path)]),
            )
            .await
            .expect_err("a short key");
        assert!(short.to_string().contains("at least 16 bytes"), "{short}");
        assert!(!short.to_string().contains("short\n"), "{short}");
        std::fs::remove_dir_all(&dir).expect("tidy");
    })
    .await;
}
