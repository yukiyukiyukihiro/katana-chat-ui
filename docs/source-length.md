# 実装ファイルの200行上限

本番コード、テスト、検証・保守スクリプト、workflow、Justfileに同じ物理行数上限を適用する。閾値は200行で、指定値による緩和やファイル別の例外はない。

`just source-length-check` と `just source-length-inventory` は、Git 管理下の実装全域と未追跡の実装を検査する。commit hook、lint を経由する PR・リリース検査、専用 CI のすべてで全域を対象にする。どの段階でも 201 行以上のファイルが一つでもあれば失敗する。

`python3 -B scripts/maintenance/source_length.py --changed` は `origin/master` との共通祖先からの差分を調べる補助コマンド。比較元を取得できない場合は失敗する。

Rust は `kal.json` の入力範囲も照合する。Rust ファイルを新しい配置に追加するときは、KAL の対象に含める。共通の入力範囲と、規則ごとの入力指定の双方を検査する。KAL 0.7 の構文検査は `just ast-lint` で実行する。

言語と配置の片方だけでは対象を決めない。既知の実装形式に加え、shebang、拡張子のない実行設定、未知の非データ形式も対象にする。型定義やschemaも対象。文書、画像・フォント、lockfile、純粋なfixtureデータは実装と区別する。実装のsymlinkは拒否する。

`scripts.maintenance.test_source_length` が200/201行の境界、末尾改行なし、複数言語、型定義・schema、拡張子なし、未知言語、変更済みcommit・未コミット・未追跡、symlinkを検査する。検査対象を狭めて合格させない。

初回導入時の計測では 717 ファイル中 98 ファイルが上限を超えた。ファイル構成は分割で変わるため、合否は常に検査対象のソースから計測する。
