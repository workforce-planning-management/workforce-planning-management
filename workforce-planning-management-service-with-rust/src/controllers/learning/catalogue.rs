//! Skills: the catalogue, declared worker proficiency, merging, and external references.

// A section of one controller: it shares the parent module's imports.
use super::{
    AppContext, Deserialize, Error, MaybeAuthUser, PidRef, Problems, Response, Result, State, Uuid,
    auth, db, debug_handler, ensure_valid, format, merge_rules, records, row_json, rules,
    unprocessable, worker_skills,
};
use crate::models::_entities::workers;
use crate::sql_time::SqlDate;
use axa::extract::{Json, Path};

/// `POST /api/skills` body.
#[derive(Debug, Deserialize)]
pub(super) struct SkillPayload {
    name: String,
    category: String,
}

/// `POST /api/skills` — add a skill to the catalog.
#[debug_handler]
pub(super) async fn create_skill(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<SkillPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_text("name", &payload.name);
    problems.cap_text("name", &payload.name);
    problems.require_token("category", rules::SKILL_CATEGORIES, &payload.category);
    ensure_valid(&problems.into_vec())?;
    let pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "INSERT INTO skills (pid, name, category) VALUES ($1, $2, $3)",
        pid,
        payload.name,
        payload.category,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(&mut tx, "skill", pid, "created", caller.actor(), None).await?;
    tx.commit().await?;
    format::json(PidRef::of(pid))
}

