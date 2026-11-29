# erabasic-analyze

スクリプト言語 erabasic（`.erb` / `.erh`）のVSCode 向けの言語サーバー(未完成)

**開発初期段階です**。API・構成は予告なく変わります。

## LLMの利用について

コードの大部分にLLMの出力を含みますが、内容は可能な限り人力で確認しています。
ただしコード内の英語コメントは大半が純粋なLLMの出力のままなので、表現の自然さを保証できません。
不自然な英語や誤りに気づいたら、Issue を立ててもらえると嬉しいです。

## 現状

- 字句解析・構文解析（lelwel ベースの CST）はほぼ動作しています
  実在のコーパス約 2,700 ファイルのうち、診断が出るのは 45 ファイル程度
  "大文字小文字を無視する" 等、設定によって変化する挙動は再現していません
- 型付き AST（`crates/ast`）は形だけ存在しています

## ロードマップ

### MVP：パースエラーを VSCode に表示する

まず、**エディタ上で実際に動く言語サーバー**を最短で作ります

- ユーザーが開いたファイルの全文を、変更のたびに受け取って再パース
- 構文エラーを診断として表示

### MVP 以降

LSP で必要になった機能を起点に、AST と意味解析を拡充していきます
まだ何も決まっていませんが、フォーマッタ等、需要があれば。

## 構成

| パス | 内容 |
| --- | --- |
| `crates/lelwel-erabasic-ym` | 字句解析器・構文解析器（CST） |
| `crates/ast` | CST 上の型付き AST |
| `crates/encoding-resolve` | 文字コード判定（UTF-8 / Shift_JIS / UTF-16）とデコード |
| `crates/erabasic-analyze` | 各 crate を束ねるアプリケーション向けの入口 |
| `crates/ide` | 言語サーバー（`erabasic-ls`、tower-lsp-server ベース） |
| `crates/dump` | CST / AST を表示する開発用 CLI |
| `crates/fixture-tests` | fixture に対する CST / AST のスナップショットテスト |
| `xtask` | コーパステストなどの開発タスク |
| `clients/vscode` | VSCode 拡張（`erabasic-ls` を起動する LSP クライアント） |
| `doc` | 設計メモ・言語仕様の資料 (非公開) |

## 開発

```sh
cargo xtask corpus --stage parse      # コーパステスト（結果は target/corpus/ に出力）
cargo dump <file> --hide-skip         # CST を表示（--tree ast で AST を表示）
cargo insta test -p fixture-tests     # スナップショットテスト
```

### VSCode 拡張

Node.js 側のコードは `clients/` 以下に pnpm workspace として置いています ( Node.js >= 22.18 )

```sh
cd clients
pnpm install
pnpm build    # clients/vscode/dist/extension.cjs を生成
pnpm check
```

リポジトリのルートを VSCode で開き、実行とデバッグから「Run VSCode Extension」を起動 (F5)すると
サーバー本体と VSCode 拡張のビルドを済ませたうえで、`example/` を開いた Extension Development Host が立ち上がります。

この方法で起動した場合、言語サーバーのバイナリにはリポジトリの `target/debug/erabasic-ls` が使われます。
設定 `erabasic.server.path` を指定すれば、そちらが優先されます。

LSP の通信内容は、設定 `erabasic.trace.server` を `verbose` にすると出力パネルの「erabasic Language Server」に出ます。

#### VSIX のビルド

```sh
cargo xtask dist                      # ホスト向け（例: target/dist/erabasic-analyze-linux-x64.vsix）
cargo xtask dist --target win32-x64   # 他プラットフォーム向け（Rust のターゲットとリンカが必要）
```

言語サーバーをリリースビルドして VSIX に同梱します（`clients/vscode/server/`）。
依存ライブラリのライセンス文も同梱するため、[cargo-about](https://github.com/EmbarkStudios/cargo-about) が必要です（`cargo install --locked cargo-about --features cli`）。
インストールは `code --install-extension <vsix>` か、拡張機能ビューの「VSIX からのインストール」で。

## 謝辞

字句解析・構文解析の挙動は、[Emuera](https://evilmask.gitlab.io/emuera.em.doc/) のソースコードをリファレンス実装として参照しています。

## LICENSE

MIT or Apache-2.0

See [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) for the projects this repository incorporates.