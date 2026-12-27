# KCU 0.4.0

- [x] KUC 0.8 と 0.9 を混ぜた場合の型不一致を再現し、公開型を棚卸し。
- [x] 公式 SDK 5.10.0 の配布物とサンプルを照合し、試作で v2 の受付、更新、承認の取り消し、終了を検証。
- [x] 7 構成を正規レジストリへ揃え、利用側の型整合と v1・v2 を最終候補で確認。
- [x] 全量検査で行カバレッジ 100%、未到達 0、画像・入力の既存基準を満たす。
- [x] 最終 HEAD のレビュー 2 回、指摘対応、Mac UI 証跡と Actions の判定を確認して統合。
- [x] GitHub Actions 公開後に 5 パッケージ、独立利用側、専用環境での 3 ホストと対話 Storybook、実 IME の結果を照合。
- [x] 関連 Issue へ証跡と未解決範囲を記録し、検証出力と作業ブランチを整理。

## #59 全域の実装規約と依存更新
- [x] 公開された KAL 0.7.0 の checksum と規則を確認し、変更前の全域検査を基に設計を見直す。
- [x] 200 行上限を全言語に適用し、未変更の違反・新規 Rust 配置・規則ごとの検査対象漏れを拒否する。
- [x] 直接依存、推移的依存、7 つのロックファイル、GitHub Actions の参照と入力を検査する。
- [x] 既存テストの接続、分割した各ツールの実行、全構成での Clippy と KAL を最終ソースで再確認する。

## 公開後の確認

- [PR #63](https://github.com/yukiyukiyukihiro/katana-chat-ui/pull/63) の最終候補 `d010fc2` と [v0.4.0](https://github.com/yukiyukiyukihiro/katana-chat-ui/releases/tag/v0.4.0) の `af529bf` は同一ツリー。12,748 行すべてに到達し、Linux の画像 15 件と Mac の画像 5 件が一致した。[全域検査の結果](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/59#issuecomment-8111523438)
- [5 パッケージと利用側の検証](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/51#issuecomment-8112965944)では、タグの KUC 0.9.0 と新規解決の 0.9.1 について型、3 ホスト、対話 Storybook を確認した。#64 は公開後の開発用ロックファイルの同期を扱う。
- [ACP v2 Preview](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/55#issuecomment-8112559931) は公式 SDK のサンプルと 2 往復を 5 回確認した。既定の接続は v1。個別ベンダーの v2 対応は未検証。
- [実 IBus / Mozc](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/54#issuecomment-8112898895) では 2 構成、3 ホスト、観測の有無で計 12 件を実行した。各回の確定は 1 回、誤送信は 0 回。取消後も下書きが残った。
- #11 の候補窓の重なりと #28 の初回 Ctrl 通知は上流の互換版で再検証する。#53 の過去の全面黒画像と #54 の旧版起動失敗は原因未確定のまま追跡する。
- 公開版の検証用ボリューム 2 個と統合済みのローカルブランチ 3 本を削除した。検証記録は保持し、#64 で引き続き使うビルド出力は最終利用後の回収対象とした。
