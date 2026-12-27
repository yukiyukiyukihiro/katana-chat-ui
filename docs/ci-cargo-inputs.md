# CI用のCargo依存

開発機は既存の共有キャッシュを直接使う。通常のMac計測は対象コミットのルートのCargo.lockとRustツールチェーンに対応する圧縮crateとインデックスをActionsのキャッシュから復元する。見つからなければCargoが取得する。計測済みのtarget、実行ファイル、カバレッジは再利用しない。

## リポジトリ間での共有

GitHub Actionsの **Shared Cargo inputs** が、masterへの関連変更の取り込み時と手動実行時にデータ用Dockerイメージを作る。依存先だけが更新された場合もmasterで手動実行できる。検査の比較用にPRでも関連変更のReady時に実行する。PRから他のリポジトリへ配布しない。

1. KCUと対象の公開9リポジトリで、Git管理下のCargo.lockを列挙する。通常のプロジェクトはOSを指定せず `cargo fetch --locked` で取得する。vendorとマニフェストのない履歴fixtureはlockに基づいて不足する圧縮crateも取得する。
2. SHA-256を照合したcrates.ioの圧縮ファイル、公開インデックス、許可した公開Git依存の固定コミットを格納する。配布対象のデータで通常の全マニフェストをオフライン検証する。アプリの作業ツリー、Cargoの認証情報、展開済みのregistryソース、ビルド出力は入れない。
3. Linux、macOS、Windowsで同一のアーカイブを取得し、KCUの7構成でオフライン検査する。各ジョブの概要に転送・照合と展開・オフライン取得・空の状態からの取得・再取得の秒数が出る。これは依存の検査で、OSごとのビルドや画像の検査は別途行う。

信頼するmasterの成功した実行から、`katana-cargo-inputs-<commit>` の成果物を取得する。保存は14日間。実行の概要にある **sha256** と対象のlockが一致するものを選ぶ。配布先にDockerがある場合は `docker load -i cargo-inputs.tar` で読み込める。イメージの `/cargo-seed` はデータ専用で実行コマンドはない。

Dockerのないランナーでは、同じKCUコミットのツールを使う。次の例はKCUのチェックアウトで実行し、利用先を別のチェックアウトとして指定する。Python 3.11以上を使う。

```sh
python3 -B -m scripts.verification.restore_inputs cargo-inputs.tar "$EXPECTED_SHA256" "$PROJECT" "$RUNNER_TEMP/cargo-fresh"
CARGO_HOME="$RUNNER_TEMP/cargo-fresh" cargo fetch --locked --offline --manifest-path "$PROJECT/Cargo.toml"
```

復元は新しいディレクトリに限定する。署名済みのビルドや検査結果の代用にはしない。取得できない場合は既存のCargo環境で通常のロック付き取得を行う。内容が一致しない場合はその配布物を使用せず原因を確認する。
