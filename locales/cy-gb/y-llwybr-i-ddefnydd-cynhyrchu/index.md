# Y llwybr i ddefnydd cynhyrchu

Meddalwedd arddangos yw WPM. Mae'r dudalen hon yn dweud beth fyddai defnydd cynhyrchu yn ei olygu iddo, ac yn rhestru'r hyn sy'n sefyll rhwng WPM a'r defnydd hwnnw. Mae amcangyfrif o ba mor barod yw pob eitem, o 0 i 100 y cant.

## Beth yw defnydd cynhyrchu

Defnydd cynhyrchu yw pan fo sefydliad yn dibynnu ar WPM ar gyfer gwaith go iawn:

- cofnodion pobl go iawn yw'r cofnodion: cyflogeion, ymgeiswyr a'u cysylltiadau mewn argyfwng;
- mae'r cyflog a gyfrifir gan WPM yn cael ei dalu, ac mae cyfraith y man gwaith yn berthnasol iddo;
- mae pobl yn mewngofnodi bob dydd, ac mae peth o'r hyn y maent yn ei ddarllen yn sensitif, fel absenoldeb salwch;
- mae'r sefydliad yn atebol i reoleiddiwr, i archwilydd ac i'r bobl yn y cofnodion am y ffordd y caiff ei redeg.

Mae'r dudalen hon yn mesur WPM yn erbyn yr achos anoddaf yr aseswyd ef ar ei gyfer: sefydliad meddygol neu lywodraethol mawr ([yr asesiad parodrwydd](../../../spec/readiness-assessment.md), Saesneg). Efallai y bydd sefydliad llai angen llai o rai eitemau, ond mae angen yr un mathau o dystiolaeth arno.

Mae defnydd cynhyrchu angen tri math o dystiolaeth, a dim ond y cyntaf y gall meddalwedd ei roi:

1. **Meddalwedd** sy'n gwneud y gwaith yn ddiogel, gyda phrofion sy'n dangos hynny.
2. **Defnyddiwr** sy'n ei letya a'i redeg: copïau wrth gefn, monitro, cymorth ac ymateb i ddigwyddiadau.
3. **Pobl heblaw'r awdur** sydd wedi'i wirio: profwr treiddio, archwilydd hygyrchedd, cyfieithwyr a swyddog diogelu data'r defnyddiwr.

## Sut i ddarllen yr amcangyfrifon

- Barn yr awdur ar 2026-11-13 yw amcangyfrif, o'r fanyleb a'r profion. Nid mesuriad mohono ac nid ardystiad.
- Mae 0 y cant yn golygu nad oes dim yn bodoli eto. Mae 100 y cant yn golygu wedi'i adeiladu, wedi'i brofi ac wedi'i wirio gan rywun annibynnol ar ddefnydd go iawn. Nid oes yr un eitem ar 100 y cant.
- Mae pob eitem yn dweud ar beth y mae ei hamcangyfrif yn seiliedig a beth sy'n weddill.
- Ni chymerir cyfartaledd o'r amcangyfrifon. Mae un eitem ag amcangyfrif isel yn ddigon i gadw WPM allan o ddefnydd cynhyrchu.

## Y feddalwedd

