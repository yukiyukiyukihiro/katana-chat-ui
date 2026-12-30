# KCU 0.5 への移行

## Floem アプリ

`FloemChatView::mount` に渡す `RwSignal` と戻り値の `View` は Floem 0.3 の型になった。アプリとアダプターを同時に更新し、Rust 1.96 以上でビルドする。0.2 のシグナルと 0.3 のビューは混ぜられない。

```toml
[dependencies]
katana-chat-ui = "0.5"
katana-chat-ui-floem = "0.5"
floem = { version = "0.3", default-features = false, features = ["editor", "vello"] }
```

初期化には `Application::open_window` を使い、ウィンドウのフォーカスと入力欄のフォーカスを区別する。組み込み例は [Floem ホスト](../tools/manual-host-floem/src/main.rs) を参照。

Linux と対象の BSD では、egui と Floem を同じアプリに組み込めるよう、Floem アダプターも Fontconfig を動的に読み込む。実行環境には Fontconfig の共有ライブラリが必要になる。

貼り付けは V の押下時に通知された Control または Meta で判定する。直前のキーだけから Control を推定しない。アプリ側が同じ入力を二重に処理すると、貼り付けた文字列が重複する。

## 共通の API

KUC の型を使う場合は、KCU 0.5.0 では KUC 0.9.2、KCU 0.5.1 では KUC 0.9.3 を下限として同じ 0.9 系にそろえる。egui と GPUI だけを使うアプリには Floem の追加は不要。提供元の選択や認証の責務は変わらない。ACP は既存の v1 接続と[明示的に選択する v2 Preview](migration-0.4.md) を維持する。
