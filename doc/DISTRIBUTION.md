# 配布試作

Rust と Python 3 を用意し、Windows 上でリポジトリ直下から実行する。

```text
python scripts/package_release.py
```

成果物は `artifacts/distribution` に生成されます。Windows 向けのポータブル ZIP を作成します。`scripts/release-assets.txt` に記載された `LICENSE`、`layout_p/US.kky`、キーマップサンプル、`doc/` を同梱します。配列定義ファイルは既定の `layout_p/US.kky` のみ同梱します。

インストーラーも作る場合は Inno Setup 6 を用意して次を実行する。

```text
python scripts/package_release.py --installer --iscc "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

スクリプトは `cargo build --locked --release -p popstar` で実行ファイルをビルドし、`scripts/popstar.iss` を Inno Setup でコンパイルする。

## 設定ファイルと配列の配置

popstar のインストーラーは専用の `AppId` とインストール先を使い、既存の Kikyo2 のインストールや自動起動設定には変更を加えない。

デフォルトの設定ファイルは `%APPDATA%\popstar\settings.ini` です。初回起動時に設定ファイルがなく、実行ファイルの隣に `layout_p/US.kky` がある場合は、その配列を `keymap=us101` で登録した設定ファイルを生成します。既存の設定ファイルは空でも上書きしません。配列が見つからない場合や配列が登録されていない場合は、従来どおり設定画面が開きます。キーマップサンプルは配布物の `map/` に含まれます。別の配列定義ファイルは利用者が用意し、設定画面から登録してください。カスタムキーマップのパスは `map/jis106_sample.txt` のように、設定ファイルからの相対パスで指定できます。一度登録された定義は、引き続きそのパスから読み込まれます。