/// `GET /api/skills` — the catalog, each skill with the external-framework
/// references it carries (PCF name, ESCO concept URI).
#[debug_handler]
pub(super) async fn list_skills(State(ctx): State<AppContext>) -> Result<Response> {
    let rows = sqlx::query!(
        "SELECT pid, name, category FROM skills WHERE deleted_at IS NULL ORDER BY name, id"
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let refs = sqlx::query!(
        r#"SELECT skill_pid, framework_slug, "ref" AS reference, label, version FROM skill_external_refs ORDER BY id"#
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|s| {
            let mine: Vec<serde_json::Value> = refs
                .iter()
                .filter(|r| r.skill_pid == s.pid)
                .map(|r| {
                    serde_json::json!({
                        "framework": r.framework_slug,
                        "ref": r.reference,
                        "label": r.label,
                        "version": r.version,
                    })
                })
                .collect();
            serde_json::json!({
                "pid": s.pid,
                "name": s.name,
                "category": s.category,
                "external_refs": mine,
            })
        })
        .collect();
    format::json(out)
}

/// `PUT /api/skills/{pid}` body — rename and/or recategorise.
#[derive(Debug, Deserialize)]
pub(super) struct SkillUpdate {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    category: Option<String>,
}

/// `PUT /api/skills/{pid}` — rename and/or recategorise a catalogue skill.
/// Names are unique; a rename never breaks a framework import, which
/// matches by reference first.
#[debug_handler]
pub(super) async fn update_skill(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<SkillUpdate>,
) -> Result<Response> {
    let mut problems = Problems::new();
    if let Some(category) = &payload.category {
        problems.require_token("category", rules::SKILL_CATEGORIES, category);
    }
    ensure_valid(&problems.into_vec())?;
    let row = find_live_skill(&ctx, &pid).await?;
    let mut new_name = None;
    if let Some(name) = &payload.name {
        let name = rules::normalize_skill_name(name).map_err(|e| unprocessable(&e))?;
        if name != row.name {
            let taken = sqlx::query_scalar!(
                r#"SELECT 1 AS "one!" FROM skills WHERE name = $1 AND deleted_at IS NULL LIMIT 1"#,
                name
            )
            .fetch_optional(db::pool(&ctx))
            .await?
            .is_some();
            if taken {
                return Err(unprocessable("a skill with that name already exists"));
            }
            new_name = Some(name);
        }
    }
    let mut tx = db::pool(&ctx).begin().await?;
    let updated = sqlx::query!(
        "UPDATE skills SET name = COALESCE($2, name), category = COALESCE($3, category)
          WHERE id = $1
        RETURNING pid, name, category",
        row.id,
        new_name,
        payload.category,
    )
    .fetch_one(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "skill",
        updated.pid,
        "updated",
        caller.actor(),
        Some(serde_json::json!({ "name": updated.name, "category": updated.category })),
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef::of(updated.pid))
}

/// A live catalogue skill: what the handlers here need of it.
struct LiveSkill {
    id: i32,
    pid: Uuid,
    name: String,
}

async fn find_live_skill(ctx: &AppContext, pid: &str) -> Result<LiveSkill> {
    find_live_skill_by_pid(ctx, records::parse_pid(pid)?).await
}

async fn find_live_skill_by_pid(ctx: &AppContext, pid: Uuid) -> Result<LiveSkill> {
    sqlx::query_as!(
        LiveSkill,
        "SELECT id, pid, name FROM skills WHERE pid = $1 AND deleted_at IS NULL",
        pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?
    .ok_or(Error::NotFound)
}

/// `GET /api/skills/category-suggestions` — skills still `other` for which a
/// keyword rule suggests a category, with the keyword that triggered it.
/// Suggestions only: nothing changes until a planner applies them.
#[debug_handler]
pub(super) async fn category_suggestions(State(ctx): State<AppContext>) -> Result<Response> {
    let rows = sqlx::query!(
        "SELECT pid, name FROM skills WHERE deleted_at IS NULL AND category = 'other' ORDER BY name, id"
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    let unsuggested = rows
        .iter()
        .filter(|s| rules::suggest_category(&s.name).is_none())
        .count();
    let out: Vec<serde_json::Value> = rows
        .iter()
        .filter_map(|s| {
            rules::suggest_category(&s.name).map(|(category, keyword)| {
                serde_json::json!({
                    "pid": s.pid,
                    "name": s.name,
                    "suggested": category,
                    "keyword": keyword,
                })
            })
        })
        .collect();
    format::json(serde_json::json!({
        "derivation": "ordered keyword rules over the skill name (compliance, leadership, \
                       technical, domain); a suggestion for a planner to accept or correct, \
                       never applied automatically",
        "suggestions": out,
        "unsuggested": unsuggested,
    }))
}

/// `POST /api/skills/category-suggestions/apply` body.
#[derive(Debug, Deserialize)]
pub(super) struct ApplySuggestions {
    skill_pids: Vec<Uuid>,
}

/// `POST /api/skills/category-suggestions/apply` — apply the **current**
/// suggestion to the chosen skills (still `other`); skills with no
/// suggestion, or no longer `other`, are left alone and counted.
#[debug_handler]
pub(super) async fn apply_suggestions(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<ApplySuggestions>,
) -> Result<Response> {
    let (mut applied, mut skipped) = (0usize, 0usize);
    let mut tx = db::pool(&ctx).begin().await?;
    for pid in &payload.skill_pids {
        let found = sqlx::query!(
            "SELECT id, pid, name, category FROM skills WHERE pid = $1 AND deleted_at IS NULL",
            pid,
        )
        .fetch_optional(&mut *tx)
        .await?;
        let suggestion = found
            .as_ref()
            .filter(|s| s.category == "other")
            .and_then(|s| rules::suggest_category(&s.name));
        match (found, suggestion) {
            (Some(row), Some((category, _))) => {
                sqlx::query!(
                    "UPDATE skills SET category = $2 WHERE id = $1",
                    row.id,
                    category,
                )
                .execute(&mut *tx)
                .await?;
                db::audit(
                    &mut tx,
                    "skill",
                    row.pid,
                    "categorised",
                    caller.actor(),
                    Some(serde_json::json!({ "category": category })),
                )
                .await?;
                crate::controllers::tally::bump(&mut applied);
            }
            _ => crate::controllers::tally::bump(&mut skipped),
        }
    }
    tx.commit().await?;
    format::json(serde_json::json!({ "applied": applied, "skipped": skipped }))
}

/// Count where a skill is used.
async fn skill_usage(ctx: &AppContext, skill_pid: Uuid) -> Result<merge_rules::Usage> {
    let row = sqlx::query!(
        r#"SELECT
             (SELECT COUNT(*) FROM worker_skills WHERE skill_pid = $1 AND deleted_at IS NULL) AS "declared_by!",
             (SELECT COUNT(*) FROM role_skill_requirements WHERE skill_pid = $1) AS "required_by_profiles!",
             (SELECT COUNT(*) FROM development_plan_items WHERE skill_pid = $1) AS "in_development_plans!",
             (SELECT COUNT(*) FROM initiative_skill_shifts WHERE skill_pid = $1) AS "in_initiatives!",
             (SELECT COUNT(*) FROM skill_pool_members WHERE skill_pid = $1 AND deleted_at IS NULL) AS "in_pools!",
             (SELECT COUNT(*) FROM skill_courses WHERE skill_pid = $1 AND deleted_at IS NULL) AS "in_courses!",
             (SELECT COUNT(*) FROM worker_aspirations WHERE skill_pid = $1 AND deleted_at IS NULL)
               + (SELECT COUNT(*) FROM worker_goals WHERE skill_pid = $1 AND deleted_at IS NULL)
               + (SELECT COUNT(*) FROM cpd_entries WHERE skill_pid = $1 AND deleted_at IS NULL) AS "in_personal_records!""#,
        skill_pid,
    )
    .fetch_one(db::pool(ctx))
    .await?;
    Ok(merge_rules::Usage {
        declared_by: crate::controllers::count_usize(row.declared_by)?,
        required_by_profiles: crate::controllers::count_usize(row.required_by_profiles)?,
        in_development_plans: crate::controllers::count_usize(row.in_development_plans)?,
        in_initiatives: crate::controllers::count_usize(row.in_initiatives)?,
        in_pools: crate::controllers::count_usize(row.in_pools)?,
        in_courses: crate::controllers::count_usize(row.in_courses)?,
        in_personal_records: crate::controllers::count_usize(row.in_personal_records)?,
    })
}

fn usage_json(u: &merge_rules::Usage) -> serde_json::Value {
    serde_json::json!({
        "declared_by": u.declared_by,
        "required_by_profiles": u.required_by_profiles,
        "in_development_plans": u.in_development_plans,
        "in_initiatives": u.in_initiatives,
        "in_pools": u.in_pools,
        "in_courses": u.in_courses,
        "in_personal_records": u.in_personal_records,
        "total": u.total(),
        "deletable": u.deletable(),
    })
}

/// `GET /api/skills/{pid}/usage` — where a skill is used, and whether it can
/// be deleted (only when nothing uses it; otherwise merge it).
#[debug_handler]
pub(super) async fn skill_usage_view(
    State(ctx): State<AppContext>,
    Path(pid): Path<String>,
) -> Result<Response> {
    let skill = find_live_skill(&ctx, &pid).await?;
    format::json(usage_json(&skill_usage(&ctx, skill.pid).await?))
}

/// `DELETE /api/skills/{pid}` — delete a skill **nothing uses** (soft-delete;
/// its external references and its mappings to other skills go with it). A skill in use is refused with `422`:
/// merge it into another instead.
#[debug_handler]
pub(super) async fn delete_skill(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
) -> Result<Response> {
    let skill = find_live_skill(&ctx, &pid).await?;
    let usage = skill_usage(&ctx, skill.pid).await?;
    if !usage.deletable() {
        let places = usage
            .total()
            .ok_or_else(|| crate::controllers::internal("a skill's use count overflowed"))?;
        return Err(unprocessable(&format!(
            "the skill is in use ({places} place(s)); merge it into another skill instead",
        )));
    }
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        "DELETE FROM skill_external_refs WHERE skill_pid = $1",
        skill.pid
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM skill_mappings WHERE from_skill_pid = $1 OR to_skill_pid = $1",
        skill.pid
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "UPDATE skills SET deleted_at = now() WHERE id = $1",
        skill.id
    )
    .execute(&mut *tx)
    .await?;
    db::audit(&mut tx, "skill", skill.pid, "deleted", caller.actor(), None).await?;
    tx.commit().await?;
    format::empty_json()
}

/// `POST /api/skills/{pid}/merge` body.
#[derive(Debug, Deserialize)]
pub(super) struct MergePayload {
    into_pid: Uuid,
}

/// The skill history through a merge (WPM-T821). Somebody who has a history in only the source keeps it under the target. Somebody who
/// has one in both keeps the two as they were recorded, the source's ending now, and the level now held is recorded in the target's.
async fn merge_skill_history(
    connection: &mut sqlx::PgConnection,
    source: Uuid,
    target: Uuid,
    now_hold: &[(Uuid, i32)],
    actor: Option<&str>,
) -> Result<()> {
    sqlx::query!(
        "UPDATE worker_skill_history h SET skill_pid = $2
          WHERE h.skill_pid = $1
            AND NOT EXISTS (SELECT 1 FROM worker_skill_history t WHERE t.worker_pid = h.worker_pid AND t.skill_pid = $2)",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE worker_skill_history SET ended_at = now() WHERE skill_pid = $1 AND ended_at IS NULL",
        source,
    )
    .execute(&mut *connection)
    .await?;
    for (worker, level) in now_hold {
        crate::models::skill_history::record_in(
            connection,
            *worker,
            target,
            Some(*level),
            "merged",
            actor,
            true,
        )
        .await?;
    }
    Ok(())
}

/// How many records a merge folded into one the target already had, and how many it moved over.
struct Repointed {
    merged: usize,
    moved: usize,
}

/// Repoint the pools, courses, mappings and people's own records that name `source` (WPM-T821).
async fn merge_skill_elsewhere(
    connection: &mut sqlx::PgConnection,
    source: Uuid,
    target: Uuid,
) -> Result<Repointed> {
    let mut rows = Rows::default();
    merge_skill_supply(connection, source, target, &mut rows).await?;
    merge_skill_mentions(connection, source, target, &mut rows).await?;
    let count = |n: u64| {
        usize::try_from(n)
            .map_err(|_| crate::controllers::internal("a count of merged records overflowed"))
    };
    Ok(Repointed {
        merged: count(rows.merged)?,
        moved: count(rows.moved)?,
    })
}

/// Rows folded and moved so far, as the database counts them.
#[derive(Default)]
struct Rows {
    merged: u64,
    moved: u64,
}

/// The pools and courses. Where the target is already there, a pool keeps the lower minimum, since whoever counted by either still
/// counts, and a course keeps the target's own row.
async fn merge_skill_supply(
    connection: &mut sqlx::PgConnection,
    source: Uuid,
    target: Uuid,
    rows: &mut Rows,
) -> Result<()> {
    use crate::controllers::tally;
    sqlx::query!(
        "UPDATE skill_pool_members t SET min_proficiency = LEAST(t.min_proficiency, s.least)
           FROM (SELECT pool_pid, min(min_proficiency) AS least FROM skill_pool_members
                  WHERE skill_pid = $1 AND deleted_at IS NULL GROUP BY pool_pid) s
          WHERE t.pool_pid = s.pool_pid AND t.skill_pid = $2 AND t.deleted_at IS NULL",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    let done = sqlx::query!(
        "UPDATE skill_pool_members s SET deleted_at = now()
          WHERE s.skill_pid = $1 AND s.deleted_at IS NULL
            AND EXISTS (SELECT 1 FROM skill_pool_members t WHERE t.pool_pid = s.pool_pid AND t.skill_pid = $2 AND t.deleted_at IS NULL)",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    tally::add(&mut rows.merged, done.rows_affected())?;
    let done = sqlx::query!(
        "UPDATE skill_pool_members SET skill_pid = $2 WHERE skill_pid = $1 AND deleted_at IS NULL",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    tally::add(&mut rows.moved, done.rows_affected())?;
    let done = sqlx::query!(
        "UPDATE skill_courses s SET deleted_at = now()
          WHERE s.skill_pid = $1 AND s.deleted_at IS NULL
            AND EXISTS (SELECT 1 FROM skill_courses t WHERE t.course_ref = s.course_ref AND t.skill_pid = $2 AND t.deleted_at IS NULL)",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    tally::add(&mut rows.merged, done.rows_affected())?;
    let done = sqlx::query!(
        "UPDATE skill_courses SET skill_pid = $2 WHERE skill_pid = $1 AND deleted_at IS NULL",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    tally::add(&mut rows.moved, done.rows_affected())?;
    Ok(())
}

/// The mappings to other skills, and people's own aspirations, goals and continuing-development entries.
async fn merge_skill_mentions(
    connection: &mut sqlx::PgConnection,
    source: Uuid,
    target: Uuid,
    rows: &mut Rows,
) -> Result<()> {
    use crate::controllers::tally;
    // A mapping between the two would now be of a skill to itself; one the target has already is kept as it is.
    let done = sqlx::query!(
        "DELETE FROM skill_mappings s
          WHERE (s.from_skill_pid = $1 AND (s.to_skill_pid = $2 OR EXISTS
                  (SELECT 1 FROM skill_mappings t WHERE t.from_skill_pid = $2 AND t.to_skill_pid = s.to_skill_pid)))
             OR (s.to_skill_pid = $1 AND (s.from_skill_pid = $2 OR EXISTS
                  (SELECT 1 FROM skill_mappings t WHERE t.to_skill_pid = $2 AND t.from_skill_pid = s.from_skill_pid)))",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    tally::add(&mut rows.merged, done.rows_affected())?;
    let done = sqlx::query!(
        "UPDATE skill_mappings
            SET from_skill_pid = CASE WHEN from_skill_pid = $1 THEN $2 ELSE from_skill_pid END,
                to_skill_pid = CASE WHEN to_skill_pid = $1 THEN $2 ELSE to_skill_pid END
          WHERE from_skill_pid = $1 OR to_skill_pid = $1",
        source,
        target,
    )
    .execute(&mut *connection)
    .await?;
    tally::add(&mut rows.moved, done.rows_affected())?;
    for done in [
        sqlx::query!(
            "UPDATE worker_aspirations SET skill_pid = $2 WHERE skill_pid = $1",
            source,
            target,
        )
        .execute(&mut *connection)
        .await?,
        sqlx::query!(
            "UPDATE worker_goals SET skill_pid = $2 WHERE skill_pid = $1",
            source,
            target,
        )
        .execute(&mut *connection)
        .await?,
        sqlx::query!(
            "UPDATE cpd_entries SET skill_pid = $2 WHERE skill_pid = $1",
            source,
            target,
        )
        .execute(&mut *connection)
        .await?,
    ] {
        tally::add(&mut rows.moved, done.rows_affected())?;
    }
    Ok(())
}

/// `POST /api/skills/{pid}/merge` — fold this skill into another and retire
/// it. Everything pointing at it is repointed at the target; where both
/// already appear (a worker who declared both, a profile requiring both, a
/// plan listing both) the stronger statement is kept. One transaction.
#[debug_handler]
#[expect(
    clippy::too_many_lines,
    reason = "one repointing pass per referencing table"
)]
pub(super) async fn merge_skill(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<MergePayload>,
) -> Result<Response> {
    let source = find_live_skill(&ctx, &pid).await?;
    if source.pid == payload.into_pid {
        return Err(unprocessable("a skill cannot be merged into itself"));
    }
    let target = find_live_skill_by_pid(&ctx, payload.into_pid).await?;
    let mut tx = db::pool(&ctx).begin().await?;
    let (mut merged, mut moved) = (0usize, 0usize);
    let mut now_hold: Vec<(Uuid, i32)> = Vec::new();

    // Worker declarations.
    for row in sqlx::query!(
        r#"SELECT id, worker_pid, proficiency, target, assessed_on, deleted_at
             FROM worker_skills WHERE skill_pid = $1 ORDER BY id"#,
        source.pid,
    )
    .fetch_all(&mut *tx)
    .await?
    {
        let twin = sqlx::query!(
            r#"SELECT id, proficiency, target, assessed_on, deleted_at IS NULL AS "live!" FROM worker_skills WHERE worker_pid = $1 AND skill_pid = $2 LIMIT 1"#,
            row.worker_pid,
            target.pid,
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(twin) = twin {
            if twin.live || row.deleted_at.is_none() {
                now_hold.push((
                    row.worker_pid,
                    merge_rules::merge_level(twin.proficiency, row.proficiency),
                ));
            }
            // The stronger statement is kept; a live declaration revives a retired twin.
            sqlx::query!(
                "UPDATE worker_skills
                    SET proficiency = $2, target = $3, assessed_on = $4,
                        deleted_at = CASE WHEN $5 THEN NULL ELSE deleted_at END
                  WHERE id = $1",
                twin.id,
                merge_rules::merge_level(twin.proficiency, row.proficiency),
                merge_rules::merge_target(twin.target, row.target),
                twin.assessed_on.max(row.assessed_on),
                row.deleted_at.is_none(),
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query!("DELETE FROM worker_skills WHERE id = $1", row.id)
                .execute(&mut *tx)
                .await?;
            crate::controllers::tally::bump(&mut merged);
        } else {
            sqlx::query!(
                "UPDATE worker_skills SET skill_pid = $2 WHERE id = $1",
                row.id,
                target.pid,
            )
            .execute(&mut *tx)
            .await?;
            crate::controllers::tally::bump(&mut moved);
        }
    }
    merge_skill_history(&mut tx, source.pid, target.pid, &now_hold, caller.actor()).await?;
    let elsewhere = merge_skill_elsewhere(&mut tx, source.pid, target.pid).await?;
    crate::controllers::tally::add(&mut merged, elsewhere.merged)?;
    crate::controllers::tally::add(&mut moved, elsewhere.moved)?;
    // Role requirements.
    for row in sqlx::query!(
        "SELECT id, role_profile_pid, min_proficiency, importance, note, source_level, source_scale_max
           FROM role_skill_requirements WHERE skill_pid = $1 ORDER BY id",
        source.pid,
    )
    .fetch_all(&mut *tx)
    .await?
    {
        let twin = sqlx::query!(
            "SELECT id, min_proficiency, importance, note, source_level FROM role_skill_requirements
              WHERE role_profile_pid = $1 AND skill_pid = $2 LIMIT 1",
            row.role_profile_pid,
            target.pid,
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(twin) = twin {
            let take_level = twin.source_level.is_none();
            sqlx::query!(
                "UPDATE role_skill_requirements
                    SET min_proficiency = $2, importance = $3, note = COALESCE(note, $4),
                        source_level = CASE WHEN $5 THEN $6 ELSE source_level END,
                        source_scale_max = CASE WHEN $5 THEN $7 ELSE source_scale_max END
                  WHERE id = $1",
                twin.id,
                merge_rules::merge_level(twin.min_proficiency, row.min_proficiency),
                merge_rules::stronger_importance(&twin.importance, &row.importance),
                row.note,
                take_level,
                row.source_level,
                row.source_scale_max,
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query!("DELETE FROM role_skill_requirements WHERE id = $1", row.id)
                .execute(&mut *tx)
                .await?;
            crate::controllers::tally::bump(&mut merged);
        } else {
            sqlx::query!(
                "UPDATE role_skill_requirements SET skill_pid = $2 WHERE id = $1",
                row.id,
                target.pid,
            )
            .execute(&mut *tx)
            .await?;
            crate::controllers::tally::bump(&mut moved);
        }
    }
    // Initiative skill shifts: the target's statement wins a conflict.
    for row in sqlx::query!(
        "SELECT id, initiative_pid FROM initiative_skill_shifts WHERE skill_pid = $1 ORDER BY id",
        source.pid,
    )
    .fetch_all(&mut *tx)
    .await?
    {
        let twin_exists = sqlx::query_scalar!(
            r#"SELECT 1 AS "one!" FROM initiative_skill_shifts WHERE initiative_pid = $1 AND skill_pid = $2 LIMIT 1"#,
            row.initiative_pid,
            target.pid,
        )
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if twin_exists {
            sqlx::query!("DELETE FROM initiative_skill_shifts WHERE id = $1", row.id)
                .execute(&mut *tx)
                .await?;
            crate::controllers::tally::bump(&mut merged);
        } else {
            sqlx::query!(
                "UPDATE initiative_skill_shifts SET skill_pid = $2 WHERE id = $1",
                row.id,
                target.pid,
            )
            .execute(&mut *tx)
            .await?;
            crate::controllers::tally::bump(&mut moved);
        }
    }
    // Development-plan items: the target's item wins a conflict.
    for row in sqlx::query!(
        "SELECT id, plan_pid FROM development_plan_items WHERE skill_pid = $1 ORDER BY id",
        source.pid,
    )
    .fetch_all(&mut *tx)
    .await?
    {
        let twin_exists = sqlx::query_scalar!(
            r#"SELECT 1 AS "one!" FROM development_plan_items WHERE plan_pid = $1 AND skill_pid = $2 LIMIT 1"#,
            row.plan_pid,
            target.pid,
        )
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if twin_exists {
            sqlx::query!("DELETE FROM development_plan_items WHERE id = $1", row.id)
                .execute(&mut *tx)
                .await?;
            crate::controllers::tally::bump(&mut merged);
        } else {
            sqlx::query!(
                "UPDATE development_plan_items SET skill_pid = $2 WHERE id = $1",
                row.id,
                target.pid,
            )
            .execute(&mut *tx)
            .await?;
            crate::controllers::tally::bump(&mut moved);
        }
    }
    // External references: keep the target's per framework, move the rest.
    for row in sqlx::query!(
        "SELECT id, framework_slug FROM skill_external_refs WHERE skill_pid = $1 ORDER BY id",
        source.pid,
    )
    .fetch_all(&mut *tx)
    .await?
    {
        let has = sqlx::query_scalar!(
            r#"SELECT 1 AS "one!" FROM skill_external_refs WHERE skill_pid = $1 AND framework_slug = $2 LIMIT 1"#,
            target.pid,
            row.framework_slug,
        )
        .fetch_optional(&mut *tx)
        .await?
        .is_some();
        if has {
            sqlx::query!("DELETE FROM skill_external_refs WHERE id = $1", row.id)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query!(
                "UPDATE skill_external_refs SET skill_pid = $2 WHERE id = $1",
                row.id,
                target.pid,
            )
            .execute(&mut *tx)
            .await?;
        }
    }
    sqlx::query!(
        "UPDATE skills SET deleted_at = now() WHERE id = $1",
        source.id
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "skill",
        source.pid,
        "merged",
        caller.actor(),
        Some(serde_json::json!({
            "into": target.pid, "from_name": source.name, "records_moved": moved, "records_merged": merged,
        })),
    )
    .await?;
    tx.commit().await?;
    format::json(serde_json::json!({
        "merged_into": target.pid,
        "records_moved": moved,
        "records_merged": merged,
    }))
}

/// `POST /api/skills/{pid}/refs` body.
#[derive(Debug, Deserialize)]
pub(super) struct SkillRefPayload {
    framework_slug: String,
    #[serde(rename = "ref")]
    reference: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    version: Option<String>,
}

/// `POST /api/skills/{pid}/refs` — record how this skill is known in an
/// external framework (e.g. an ESCO concept URI). One per skill per
/// framework; a reference names one skill.
#[debug_handler]
pub(super) async fn add_skill_ref(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<SkillRefPayload>,
) -> Result<Response> {
    let mut problems = Problems::new();
    problems.require_text("framework_slug", &payload.framework_slug);
    problems.require_text("ref", &payload.reference);
    problems.cap_text("ref", &payload.reference);
    ensure_valid(&problems.into_vec())?;
    let skill = find_live_skill(&ctx, &pid).await?;
    // A reference into ESCO must name a concept in the pinned local copy
    // (when one has been loaded).
    if payload.framework_slug.trim() == "esco" {
        let loaded = sqlx::query_scalar!(r#"SELECT 1 AS "one!" FROM esco_skills LIMIT 1"#)
            .fetch_optional(db::pool(&ctx))
            .await?
            .is_some();
        let known = sqlx::query_scalar!(
            r#"SELECT 1 AS "one!" FROM esco_skills WHERE uri = $1 LIMIT 1"#,
            payload.reference,
        )
        .fetch_optional(db::pool(&ctx))
        .await?
        .is_some();
        if loaded && !known {
            return Err(unprocessable(
                "that URI is not an ESCO skill in the pinned copy",
            ));
        }
    }
    let clash = sqlx::query_scalar!(
        r#"SELECT 1 AS "one!" FROM skill_external_refs
            WHERE framework_slug = $1 AND (skill_pid = $2 OR "ref" = $3) LIMIT 1"#,
        payload.framework_slug,
        skill.pid,
        payload.reference,
    )
    .fetch_optional(db::pool(&ctx))
    .await?
    .is_some();
    if clash {
        return Err(unprocessable(
            "this skill already has a reference in that framework, or the reference names another skill",
        ));
    }
    let ref_pid = Uuid::new_v4();
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!(
        r#"INSERT INTO skill_external_refs (pid, skill_pid, framework_slug, "ref", label, version)
           VALUES ($1, $2, $3, $4, $5, $6)"#,
        ref_pid,
        skill.pid,
        payload.framework_slug.trim(),
        payload.reference,
        payload.label,
        payload.version,
    )
    .execute(&mut *tx)
    .await?;
    db::audit(
        &mut tx,
        "skill",
        skill.pid,
        "reference_added",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(PidRef::of(ref_pid))
}

/// `DELETE /api/skills/{pid}/refs/{framework_slug}`.
#[debug_handler]
pub(super) async fn remove_skill_ref(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path((pid, framework)): Path<(String, String)>,
) -> Result<Response> {
    let skill = find_live_skill(&ctx, &pid).await?;
    let id = sqlx::query_scalar!(
        "SELECT id FROM skill_external_refs WHERE skill_pid = $1 AND framework_slug = $2 LIMIT 1",
        skill.pid,
        framework,
    )
    .fetch_optional(db::pool(&ctx))
    .await?
    .ok_or(Error::NotFound)?;
    let mut tx = db::pool(&ctx).begin().await?;
    sqlx::query!("DELETE FROM skill_external_refs WHERE id = $1", id)
        .execute(&mut *tx)
        .await?;
    db::audit(
        &mut tx,
        "skill",
        skill.pid,
        "reference_removed",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::empty_json()
}

/// `PUT /api/workers/{pid}/skills` body — declare (upsert) an
/// worker's proficiency in a skill (1–5, optional target).
#[derive(Debug, Deserialize)]
pub(crate) struct WorkerSkillPayload {
    skill_pid: Uuid,
    /// WPM's 1–5. May be left out when a framework level is given: it is then worked out by the stated mapping.
    #[serde(default)]
    proficiency: Option<i32>,
    #[serde(default)]
    target: Option<i32>,
    /// The framework the level was stated on (e.g. `sfia`), with `framework_level` on its own scale.
    #[serde(default)]
    framework: Option<String>,
    #[serde(default)]
    framework_level: Option<i32>,
}

/// `PUT /api/workers/{pid}/skills` — declare or update the
/// proficiency (one row per worker+skill).
#[debug_handler]
pub(super) async fn declare_skill(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Path(pid): Path<String>,
    Json(payload): Json<WorkerSkillPayload>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    declare_skill_for(&ctx, &caller, &worker, payload).await
}

/// Declare or update this worker's level in a skill. Shared by HR's route and `/api/me`.
#[expect(
    clippy::too_many_lines,
    reason = "validate, map the framework level, upsert, history and audit, linearly"
)]
async fn declare_skill_for(
    ctx: &AppContext,
    caller: &MaybeAuthUser,
    worker: &workers::Model,
    payload: WorkerSkillPayload,
) -> Result<Response> {
    let mut problems = Problems::new();
    if let Some(p) = payload.proficiency
        && !rules::valid_proficiency(p)
    {
        problems.push("proficiency must be between 1 and 5");
    }
    if payload.proficiency.is_none() && payload.framework_level.is_none() {
        problems.push("give proficiency, or framework and framework_level");
    }
    if let Some(target) = payload.target
        && !rules::valid_proficiency(target)
    {
        problems.push("target must be between 1 and 5");
    }
    ensure_valid(&problems.into_vec())?;
    let skill = find_live_skill_by_pid(ctx, payload.skill_pid).await?;
    let native = crate::controllers::sfia::resolve_native(
        ctx,
        payload.framework.as_deref(),
        payload.framework_level,
    )
    .await?;
    if let Some(n) = &native {
        crate::controllers::sfia::check_defined(ctx, skill.pid, n).await?;
    }
    // A stated 1–5 stands; otherwise the framework level is mapped, and the mapping is shown wherever it is read.
    let proficiency = payload
        .proficiency
        .or_else(|| native.as_ref().map(|n| n.wpm))
        .ok_or_else(|| unprocessable("give proficiency, or framework and framework_level"))?;
    let existing = sqlx::query_scalar!(
        "SELECT id FROM worker_skills WHERE worker_pid = $1 AND skill_pid = $2 LIMIT 1",
        worker.pid,
        skill.pid,
    )
    .fetch_optional(db::pool(ctx))
    .await?;
    let today = crate::dates::today();
    let (source_framework, source_level, source_scale_max) =
        native.as_ref().map_or((None, None, None), |n| {
            (Some(n.framework.clone()), Some(n.level), Some(n.scale_max))
        });
    let mut tx = db::pool(ctx).begin().await?;
    let row = match existing {
        Some(id) => {
            sqlx::query_as!(
                worker_skills::Model,
                r#"UPDATE worker_skills
                      SET proficiency = $2, source_framework = $3, source_level = $4, source_scale_max = $5, target = $6,
                          assessed_on = $7, deleted_at = NULL
                    WHERE id = $1
                RETURNING created_at, updated_at, id, pid, worker_pid, skill_pid,
                          proficiency, target, assessed_on, source_framework, source_level, source_scale_max,
                          deleted_at"#,
                id,
                proficiency,
                source_framework,
                source_level,
                source_scale_max,
                payload.target,
                SqlDate(today),
            )
            .fetch_one(&mut *tx)
            .await?
        }
        None => {
            sqlx::query_as!(
                worker_skills::Model,
                r#"INSERT INTO worker_skills
                          (pid, worker_pid, skill_pid, proficiency, target, assessed_on, source_framework, source_level,
                           source_scale_max)
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                RETURNING created_at, updated_at, id, pid, worker_pid, skill_pid,
                          proficiency, target, assessed_on, source_framework, source_level, source_scale_max,
                          deleted_at"#,
                Uuid::new_v4(),
                worker.pid,
                skill.pid,
                proficiency,
                payload.target,
                SqlDate(today),
                source_framework,
                source_level,
                source_scale_max,
            )
            .fetch_one(&mut *tx)
            .await?
        }
    };
    crate::models::skill_history::record_in(
        &mut tx,
        worker.pid,
        skill.pid,
        Some(proficiency),
        "declared",
        caller.actor(),
        auth::acting_for_other(caller, &worker.person_ref),
    )
    .await?;
    db::audit(
        &mut tx,
        "worker_skill",
        row.pid,
        "declared",
        caller.actor(),
        None,
    )
    .await?;
    tx.commit().await?;
    format::json(row_json(&row)?)
}

/// `PUT /api/me/skills` — the caller's own level in a skill (WPM-T760).
#[debug_handler]
pub(crate) async fn declare_my_skill(
    State(ctx): State<AppContext>,
    caller: MaybeAuthUser,
    Json(payload): Json<WorkerSkillPayload>,
) -> Result<Response> {
    let worker = crate::controllers::me::me_worker(&ctx, &caller).await?;
    declare_skill_for(&ctx, &caller, &worker, payload).await
}

/// `GET /api/workers/{pid}/skills` — one worker's declared skills.
#[debug_handler]
pub(super) async fn list_worker_skills(
    State(ctx): State<AppContext>,
    Path(pid): Path<String>,
) -> Result<Response> {
    let worker = records::worker_by_pid(&ctx, records::parse_pid(&pid)?).await?;
    let rows = sqlx::query_as!(
        worker_skills::Model,
        r#"SELECT created_at, updated_at, id, pid, worker_pid, skill_pid,
                  proficiency, target, assessed_on, source_framework, source_level, source_scale_max,
                  deleted_at
             FROM worker_skills WHERE worker_pid = $1 AND deleted_at IS NULL ORDER BY id"#,
        worker.pid,
    )
    .fetch_all(db::pool(&ctx))
    .await?;
    // Where a level was stated on a framework's own scale, say so, with the framework's wording and the mapping used.
    let stated: Vec<_> = rows
        .iter()
        .map(|r| (r.skill_pid, r.source_framework.as_deref(), r.source_level))
        .collect();
    let described = crate::controllers::sfia::native_descriptions(&ctx, &stated).await?;
    let names = crate::controllers::sfia::framework_names(&ctx).await?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            let mut v = crate::controllers::row_json(r)?;
            if r.source_level.is_some()
                && let Some(object) = v.as_object_mut()
            {
                object.insert(
                    "mapping".into(),
                    serde_json::json!(crate::rules::sfia::MAPPING_NAME),
                );
                object.insert(
                    "native_description".into(),
                    serde_json::json!(described.get(&r.skill_pid)),
                );
                object.insert(
                    "source_framework_name".into(),
                    serde_json::json!(r.source_framework.as_ref().and_then(|f| names.get(f))),
                );
            }
            Ok(v)
        })
        .collect::<Result<_>>()?;
    format::json(out)
}
