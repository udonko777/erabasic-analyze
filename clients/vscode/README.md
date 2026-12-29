# erabasic-analyze

Emuera で動くスクリプト言語 erabasic（`.erb` / `.erh` / `.erd`）を VS Code で書くための拡張機能です。

> **開発初期段階です。** 機能や設定は予告なく変わることがあります。
> 不具合や要望は [Issues](https://github.com/udonko777/erabasic-analyze/issues) へお寄せください。

## 出来ること

- シンタックスハイライト
- 構文エラーの表示（言語サーバー `erabasic-ls` による）
- アウトライン表示
- 関数単位でのコードの折りたたみ
- `emuera.config`による挙動の変化の部分的な再現

以下の機能については今のところ、引用元の拡張機能の内容をそのまま利用しています

- 入力補完・ホバー・定義へ移動・ワークスペース内のシンボル検索
- スニペット

## スコープ外の機能

設計上の選択として、以下のような機能は意図的に省いています。

- プリプロセッサ(マクロ)の解決
  - これを正しく解決するためには、パフォーマンスの低下と内部構造の複雑さを受け入れる必要があったため。

## 対応環境

- Windows (x64)
- Linux (x64)

## 設定

設定については今後仕様が変わる可能性が大きいです。
現状はデフォルトでの使用を推奨します。

| 設定 | 既定値 | 内容 |
| --- | --- | --- |
| `erabasic.completionWorkspaceSymbols` | `false` | ワークスペース内のシンボルを入力補完の候補に含める |
| `erabasic.completionWorkspaceByMultiProcess` | `false` | （実験的）ワークスペース内の探索をマルチスレッドで行う |
| `erabasic.diagnostics.language` | `"auto"` | 診断メッセージの言語（`auto` / `en` / `ja` / `zh-cn`） |
| `erabasic.server.path` | `""` | 同梱のものではなく、指定した `erabasic-ls` を使う |
| `erabasic.trace.server` | `"off"` | 言語サーバーとの通信内容を出力パネルに表示する（不具合報告用） |

## 既知の制限

- 診断メッセージの簡体字中国語訳は、ネイティブスピーカーによる確認を受けていません。不自然な表現や誤りがあれば Issue で教えてください。

- 「大文字小文字を区別しない」など、Emuera のコンフィグによって変わる挙動は再現していません。
- 構文エラー以外の解析（未定義の変数・関数の検出など）はまだ行いません。

## 謝辞

- 補完・ホバーなどの機能とシンタックスハイライトは [sasami/vscode-erabasic](https://github.com/sasami/vscode-erabasic) やそのフォーク元など、複数の拡張を参照、またはそのまま使用しています。
- 字句解析・構文解析の挙動は [Emuera](https://evilmask.gitlab.io/emuera.em.doc/) のソースコードを参照しています。

## ライセンス

MIT または Apache-2.0。同梱している第三者のソフトウェアについては THIRD-PARTY-NOTICES.txt を参照してください。