- **75%** **Mewngofnodi a mynediad yn ôl yr angen i wybod.** Mae mewngofnodi ymlaen yn ddiofyn, ac mae'r gwasanaeth yn gwrthod cychwyn mewn cynhyrchu hebddo (WPM-R72). Dim ond pobl sydd angen gwybod sy'n cael darllen (WPM-T188), ac mae gan docyn oed uchaf (WPM-T200). Yn seiliedig ar: y profion gorfodi sy'n rhedeg yn CI. Yn weddill: nid oes rhestr dirymu tocynnau, ac nid oes prawf treiddio annibynnol wedi'i gynnal.
- **70%** **Llwybr archwilio cyflawn heb ei newid.** Mae'r llwybr archwilio yn ychwanegu'n unig ac wedi'i gadwyno â stwnsh, a gellir ei allforio i system fonitro (WPM-T189, WPM-T197). Yn seiliedig ar: profion a dorrwyd yn fwriadol i brofi eu bod yn methu. Yn weddill: ni chanfyddir cynffon gadwyn wedi'i thorri, a gall perchennog y gronfa ddata ddiffodd y sbardunau o hyd.
- **70%** **Diogelu data drwy ddyluniad.** Caiff pobl eu hadnabod drwy gyfeirnodau, nid oes colofnau demograffig, ac mae mynediad gwrthrych, dileu a chadw ar gyfer pob math o gofnod. Yn seiliedig ar: y profion, ac adran 1 yr asesiad parodrwydd. Yn weddill: asesiad a sail gyfreithiol y defnyddiwr ei hun (isod).
- **75%** **Cysylltiadau a chopïau wrth gefn wedi'u hamgryptio.** Mewn cynhyrchu mae'r gwasanaeth yn gwrthod cysylltiad cronfa ddata heb ei amgryptio ac yn dod â chais sy'n hongian i ben (WPM-T191), ac mae copïau wrth gefn wedi'u hamgryptio (WPM-T192). Yn seiliedig ar: profion y ddau. Yn weddill: y defnyddiwr sy'n rheoli allweddi a thystysgrifau.
- **10%** **Cyfrifiadau statudol.** Enghreifftiau yw'r cyfrifiadau statudol, a bonyn yw treth cyflogres ([y sefyllfa reoleiddiol](../../../spec/regulatory.md), Saesneg). Yn seiliedig ar: y fanyleb, sy'n dweud hynny. Yn weddill: rheolau pob man gwaith, wedi'u hysgrifennu a'u gwirio gan berson cymwys. Peidiwch â thalu neb o WPM.
- **50%** **Graddfa.** Ar un gliniadur (16 craidd, Postgres lleol, 20 cysylltiad cronfa ddata, mewngofnodi a therfynau cyfradd i ffwrdd), cyrhaeddodd 24 golwg a fesurwyd y bar p95 o 2 eiliad ar 200,000 o weithwyr heb unrhyw geisiadau a fethodd (WPM-T239, WPM-T240, WPM-T243), ac ar 2026-12-30 rhedodd y golygon rhagolwg a chost cynllunio ar 200,000 o weithwyr (20 adran, 8 a 32 cysylltiad cydamserol, 10 eiliad yr un) â grwpiau SQL pwysol ar 30.0–34.6 MiB o gof preswyl uchaf a 338–1,021 ms p95 heb wallau (WPM-T672). Yn seiliedig ar: y rhediadau a fesurwyd yn [BENCHMARKS.md](../../../BENCHMARKS.md) (Saesneg). Yn weddill: nid oes dim wedi'i fesur ar galedwedd defnyddiwr, gyda mewngofnodi neu derfynau cyfradd ymlaen, nac ar draws sawl achos o'r gwasanaeth.
- **65%** **Cadwyn gyflenwi.** Mae pob gweithred CI wedi'i phinio i ymrwymiad ac mae'r hanes yn cael ei sganio am gyfrinachau. Mae delwedd y cynhwysydd wedi'i llofnodi ac yn cario ei tharddiad, a rhedwyd hyn ar gyfer rhyddhad v0.1.2 (WPM-T194, WPM-T195). Yn seiliedig ar: y rhediad rhyddhau hwnnw. Yn weddill: mae pecyn y ddelwedd yn breifat, felly ni all neb y tu allan i'r prosiect ei wirio eto.
- **60%** **Monitro.** Mae gan bob ymateb ddynodwr cais, ac nid oes llinyn ymholiad na dynodwr personol mewn llinellau log (WPM-T197). Yn seiliedig ar: profion log y ceisiadau. Yn weddill: y defnyddiwr biau dangosfyrddau a rhybuddion, ac mae terfynau cyfradd yn berthnasol i un enghraifft yn unig (WPM-T198).
- **60%** **Copïau wrth gefn ac adfer.** Copïau wrth gefn wedi'u hamgryptio, ymarfer adfer sy'n rhedeg yn CI, a llawlyfr rhedeg. Yn seiliedig ar: yr ymarfer. Yn weddill: ymarfer adfer ar blatfform y defnyddiwr ei hun o fewn y 90 diwrnod calendr diwethaf (porth WPM-G4).
- **40%** **Gwiriadau hygyrchedd.** Mae gwiriadau awtomatig yn erbyn WCAG 2.2 AA yn rhedeg ar y rhaglen ac ar y wefan hon, mewn themâu golau a thywyll. Yn seiliedig ar: y profion Playwright ac axe. Yn weddill: yr archwiliad annibynnol (isod); nid oes darllenydd sgrin wedi'i ddefnyddio.
- **20%** **Cyfieithiadau.** Mae gan y rhaglen 25 locale ac mae gan y dogfennau rôl 21. Yn seiliedig ar: mae'r testun yn bodoli. Yn weddill: deallusrwydd artiffisial a ysgrifennodd y cyfieithiadau, ac nid oes neb wedi'u hadolygu'n broffesiynol (WPM-T155).

