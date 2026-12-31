# KCU 0.6 への移行

KCU 0.6 は KUC 0.10 の型を使う。KCU と併用する egui、Floem、GPUI のアダプターも 0.6 系にそろえる。アプリで KUC の型を直接扱わない場合、KUC を依存に追加する必要はない。

## KUC の型を共有する場合

たとえば `ChatUiTree::tree()` が返す `UiTree` を直接受け取るアプリでは、次のように両方を更新する。KUC 0.9 と 0.10 の同名の型を Rust は別の型として扱う。

```toml
[dependencies]
katana-chat-ui = "0.6"
katana-ui-core = { version = "0.10", default-features = false }
```

```rust
use katana_chat_ui::ChatUiTree;
use katana_ui_core::render_model::UiTree;

pub fn ui_tree(view: &ChatUiTree) -> &UiTree {
    view.tree()
}
```

ホストのアクションや入力欄のレイアウトを受け渡す場合も、[共有する型の一覧](migration-0.4.md)を参照し、`cargo tree -d` で KUC の重複を確認する。

## ACP とホスト

ACP は引き続き v1 が既定で、v2 Preview は明示的に選択する。Mac での Python 起動方法と失敗時の診断の変更は ACP のテストに限られる。[Floem の接続方法](migration-0.5.md)は 0.5 系と同じ。
