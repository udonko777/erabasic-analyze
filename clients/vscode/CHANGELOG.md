# Changelog

<!--
Release notes, newest first. Write the notes of unreleased changes under `## Unreleased`;
`cargo xtask release` renames it to the new version, and the Publish workflow uses that section as
the body of the GitHub Release (`###` becomes `##` there). Japanese first, then `===`, then English.
-->

## Unreleased

### 変わったこと

- 構文としては正しくても意味の通らないコードを診断するようになりました
  - ループの外の `BREAK` / `CONTINUE`
  - `#FUNCTION` 内の `RETURN`
  - `#FUNCTION` 外の `RETURNF`

===

### Changes

- Report code that parses but makes no sense
  - `BREAK` / `CONTINUE` outside a loop
  - `RETURN` inside a `#FUNCTION`
  - `RETURNF` outside a `#FUNCTION`

## 0.1.6

### 変わったこと

- 変更履歴（CHANGELOG）を Marketplace の「Changelog」タブで見られるようにしました

===

### Changes

- The changelog is now shown in the Changelog tab on the Marketplace

## 0.1.5

### 改善された機能

- ブロックの閉じ忘れを専用の診断で報告するようになりました（`EB2002`）
  - 対象は `IF`/`ENDIF`、`SELECTCASE`/`ENDSELECT`、`FOR`/`NEXT`、`WHILE`/`WEND`、`DO`/`LOOP`、`REPEAT`/`REND` です
  - エラーは閉じられていない開始キーワード（`IF` など）の位置に表示され、そのブロックが途切れた場所を関連情報として示します
    - ファイルの終わり（「`ENDIF` がないままファイルが終わっています」）
    - 次の関数の開始（「`ENDIF` がないまま関数が終わっています」）
    - 別の閉じキーワード（「`NEXT` ではなく `ENDIF` があります」）

<img width="542" height="281" alt="IF文の閉じ忘れエラーがエディタ上で表示されている" src="https://github.com/user-attachments/assets/0a1ec0c6-b76a-457f-a882-50228852a0bc" />

===

### Improvements

- Unclosed blocks are now reported with a dedicated diagnostic (`EB2002`)
  - Covers `IF`/`ENDIF`, `SELECTCASE`/`ENDSELECT`, `FOR`/`NEXT`, `WHILE`/`WEND`, `DO`/`LOOP` and `REPEAT`/`REND`
  - The error is placed on the opening keyword that was left open (such as `IF`), and related information points to where the block was cut off:
    - the end of the file ("the file ends here without `ENDIF`")
    - the start of the next function ("the function ends here without `ENDIF`")
    - a different closing keyword ("`ENDIF` found here instead of `NEXT`")

## 0.1.4

### 追加された機能

- 診断メッセージを日本語・英語・簡体字中国語で表示できるようになりました
  - 新しい設定 `erabasic.diagnostics.language`（`auto` / `en` / `ja` / `zh-cn`）で表示言語を選べます
  - 簡体字中国語の訳はネイティブスピーカーの確認を受けていません。不自然な表現や誤りがあれば Issue で教えてください
- すべての診断に、言語によらない固定のコード（`EB1001` など）が付くようになりました。字句エラーは `EB1xxx`、構文エラーは `EB2xxx` です。

<img width="376" height="100" alt="image" src="https://github.com/user-attachments/assets/3ca0bc1c-5a7a-46a1-a99c-f0f014134aaf" />

===

### New Features

- Diagnostic messages can now be displayed in Japanese, English, or Simplified Chinese
  - Choose the display language with the new `erabasic.diagnostics.language` setting (`auto` / `en` / `ja` / `zh-cn`)
  - The Simplified Chinese translations have not been reviewed by a native speaker. If you find anything unnatural or incorrect, please let us know by opening an Issue
- Every diagnostic now has a fixed, language-independent code (e.g. `EB1001`). Lexical errors use `EB1xxx` and syntax errors use `EB2xxx`.

## 0.1.3

### 追加された機能

- 折り畳み機能が`SELECTCASE`,`FOR...NEXT`等の制御構文の構造ごとの折り畳みにも対応

### 修正内容

- SELECTCASE構文の`CASE`の条件を書く際、終端にカンマが入っていると、emueraではエラーにならないにもかかわらず警告が表示されてしまう
- 名前が空の関数を定義すると、バリデーションエラーメッセージがクライアント側に表示される

===

### New Features

- Code folding now supports control-flow blocks such as `SELECTCASE` and `FOR...NEXT`, allowing each block to be folded individually.

### Bug Fixes

- Fixed an issue where a warning was shown when a `CASE` condition in a `SELECTCASE` statement ended with a trailing comma, even though Emuera does not treat this as an error.
- Fixed an issue where defining a function with an empty name caused an internal validation error message to be exposed to the client.

## 0.1.2

> [!WARNING]
> 開発初期段階です。機能はごく限られており、挙動や構成は予告なく変わります。

### 変わったこと

- 折りたたみ（フォールディング）に対応しました
  - 関数を `@` の行から最後の行まで折りたためます
