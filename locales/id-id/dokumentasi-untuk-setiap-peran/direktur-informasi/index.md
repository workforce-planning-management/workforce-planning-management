# Untuk Direktur Informasi (CIO)

**Perspektif:** bagaimana ini cocok dengan lingkungan kami, siapa yang dapat masuk, di mana data berada, dan bagaimana kami menjalankan serta memulihkannya?

## Apa yang Anda dapatkan

| Perhatian | Yang ada | Baca |
| --- | --- | --- |
| Bentuk | API JSON dan klien peramban terpisah; PostgreSQL menyimpan data | [architecture.md](../../../../spec/architecture.md) |
| Identitas | WPM tidak menyimpan identitas. Orang, pekerja, dan organisasi adalah rujukan ke layanan lain, diselesaikan hanya berdasarkan nama dan di-cache | [integrations.md](../../../../spec/integrations.md), [scope.md](../../../../spec/scope.md) |
| Masuk akun | Aktif secara bawaan. Masuk lewat direktori perusahaan (OIDC, kompatibel Entra, langsung atau lewat Keycloak); peran dan atribut menentukan akses | [operations/entra-sign-in.md](../../../../spec/operations/entra-sign-in.md), [auth.md](../../../../spec/auth.md) |
| Penerapan | Build kontainer dan berkas compose untuk demonstrasi; untuk produksi, proksi yang mengakhiri TLS, pengaturan wajib, dan pemeriksaan saat mulai yang menolak penyiapan tak aman | [operations/deployment.md](../../../../spec/operations/deployment.md) |
| Cache bersama | Redis opsional hanya untuk pencarian non-personal; setiap panggilan gagal secara terbuka | `REDIS_URL` di panduan penerapan (WPM-D78) |
| Cadangan dan pemulihan | Cadangan terenkripsi, skrip pemulihan, dan latihan pemulihan yang dijalankan CI | [operations/backup-and-restore.md](../../../../spec/operations/backup-and-restore.md) |
| Peningkatan versi | Migrasi dan panduan peningkatan | [operations/upgrade-and-migration.md](../../../../spec/operations/upgrade-and-migration.md) |
| Saat ada yang salah | Buku panduan operasi berisi tindakan pertama | [operations/runbook.md](../../../../spec/operations/runbook.md) |
| Pergerakan data | Dokumen alur data | [governance/data-flow.md](../../../../spec/governance/data-flow.md) |

## Hal yang perlu diketahui sebelum merencanakan

- Antarmuka pengguna **tidak dikontainerkan**; Anda memilih adaptor untuk platform Anda.
- Batas laju berlaku per instans. Penyimpanan bersama Anda yang menyediakan.
- Aplikasi memakai peran basis data yang disebut `DATABASE_URL`; perangkat peran dengan hak minimal belum disediakan.
- Pencabutan token dan usia maksimum token adalah urusan penyedia identitas Anda.
- Redis terkelola (klaster, sentinel, pengguna kendali akses) belum dicoba.
- Tidak ada pengukuran beban, dan beberapa tampilan membaca satu organisasi ke memori.
- Build citra dan berkas compose telah ditulis tetapi sebaiknya dicoba lebih dulu di lingkungan Anda.

<Footer>

> Terjemahan ini ditulis oleh AI dan belum ditinjau oleh penutur asli. Jika berbeda dari versi bahasa Inggris (`locales/en-001/for/`), versi bahasa Inggris yang berlaku.
