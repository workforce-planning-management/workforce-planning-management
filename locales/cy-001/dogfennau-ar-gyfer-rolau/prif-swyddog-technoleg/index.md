# Ar gyfer y Prif Swyddog Technoleg

**Safbwynt:** a yw wedi'i adeiladu'n dda, a all fy nhîm ei newid yn ddiogel, a sut ydw i'n gwybod?

## Beth gewch chi

| Pryder | Beth sy'n bodoli | Darllenwch |
| --- | --- | --- |
| Pentwr | Rust gyda Axum (Axa ) a PostgreSQL 18 ar gyfer yr API; SvelteKit 2 gyda Svelte 5 a TypeScript ar gyfer y cleient | [architecture.md](../../../../spec/architecture.md) |
| Rheol dylunio | Craidd pur: mae rheolau'n rhydd o gronfa ddata a chlociau, wedi'u profi'n drylwyr, ac yna'n cael eu cysylltu â rheolyddion | [AGENTS/backend-rust.md](../../../../AGENTS/backend-rust.md) |
| Manyleb yn gyntaf | Mae newid yn ofyniad, penderfyniad, tasg, cod a phrofion gyda'i gilydd; mae pob cofnod tasg yn dweud beth **na** chafodd ei wirio | [AGENTS/spec-driven-delivery.md](../../../../AGENTS/spec-driven-delivery.md) |
| Profion | Profion uned ar y rheolau, profion ceisiadau â chronfa ddata, deuaidd gorfodi a redir gyda mewngofnodi ymlaen, profion uned a phorwr y pen blaen. Gwiriadau treiglo: torri'r cod yn fwriadol a chadarnhau bod prawf yn methu | [testing.md](../../../../spec/testing.md) |
| Cyfrifiadau | Wedi'u cynhyrchu o'r ffeiliau, byth wedi'u copïo â llaw | [implementation-status.md](../../../../spec/implementation-status.md) |
| Cadwyn gyflenwi | `cargo deny` ar gyfer trwyddedau a gwaharddiadau, crates a rennir wedi'u pinio i fersiwn, bil defnyddiau meddalwedd wrth ryddhau | [production-readiness.md](../../../../spec/production-readiness.md) |
| Contract API | OpenAPI, a phrawf sy'n methu os nad oes dogfen ar gyfer llwybr cofrestredig | [workforce-planning-management-service-with-rust/AGENTS.md](../../../../workforce-planning-management-service-with-rust/AGENTS.md) |
| Rheoli mynediad | Mae'r polisi'n penderfynu yn ôl gweithred yn unig; mae trinwyr a thabl llwybrau wedi'i ddosbarthu yn penderfynu'r angen i wybod, ac mae sgan o'r ffynhonnell yn methu ar lwybr darllen heb ei ddosbarthu | [auth.md](../../../../spec/auth.md) |
| Perfformiad | Mae [BENCHMARKS.md](../../../../BENCHMARKS.md) yn cofnodi'r hyn a fesurwyd; crëwyd fframwaith profi llwyth dosbarthedig | [readiness-assessment.md](../../../../spec/readiness-assessment.md) |

## Sut i gyfrannu

Darllenwch [AGENTS.md](../../../../AGENTS.md) yn gyntaf: pum rheol, yna map yn ôl tasg.

<Footer>

> Ysgrifennwyd y cyfieithiad hwn gan AI ac nid yw siaradwr brodorol wedi'i adolygu. Os yw'n wahanol i'r fersiwn Saesneg (`locales/en-001/for/`), y fersiwn Saesneg sy'n gywir.
