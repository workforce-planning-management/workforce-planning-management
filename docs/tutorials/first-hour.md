# Tutorial: your first hour

Start the container demo, load fictitious data, look at three things in the
browser, and read the same things through the API. It is written for someone
who is evaluating WPM and has not run it before.

> ⚠️ **Demo software, not yet ready for production use.** Synthetic data only.
> The demo runs with **sign-in turned off**: anyone who can reach the port can
> read and write everything. Keep it on your own machine and never load real
> records. See [spec/regulatory.md](../../spec/regulatory.md) and
> [the path to production](../../locales/en-001/path-to-production/index.md).

**What was run, and where.** Every command below was run on 2026-12-10, on one
macOS laptop, against a fresh local clone of commit `d5ed6a66`, with Podman
6.2.1 (its compose provider was docker-compose 5.8.1), Python 3.11, Node.js
26.8, pnpm 12.10, curl, and jq 1.8. Later the same day the interface was put
in a container (WPM-T715), and steps 2, 3, 4 and 7 were run again that way,
on other ports and in a working copy, not a fresh clone. The limits of both
runs are listed [at the end](#what-this-tutorial-did-not-check). Nothing here
was run on Linux or Windows.

## 0. What you need

- **git**, **curl**, and **jq**.
- **Podman** with a compose provider (`podman compose version` prints one).
  The project uses Podman, not Docker.
- **Python 3**, for the script that loads the demo data. It uses the standard
  library only.
- Free ports **1241** (the API), **1025** and **8025** (the demo mail server),
  and **5173** (the interface). The compose file binds all of them to
  `127.0.0.1` only.

You do not need Rust, PostgreSQL, Node.js or pnpm on your machine: the
containers bring them. Node.js 26 and pnpm are needed only if you want to
change the interface and see the change at once
([below](#if-you-are-changing-the-interface)).

## 1. Get the code

```sh
git clone https://github.com/workforce-planning-management/workforce-planning-management.git
cd workforce-planning-management
```

A fresh clone is the simplest start. A checkout where the service has already
been built with `cargo` works too since 2026-12-10: before that date the
image build sent the whole `target/` directory to the builder (many
gigabytes); see [the limits](#what-this-tutorial-did-not-check).

## 2. Start the demo

```sh
podman compose up --build -d --wait
curl http://localhost:1241/_health/live
```

The first command builds three images and starts five containers: PostgreSQL,
Redis, a demo mail server that delivers nothing outside the machine, the API,
and the web interface ([compose.yaml](../../compose.yaml)). `--wait` returns
once every container reports healthy. It took 7 minutes 43 seconds here, with
the base images already on the machine; almost all of that is the API's
build, and the interface's image took about one minute. The second command
answers `{"ok":true}`. The API applies its database migrations itself when it
starts.

Check what the demo has turned off:

```sh
curl http://localhost:1241/_posture
```

It answers `{"auth_enforced":false}`. A production start refuses to run that
way ([SECURITY.md](../../SECURITY.md), section 8).

In a copy of the repository from before 2026-12-10 the API's health check
never passed although the API was serving, so `--wait` exited with an error
after about two minutes, and there was no interface container; there, leave
`--wait` out, use the `curl` above, and start the interface as in
[If you are changing the interface](#if-you-are-changing-the-interface).

## 3. Load the fictitious data

Two steps. The first loads a small synthetic organization. That task runs only
in the development or test environment, so the one command names it
([WPM-R240](../../spec/production-readiness.md#wpm-r240--made-up-records-are-loaded-only-in-development-or-test)):

```sh
podman compose exec -e APP_ENV=development api /app/workforce-planning-management task seed
```

It prints one line that ends `46 workers in all`. Without `-e
APP_ENV=development` it answers `refused: task seed runs only in development
or test` and writes nothing.

The second step fills the rest through the public API, so every rule that
guards a write still applies:

```sh
python3 scripts/demo-data.py http://localhost:1241
```

It prints one line per step (organizations, skills, capacity, rota, learning,
payroll, and others) and ends with `Done. 0 step(s) failed`. It took a few
seconds here. Every name it makes is fictitious.

## 4. Open the interface

The interface is already running: step 2 started it in its own container.

Open <http://localhost:5173/en-001/signin>. Type `example@example.com` in
**Email** and submit the form. The button says **Send magic link**, but no
email is sent: the compose file sets
`WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL`, and with it that one address
opens the guided tour at `/en-001/demo`. A banner on every page says
"Demo: every person, figure and document here is fictitious."

Never point `WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL` at a service that
holds real data ([INSTALL.md](../../INSTALL.md)).

You can read and save here. To check the whole path in one go (sign in, read,
save, and a save from another site refused), run
`python3 scripts/demo-smoke.py http://localhost:5173`; it writes one
announcement titled "Smoke check" to the fictitious data.

### Read a worker

Open **Workers** (<http://localhost:5173/en-001/workers>) and choose
**Test Head 001**. The page shows the job title, department, status, FTE, and
salary, a **Download my data** link, and sections for leave, payslips,
training, skills, adjustments, and more.

Two things to notice:

- The record points at a person; it does not copy one. Step 5 shows the
  `person:` reference.
- With sign-in off you see everything. In a real deployment the access policy
  masks salary and other fields by role ([spec/auth.md](../../spec/auth.md)).
  This tutorial does not show that.

### See a roll-up that withholds a small group

Open **Wellbeing** (<http://localhost:5173/en-001/wellbeing>) and find
**Pulse survey**. The demo recorded eight responses. The page shows:

- **Average 3.9 · 8 responses** for the whole organization;
- **Hidden below 5 responses** for each department, `clinical` and
  `engineering`.

Each department has fewer than five responses, so both the score and the count
are withheld. A colleague cannot work back to one person's answer in a small
team. The rule is
[WPM-R28](../../spec/requirements.md#wpm-r28--wellbeing-pulse-anonymous); the
wider rule, that an unknown is never a zero and a roll-up names no one, is in
[AGENTS/privacy-and-data-rules.md](../../AGENTS/privacy-and-data-rules.md).

The other pages are one click away: press **Next** in the banner to walk the
tour.

## 5. Call the API with curl

Back in the first terminal. Sign-in is off, so no token is sent.

```sh
API=http://localhost:1241/api
curl -s $API/workers | jq length
curl -s $API/workers | jq '.[0] | {pid, display_name, department, job_title, status}'
```

The first answers `93` after the two loading steps. The second prints the
first worker, **Test Head 001**. Keep its identifier and read the record:

```sh
PID=$(curl -s $API/workers | jq -r '.[0].pid')
curl -s $API/workers/$PID | jq '{display_name, person_ref, organization_ref, salary_minor, salary_currency}'
```

`person_ref` is `person:` and a UUID, and `organization_ref` is
`organization:` and a UUID: WPM refers to a person and an employer, it does
not register them ([spec/scope.md](../../spec/scope.md)). `salary_minor` is
`6500000` with `GBP`: money is in minor units.

The same withheld roll-up, as data:

```sh
SURVEY=$(curl -s $API/pulse-surveys | jq -r '.[0].pid')
curl -s $API/pulse-surveys/$SURVEY/results | jq '{overall, departments}'
```

`overall` has `"count": 8` and `"suppressed": false`. Each department is
only `{"department": "…", "suppressed": true}`: no count and no mean are sent
at all, so the interface has nothing to leak.

Every response carries a request id and the rate-limit headers:

```sh
curl -si $API/workers | grep -i "x-request-id\|ratelimit"
```

The limit is 600 requests a minute for each caller address. Over it, the API
answers `429` with `"code":"too_many_requests"`; wait a minute and carry on
([WPM-R74](../../spec/production-readiness.md#wpm-r74--rate-limiting)).

The whole API is described at <http://localhost:1241/swagger-ui/>.

## 6. Read the audit trail

Reading the worker's salary in steps 4 and 5 was itself recorded:

```sh
curl -s $API/audits/$PID | jq '.[] | {action, actor, entity, chain_seq, created_at}'
```

You see `salary_read` entries, newest first. `actor` is `null` here only
because sign-in is off, so there is no caller to name. What an entry holds is
in [spec/audit.md](../../spec/audit.md).

Ask for everything held about that worker, then look again:

```sh
curl -s $API/workers/$PID/subject-access | jq 'keys'
curl -s $API/audits/$PID | jq '.[0] | {action, chain_seq}'
```

The newest entry is now `subject_access_exported`.

The trail is a hash chain. Check that it is intact:

```sh
curl -s $API/audits/verify | jq .
```

It answers `"ok": true`, the number of entries, the `head_hash`, and
`"first_break": null`. An operator records the head hash outside the database
with each backup
([backup and restore](../../spec/operations/backup-and-restore.md)).
What the chain does not yet detect is listed in
[the path to production](../../locales/en-001/path-to-production/index.md).

The most recent 100 entries across all records are at `$API/audits/recent`.

## 7. Stop and clean up

From the repository root:

```sh
podman compose down --rmi local
```

This removes the five containers, their network, and the three images built
in step 2. The demo database lives in memory (`tmpfs` in
[compose.yaml](../../compose.yaml)), so the fictitious data goes with it.
Leave out `--rmi local` to keep the images for a faster start next time.

## If you are changing the interface

The container holds a built copy, so an edit to the interface's source does
not show until the image is built again. To see edits at once, run the
interface from source against the same API. This needs Node.js 26 and pnpm.
Stop the container first, because both use port 5173:

```sh
podman compose stop ui
cd workforce-planning-management-ui-with-svelte
cp .env.example .env
pnpm install
WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL=http://localhost:1241 pnpm dev
```

The addresses in step 4 are the same. Stop it with Ctrl-C.

## If a port is taken

Put the API or the interface on another port with a second compose file, and
use those ports in every address above. The interface must be told its new
address in `ORIGIN`: without that, the sign-in form is refused with a `403`.

```yaml
# override.yaml
services:
  api:
    ports: !override
      - "127.0.0.1:21241:1241"
  ui:
    environment:
      ORIGIN: http://localhost:25173
    ports: !override
      - "127.0.0.1:25173:3000"
```

```sh
podman compose -f compose.yaml -f override.yaml up --build -d --wait
```

Give the same two `-f` options to `podman compose exec` and `podman
compose down`. The interface in the container needs nothing else: it reaches
the API inside the compose network, not through the host port. If you run the
interface with `pnpm dev` instead, set
`WORKFORCE_PLANNING_MANAGEMENT_API_URL`, `AUTH_API_URL` and
`WORKFORCE_PLANNING_MANAGEMENT_DEMO_API_URL` to the API's new address.

## What this tutorial did not check

- **The run on port 1241 was partial.** On the machine used, an unrelated
  local program was already sending requests to port 1241 and used up the rate
  limit. Step 2 was run on port 1241. Every step, 2 to 7, was then run on
  port 21241 with the override above; the commands were otherwise the ones
  printed here.
- **The clone from GitHub** was run (`--depth 1`), but the demo was started
  from a local clone of commit `d5ed6a66`, which may be newer than the
  default branch on GitHub.
- **A checkout that already has `target/`, and the health check.** The first
  run found two faults, both fixed the same day (WPM-T750): with
  docker-compose as Podman's compose provider the build did not skip the
  service's `target/` directory, and the API's health check named a command
  that is not on the container's `PATH`. After the fixes,
  `podman compose up --build -d --wait` was run once in a checkout with a
  built `target/`, on port 21241: it took a little over six minutes and all
  four containers reported healthy. Steps 3 to 7 were not run again after the
  fixes.
- **The interface in a container** (WPM-T715) was run once, on 2026-12-10, in
  a working copy that held uncommitted changes, not a fresh clone, and on
  ports 21241 and 25173 with the override above (plus other ports for the
  mail server). `podman compose up --build -d --wait` reported all five
  containers healthy. Step 3 gave the same two closing lines. In step 4 an
  automated Chromium signed in as `example@example.com`, reached the tour,
  and read the Workers page, **Test Head 001**, and the Wellbeing page with
  its two withheld departments, with no failed request. Step 7 left no
  container, network, or image of the demo behind. Steps 5 and 6 were not run
  again in that run, apart from the count of 93 workers. Ports 5173 and 1241
  themselves were not used, and
  [If you are changing the interface](#if-you-are-changing-the-interface) was
  not run beside the container: `pnpm dev` was run only in the first run,
  before the container existed, and `podman compose stop ui` was not run.
- **Saving through the interface** was refused when the container was first
  run (`403`, `origin_mismatch`: the interface's server added its own address
  as `Origin` to a write it passed on). That is fixed (WPM-T752), and on
  2026-12-11 `scripts/demo-smoke.py` passed against a third run of the
  demo, on ports 25173 and 21241: sign-in, a read, a save, the saved
  announcement read back, and a save marked as from another site refused. It
  saves one kind of record through the proxy with a script, not through a
  form in a browser.
- **The image for the interface** is 353 MB, was built for arm64 only, and
  was not scanned for known vulnerabilities. It is not yet built or published
  by the release workflow.
- **The browser steps** were driven by an automated Chromium, with
  screenshots read by the author of this page. No person clicked through, and
  no screen reader was used.
- **Sign-in, roles, and masking** are not shown: the demo has no identity
  service. See [spec/auth.md](../../spec/auth.md).
- **The demo mail server** was started but not used.
- Written by an AI assistant, and not yet followed by a newcomer.

## Where next

- [Evaluating WPM for a health or government body](evaluating-for-health-and-government.md):
  what it does and does not do, and where each assurance document is.
- [The family bridges tutorial](family-bridges.md): the bridges to the sibling
  apps, with `curl`.
- [INSTALL.md](../../INSTALL.md): build from source and run the tests.
- [The FAQ](../faq/index.md).
