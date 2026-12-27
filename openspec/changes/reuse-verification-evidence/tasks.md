- [x] #48 の未割り当てを実行中の失敗や手動取消と区別し、実行機の割り当て回数を比較。
- [x] Mac の保存物と対象 PR を照合し、欠落、変更、別環境、失敗時に再利用しないことを検査。
- [x] OS ごとの引き継ぎ元を照合し、時刻や実行機が一致しない成功、別ソースや別実行の成果物を拒否する回帰検査を実施。
- [x] 最終コミットで全量検査とレビュー 2 回を完了し、[Actions の結果と部分再実行を #48 に記録](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/48#issuecomment-7924502861)。

[実際の PR での照合結果](https://github.com/yukiyukiyukihiro/katana-chat-ui/issues/52#issuecomment-8111507167)では、対象が一致した Mac UI 検査の記録を再利用できた。撮影ツールのロックファイル変更時には Mac で再検査した。
