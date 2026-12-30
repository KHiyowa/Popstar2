# 配布試作

Rust と Python 3 を用意し、Windows 上でリポジトリ直下から実行する。

```text
python scripts/package_release.py
```

成果物は `artifacts/distribution` に生成されます。Windows 向けのポータブル ZIP を作成します。`scripts/release-assets.txt` に記載された `LICENSE`、キーマップサンプル、`doc/` を同梱します。配列定義ファイルは同梱しません。

インストーラーも作る場合は Inno Setup 6 を用意して次を実行する。

```text
python scripts/package_release.py --installer --iscc "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
```

スクリプトは `cargo build --locked --release -p popstar` で実行ファイルをビルドし、`scripts/popstar.iss` を Inno Setup でコンパイルする。

## 設定ファイルと配列の配置

popstar のインストーラーは専用の `AppId` とインストール先を使い、既存の Kikyo2 のインストールや自動起動設定には変更を加えない。

デフォルトの設定ファイルは `%APPDATA%\popstar\settings.ini` です。初回起動時、配列が登録されていない場合は設定画面が開きます。キーマップサンプルは配布物の `map/` に含まれます。配列定義ファイルは利用者が別途用意し、設定画面から登録してください。カスタムキーマップのパスは `map/jis106_sample.txt` のように、設定ファイルからの相対パスで指定できます。一度登録された定義は、引き続きそのパスから読み込まれます。