## Gwiriadau gan bobl heblaw'r awdur

- **0%** **Prawf treiddio annibynnol.** Nid oes prawf treiddio o enghraifft wedi'i defnyddio wedi'i gynnal (WPM-T201). Yn seiliedig ar: mae'r dasg ar agor. Yn weddill: y prawf, a thrwsio'r hyn y mae'n ei ganfod.
- **0%** **Archwiliad hygyrchedd annibynnol.** Nid oes archwiliad yn erbyn WCAG 2.2 AA gyda phobl sy'n defnyddio technoleg gynorthwyol wedi'i wneud (WPM-T202). Yn seiliedig ar: mae'r dasg ar agor. Yn weddill: yr archwiliad, a thrwsio'r hyn y mae'n ei ganfod.
- **25%** **Model bygythiadau.** Mae model bygythiadau cychwynnol yn bodoli ([threat-model.md](../../../spec/governance/threat-model.md), Saesneg), wedi'i ysgrifennu gan yr awdur. Yn seiliedig ar: y ddogfen. Yn weddill: tîm annibynnol yn ei ail-wneud ar gyfer defnydd go iawn.

## Rhan y defnyddiwr

- **20%** **Asesiad o'r effaith ar ddiogelu data.** Mae pecyn i'w addasu yn bodoli: asesiad effaith, llif data, cofnod prosesu ac amserlen gadw ([spec/governance](../../../spec/governance/dpia.md), Saesneg). Yn seiliedig ar: y pecyn. Yn weddill: nid oes defnyddiwr, felly nid oes swyddog diogelu data wedi cymeradwyo asesiad, sail gyfreithiol, amserlen gadw na chytundeb prosesydd (porth WPM-G5).
- **15%** **Asesiadau o'r effaith ar gydraddoldeb.** Mae templed a chofrestr yn bodoli ([equality-impact](../../../spec/equality-impact/template.md), Saesneg). Yn seiliedig ar: y templed. Yn weddill: y defnyddiwr yn ysgrifennu ac yn cymeradwyo asesiad ar gyfer ei ddefnydd ei hun.
- **40%** **Lletya a rhedeg.** Mae ffurfweddiad cynhyrchu, delwedd cynhwysydd, a dogfennau ar gyfer defnyddio ac uwchraddio yn bodoli. Yn seiliedig ar: y dogfennau hynny a'r ymarfer adfer. Yn weddill: nid oes dim wedi'i redeg ar westeiwr caled, ac mae'n rhaid i ddefnyddiwr redeg y gwasanaeth.
- **10%** **Cymorth.** Mae traciwr problemau a pholisi diogelwch ([SECURITY.md](../../../SECURITY.md), Saesneg). Yn seiliedig ar: y ddau hynny. Yn weddill: nid oes contract cymorth, lefel gwasanaeth, rota ar alwad na sefydliad y tu ôl i WPM.

## Yr hyn nad yw'r dudalen hon yn ei honni

Nid yw'r dudalen yn cofnodi unrhyw benderfyniad i fynd yn fyw. Y defnyddiwr biau'r penderfyniad hwnnw, ac fe'i gwneir y tu allan i WPM. Dim ond yr eitemau a restrir y mae'r amcangyfrifon yn eu cwmpasu, ac mae rhestr yr asesiad parodrwydd ei hun o'r hyn na wiriodd yn berthnasol yma hefyd. Lle cysylltir system glinigol, y defnyddiwr sy'n penderfynu ar adolygiad diogelwch clinigol.
