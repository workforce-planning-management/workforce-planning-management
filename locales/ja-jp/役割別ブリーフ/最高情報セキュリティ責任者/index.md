# 最高情報セキュリティ責任者向け

**視点:** どう守られているか、攻撃や悪用があればどうやって気づくか、そして誰も試していないことは何か。

## 得られるもの

| 関心事 | 提供されるもの | 参照 |
| --- | --- | --- |
| 脅威 | 脅威モデル: 資産、アクター、信頼境界、実装済みの統制、そして**評価していない**こと | [governance/threat-model.md](../../../../spec/governance/threat-model.md) |
| 認証 | サインインは既定で有効。オフの場合や、トークン鍵の供給元がない場合、本番は起動を拒否する。企業ディレクトリによるサインイン(OIDC) | [production-readiness.md](../../../../spec/production-readiness.md)、[operations/entra-sign-in.md](../../../../spec/operations/entra-sign-in.md) |
| 認可 | ポリシーは操作だけで判断し、分類済みの表がすべての読み取りルートで知る必要性を判断する。未分類のルートがあればソーススキャンのテストが失敗する | [auth.md](../../../../spec/auth.md) |
| 監査 | 検証用エンドポイント付きの、追記専用でハッシュ連鎖した証跡。記録に理由の文章や値は含まれない | [audit.md](../../../../spec/audit.md) |
| 通信とブラウザー | すべての API 応答にセキュリティヘッダー、未設定なら起動に失敗する明示的な CORS 許可リスト、`/api` への `no-store` | [production-readiness.md](../../../../spec/production-readiness.md) の WPM-R73 |
| 悪用 | 呼び出し元ごとのレート制限。消去、インポート、エクスポート、トークンのルートはより厳しい | WPM-R74、同じファイル |
| 安全でない設定 | 別ホストへの平文のデータベース接続や平文の Redis、CORS オリジンの欠落があれば、起動を拒否する | [operations/deployment.md](../../../../spec/operations/deployment.md) |
| 保存時のデータ | 暗号化バックアップ。共有キャッシュは個人に関わらない参照だけを保持し、失敗時に開放(フェイルオープン)する | [operations/backup-and-restore.md](../../../../spec/operations/backup-and-restore.md) |
| サプライチェーン | `cargo deny` によるライセンスと禁止事項の検査、バージョンを固定した共有クレート、リリース時のソフトウェア部品表 | [production-readiness.md](../../../../spec/production-readiness.md) |
| インシデント | 最初の対応をまとめた運用手順書。連絡先と通知義務は導入者が追加する | [operations/runbook.md](../../../../spec/operations/runbook.md) |
| 自己評価 | 統制のチェックリスト: 充足、一部充足、未充足、導入者が回答 | [governance/assessment-checklist.md](../../../../spec/governance/assessment-checklist.md) |

## 記録されている既知のギャップ

- 独立したペネトレーションテストは行われていません。テストは作成者が書いたものです。
- レート制限はインスタンス単位です。
- トークンの失効は、お使いの ID プロバイダーの管轄です。
- マネージド Redis(クラスター、センチネル、アクセス制御ユーザー)は試していません。

## 人にしかできないこと

独立したペネトレーションテストの依頼、お使いの環境に合わせた脅威モデルの見直し、お使いのプラットフォームでの復元訓練の実施、ホスティングプラットフォームでのブランチ保護の設定。[準備状況の評価](../../../../spec/readiness-assessment.md)をご覧ください。高い保証が求められる導入に対する結論は**準備未了**です。

<Footer>

> この翻訳は AI が作成したもので、ネイティブスピーカーによる確認は受けていません。英語版(`locales/en-001/for/`)と異なる場合は、英語版が優先されます。
