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
