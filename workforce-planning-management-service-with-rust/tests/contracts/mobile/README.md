# What the mobile apps are told, and what they send

Each file is one message between the service and the two mobile apps (WPM-R280, WPM-D275). These suites read the same files:

- the service answers with them, and takes the one the apps send: `tests/enforcement/mobile_contract.rs`;
- the iPhone core decodes and builds them: `ContractTests.swift`;
- the Android core decodes and builds them: `ContractTest.kt`;
- the web interface shows the time-off answer: `tests/unit/time-off-contract.test.ts`;
- the OpenAPI document describes them: `the_mobile_apps_messages_are_documented` in `src/openapi.rs`.

| File | Message |
| --- | --- |
| `time-off.json` | `GET /api/me/time-off?year=2025`, with an allowance that is known, one that is not, and a sick-leave request with no reason |
| `leave-request.json` | the body of `POST /api/me/leave-requests` |
| `leave-requested.json` | its answer |
| `refused.json` | the answer to a request that ends before it starts, as RFC 9457 problem details |

A file changes only with a decision or a change to the specification. An app that is already on a phone reads the new answer with the old code, so a member
may be added and none may be removed or change its kind. The day of the answer (`as_of`) and the pids differ at every run: the service's test
checks them by themselves.
