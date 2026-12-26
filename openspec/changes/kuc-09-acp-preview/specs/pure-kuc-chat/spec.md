## ADDED Requirements

### Requirement: KUC 0.9 と公開型を一致させる

KCU SHALL ツリー、ホスト操作、描画結果、入力欄の型を KUC 0.9 の利用側と共有する。

#### Scenario: 利用側も KUC に直接依存する

- **WHEN** KCU 0.4 と KUC 0.9 を同じ利用側でコンパイルする
- **THEN** ツリー、操作、ヒット判定、入力欄の型を変換なしで受け渡せる
