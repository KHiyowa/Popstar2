# 配布試作

Rust と Python 3 を用意し、リポジトリ直下で実行する。

```text
python3 scripts/package_release.py
```

成果物は `artifacts/distribution` に生成される。Windows はポータブル ZIP、macOS は Apple Silicon と Intel に対応する Universal DMG を生成する。macOS のビルドには Xcode Command Line Tools と以下の Rust ターゲットが必要。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
```

## macOS のインストール

DMG を開き、`Kikyo2.app` を「Applications」にドラッグする。アプリケーションフォルダから起動し、メニューバーの桔梗から「入力に必要な権限を要求…」を選ぶ。開いた画面で Kikyo2 を許可し、メニューからもう一度選んで残りの権限を許可する。「権限の設定画面」からアクセシビリティと入力監視をそれぞれ直接開くこともできる。Kikyo2 が一覧になければ「＋」からアプリケーションフォルダの `Kikyo2.app` を追加する。両方を許可したら Kikyo2 を再起動する。

配列とキーマップの原本は `Kikyo2.app/Contents/Resources` に同梱する。標準設定で初めて起動すると、`~/Library/Application Support/Kikyo2` の `layout` と `map` に不足している見本をコピーする。同名の既存ファイルは保持される。桔梗メニューの「設定フォルダを開く…」で編集用のフォルダを Finder に表示できる。「配列定義ファイルを選ぶ」から配列を登録する。カスタムキーマップのパスは `map/jis106_sample.txt` のように設定ファイルからの相対パスで指定できる。すでに別の場所から登録した定義も、引き続きそのパスから読み込む。

スクリプトはアプリをアドホック署名する。一般公開用の配布には Developer ID Application 署名と Apple の公証を行う。 [Apple の配布手順](https://developer.apple.com/documentation/xcode/packaging-mac-software-for-distribution)

## Windows ポータブル版

ZIP を展開し、PowerShell で `./kikyo2.exe --help` を実行できる。配列とキーマップの見本は実行ファイル横の `layout` と `map` に収める。起動・登録手順は [OS 別の操作手順](PLATFORM-INPUT.md) を参照する。設定画面には WebView2 Runtime を使用する。

## Windows インストーラー

通常の ZIP のほか、Inno Setup 6 がある Windows では同じファイルから管理者権限不要のインストーラーを作成できる。

```powershell
python scripts/package_release.py --installer --iscc 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

インストール先はユーザーのローカルアプリデータで、スタートメニューに常駐起動と設定の項目を作る。WebView2 が必要な場合は別途導入する。Windows x64 の 0.1 では、一時フォルダーへの試験インストール、ポータブル版との実行ファイル・配列・マップの照合、バージョン表示、アンインストールを確認した。

Windows x64 の 0.1.4 では、ポータブル ZIP と Inno Setup インストーラーの生成、ZIP の整合性と同梱ファイル、展開した EXE のバージョン表示を確認した。インストール操作と実打鍵は未確認。macOS は Apple Silicon と Intel 向けの cargo check まで確認した。配布用 .app のリンクと動作確認は macOS 環境で行う。

Windows x64 の 0.1.5 では、現行の配列定義 12 ファイルを収めたポータブル ZIP を生成した。ZIP の整合性と同梱ファイル、展開した EXE の Release ビルドとの一致、x64 形式、バージョン表示とヘルプを確認した。実打鍵は未確認。