- 拡張機能にアイコンと簡単な説明（README）を付けました
- VS Code Marketplace で公開するようにしました

### インストール
- VS Code の拡張機能ビューで「erabasic-analyze」を検索してインストール
- または `.vsix` から手動でインストール
  1. 環境に合った `.vsix` をダウンロード
     - Windows: `erabasic-analyze-win32-x64.vsix` (おそらく、ほとんどの人向け)
     - Linux: `erabasic-analyze-linux-x64.vsix`
  2. VSCode のコマンドパレットで「Extensions: Install from VSIX...」を実行し、ダウンロードしたファイルを選択
  拡張機能の一覧が表示されているタブに、ファイルをドラッグアンドドロップすることでもインストールできます。

===

> [!WARNING]
> This project is in an early stage of development. Behavior and structure may change without notice.

### Changes
- Folding ranges
  - Functions can be folded from their `@` line to their last line
- The extension now has an icon and a README
- The extension is now published to the VS Code Marketplace

### Installation
- Search for "erabasic-analyze" in the VS Code Extensions view and install it
- Or install a `.vsix` manually
  1. Download the `.vsix` for your platform
     - Windows: `erabasic-analyze-win32-x64.vsix` (most likely the one you want)
     - Linux: `erabasic-analyze-linux-x64.vsix`
  2. In VSCode, run "Extensions: Install from VSIX..." from the Command Palette and select the downloaded file

## 0.1.1

> [!WARNING]
> 開発初期段階です。機能はごく限られており、挙動や構成は予告なく変わります。

### 変わったこと

- ドキュメントシンボル（アウトライン表示）を言語サーバー側で実装しました
- 構文解析の改善
  - 三項演算子の途中でエラーがあっても、その後の解析を続けられるようになりました
  - `RETURNFORM` の引数で FORM 構文が使えるようになりました
  - `SIF` の直後の空行を正しく扱うようになりました
  - `CASE` の条件が省略されている場合をエラーとして検出するようになりました

### インストール
1. 環境に合った `.vsix` をダウンロード
   - Windows: `erabasic-analyze-win32-x64.vsix` (おそらく、ほとんどの人向け)
   - Linux: `erabasic-analyze-linux-x64.vsix`
2. VSCode のコマンドパレットで「Extensions: Install from VSIX...」を実行し、ダウンロードしたファイルを選択
拡張機能の一覧が表示されているタブに、ファイルをドラックアンドドロップする事でもダウンロードできます。

===

> [!WARNING]
> This project is in an early stage of development. Behavior and structure may change without notice.

### Changes
- Document symbols (outline view) are now provided by the language server
- Parser improvements
  - Error recovery inside ternary expressions
  - `RETURNFORM` now accepts form expressions
  - Empty lines after `SIF` are handled correctly
  - Omitted `CASE` conditions are now reported as errors
  - Fixed parsing of marked lines (`[SKIPSTART]` etc.)

### Installation
1. Download the `.vsix` for your platform
   - Windows: `erabasic-analyze-win32-x64.vsix` (most likely the one you want)
   - Linux: `erabasic-analyze-linux-x64.vsix`
2. In VSCode, run "Extensions: Install from VSIX..." from the Command Palette and select the downloaded file

## 0.1.0

first release!

> [!WARNING]
> 開発初期段階です。機能はごく限られており、挙動や構成は予告なく変わります。

### できること
- `.erb` / `.erh` ファイルの構文解析と、シンタックスエラーの表示
- 既存の拡張機能からそのまま移植された機能
  - ファイル内での定義の移動
  - TextMate構文によるシンタックスハイライト
- 取り合えず動作はする

### まだできないこと
- 補完・定義ジャンプなど、意味解析が必要な機能
- 「大文字小文字を無視する」など、設定によって変わる挙動の再現

### インストール
1. 環境に合った `.vsix` をダウンロード
   - Windows: `erabasic-analyze-win32-x64.vsix`
   - Linux: `erabasic-analyze-linux-x64.vsix`
2. VSCode のコマンドパレットで「Extensions: Install from VSIX...」を実行し、ダウンロードしたファイルを選択

`SHA256SUMS.txt` でファイルの整合性を確認できます

===

First release!

> [!WARNING]
> This project is in an early stage of development. Features are very limited, and behavior and structure may change without notice.

### Features
- Parsing of `.erb` / `.erh` files, with syntax error reporting
- Features ported as-is from the existing extension
  - Go to definition within a file
  - Syntax highlighting via TextMate grammar
- It works, at least

### Not yet supported
- Features that require semantic analysis, such as completion and go to definition
- Behavior that depends on settings, such as case-insensitive matching

### Installation
1. Download the `.vsix` for your platform
   - Windows: `erabasic-analyze-win32-x64.vsix`
   - Linux: `erabasic-analyze-linux-x64.vsix`
2. In VSCode, run "Extensions: Install from VSIX..." from the Command Palette and select the downloaded file

You can verify the files with `SHA256SUMS.txt`.
