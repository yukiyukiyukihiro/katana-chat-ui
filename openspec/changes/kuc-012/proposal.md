# KUC 0.12 の型を利用側と共有する

KCU 0.7.1 と KUC 0.12.0 を併用すると、アプリのテーマを `ChatUiRuntime::new` に渡す箇所で E0308 が発生する。[#81](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/81) で公開型を KUC 0.12 に揃え、KCU 0.8.0 として配布する。
