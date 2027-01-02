# KCU 0.8 への移行

KCU 0.8 は KUC 0.12 の型を使います。利用している `katana-chat-ui` と egui、Floem、GPUI の各アダプターを 0.8 系に揃えてください。KUC の型を直接扱わないアプリは、KUC の依存宣言を追加する必要はありません。

## アプリからテーマを渡す場合

KCU 0.7 が受け取る `ThemeSnapshot` は KUC 0.11 の型です。アプリだけを KUC 0.12 に更新すると、構造が同じでも Rust は別の型として扱い、`ChatUiRuntime::new` で E0308 が発生します。両方の依存を同時に更新してください。

```toml
[dependencies]
katana-chat-ui = "0.8"
katana-ui-core = { version = "0.12", default-features = false }
```

```rust
use katana_chat_ui::{ChatUiSurface, kuc::{ChatUiRuntime, ChatUiRuntimeError}};
use katana_ui_core::theme::ThemeSnapshot;

pub fn open(surface: &ChatUiSurface, dark: bool) -> Result<ChatUiRuntime, ChatUiRuntimeError> {
    let theme = if dark { ThemeSnapshot::dark() } else { ThemeSnapshot::light() };
    ChatUiRuntime::new(theme, surface)
}
```

同じ条件が描画ツリー、ヒット判定、入力欄の配置、ホストアクションにも適用されます。[共有する型の一覧](migration-0.4.md)を参照してください。`cargo tree -d` で複数の KUC が出る場合は、アプリと KCU が型を受け渡す経路で 0.12 系を使っているか確認してください。

ACP は引き続き v1 が既定で、v2 Preview は明示的に選択します。Linux の egui ホストで X11 の候補窓が未確定文字を覆う現象は [#11](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/11) で追跡しています。
