# KCU 0.4 への移行

## KUC を直接使うアプリ

KCU の 0.4 系は KUC 0.9 系の型を公開する。KUC 0.8 の型を直接使うアプリでは、KCU と KUC を同時に更新する。フレームワークのアダプターを併用する場合も KCU と同じ 0.4 系を選ぶ。

```toml
[dependencies]
katana-chat-ui = "0.4"
katana-ui-core = { version = "0.9", default-features = false }
```

```rust
use katana_chat_ui::ChatUiTree;
use katana_ui_core::render_model::UiTree;

pub fn ui_tree(view: &ChatUiTree) -> &UiTree {
    view.tree()
}
```

| KCU の境界 | 利用側で共有する KUC 型 |
| --- | --- |
| `ChatUiTree::tree()` と `ChatUiRuntimeFrame::tree` | `UiTree` |
| `ChatUiActionMapper::host_action` の戻り値、`from_host_action` の引数 | `UiHostActionSpec`、`UiHostActionPlan` |
| 描画結果の `node_hits`、`action_hits` | `UiTreeNodeHit`、`UiTreeHostActionHit` |
| 入力欄の `bounds`、`layout`、`text_surface` | `UiRect`、`TextSurfaceLayout`、`TextSurfaceFrameRecord` |

KUC 0.8 と 0.9 は同名の型でも Rust の型が異なる。依存の重複は `cargo tree -d` で調べられる。上記の型を直接参照しないアプリに KUC の直接依存を追加する必要はない。

## ACP v2 Preview を試す場合

既存の `AcpStdioTransport` と各ホストは ACP v1 を引き続き使う。新規のテキストセッションで [v2 Preview](https://agentclientprotocol.com/announcements/acp-v2-preview) を選ぶ場合は、クライアントで機能を有効にして `katana_acp_client::protocol::preview::StdioTransport::new` を呼ぶ。

```toml
[dependencies]
katana-acp-client = { version = "0.4", features = ["acp-v2-preview"] }
tokio = { version = "1", features = ["rt", "sync", "time", "process"] }
```

1. `AcpStdioTransportConfig` に信頼できるエージェントの実行ファイルと絶対パスの作業ディレクトリを設定する。Tokio のランタイムでコマンド送信用とイベント受信用の `mpsc` チャネルを用意し、接続処理とイベントの取り出しを並行して進める。
2. `StdioTransport::new(config)?.run(commands, events)` は [v2 で初期化](https://agentclientprotocol.com/protocol/v2/initialization)する。相手が別の版を選ぶとエラーで終了する。接続先の変更や v1 への切り替えは利用側で決める。自動で再送しない。
3. `Event::Opened` でセッション ID、初期設定、コマンドを取得する。それより先に届いた `Event::Update` もセッション ID ごとに保持する。更新は SDK がデコードした JSON として届く。
4. `Command::Prompt { text, receipt }` はメッセージの挿入時に ID を返す。処理状態は [セッションの更新](https://agentclientprotocol.com/protocol/v2/prompt-lifecycle)から読む。開始時にも `idle` が届くため、処理の開始や対象のメッセージを確認してから終了と判断する。表示にはセッション ID、対象の種類、メッセージ ID を使う。断片を連結し、同じ対象の全文が届いたら置き換える。
5. `Event::Permission` は対象と内容を確認し、提示された選択肢の ID で回答する。拒否の ID は拒否を意味する。選択範囲外、回答の破棄、要求の撤回では `cancelled` を返す。回答先の `closed()` が完了したらプロンプトを閉じる。
6. `Command::Cancel` は進行中の処理の停止を依頼する。受付を待つ必要はない。停止結果はセッションの更新で確認する。`Command::Close` または全送信元の破棄で接続終了を要求し、`run` の終了結果まで確認する。

この接続口で送信できるのはテキストのみ。既存ホストのモデル設定、画像・添付の送信、過去セッションの再開、再送制御、個々のベンダーの v2 対応は対象外。各ベンダーの既存の接続記録は [ACP 互換性の記録](acp-compatibility.md) を参照。
