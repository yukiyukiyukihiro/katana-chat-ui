# KCU 0.7 への移行

KCU 0.7 は KUC 0.11 の型を使います。使用中の `katana-chat-ui` と egui、Floem、GPUI の各アダプターを 0.7 系に揃えてください。アプリが KUC の型を直接扱わなければ、KUC の依存宣言を追加する必要はありません。

## アプリと KCU で型を共有する場合

`ChatUiTree::tree()` が返す `UiTree` をアプリで受け取る場合、アプリ側の KUC も同時に更新します。KUC 0.10 と 0.11 の同名の型は Rust では別の型です。片方だけを更新すると型の不一致（E0308）が起きます。

```toml
[dependencies]
katana-chat-ui = "0.7"
katana-ui-core = { version = "0.11", default-features = false }
```

```rust
use katana_chat_ui::ChatUiTree;
use katana_ui_core::render_model::UiTree;

pub fn ui_tree(view: &ChatUiTree) -> &UiTree {
    view.tree()
}
```

`ChatUiRuntimeFrame` のヒット判定や入力欄の配置、`ChatUiActionMapper` が受け渡すホストアクションも対象です。[共有する型の一覧](migration-0.4.md)を参照し、`cargo tree -d` で複数版が出る場合は、型を受け渡す経路の KUC が揃っているか確認してください。

## 入力と ACP

入力欄は引き続き Enter で改行し、Mod+Enter で送信します。KUC 0.11 で追加された改行キーの選択肢を使うための設定変更は不要です。ACP は v1 が既定で、[v2 Preview](migration-0.4.md) は明示的に選択します。

Linux の egui ホストで X11 の候補窓が未確定文字を覆う現象は [#11](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/11) で追跡しています。
