# wt

Git worktree を「名前付き」で管理するための小さなCLIです。
`wt init` でリポジトリにメタ情報（設定/DB）を作成し、`wt add` で `git worktree add` を実行して worktree を増やします。

- バイナリ名: `wt`
- サブコマンド: `init`, `add`, `list`, `path`, `rm`, `prune`, `open`

## 前提

- `git` が使えること
- Rust / Cargo（ビルド・インストール用）
- **Gitリポジトリ配下**で実行すること（`git rev-parse --show-toplevel` が通る必要があります）

## インストール

このリポジトリをクローンした状態で:

```bash
cargo install --path .
# もしくは
cargo build --release
./target/release/wt --help
```

## 最初にやること（初期化）

対象のGitリポジトリで一度だけ:

```bash
wt init
```

これにより、Gitの共通ディレクトリ（通常は `.git`）配下に、メタ情報ディレクトリが作成されます。
デフォルトでは以下が作られます:

- `.git/wt/config.toml`
- `.git/wt/db.json`
- `.git/wt/lock`（排他用）

## 使い方

### worktree を追加する

```bash
wt add <name>
```

デフォルトでは、リポジトリ直下の `worktrees/<name>` に worktree を作ります。
ブランチ名はデフォルトで `<name>`（テンプレート `{name}`）です。

例:

```bash
wt add feature-foo
# => worktrees/feature-foo を作り、ブランチ feature-foo を作成/使用
```

よく使うオプション:

- `--branch <branch>`: ブランチ名を明示
- `--branch-template <template>`: ブランチ名テンプレートを上書き（例: `user/{name}`）
- `--from <rev>`: 作成元（例: `main`, `origin/main`, `HEAD~1`）
- `--detach`: detached HEAD で作成（`--branch` と同時使用不可）
- `--copy <preset>`: コピー・プリセットを適用（`config.toml` の `copy_presets`）
- `--no-copy`: `--copy` を無効化（同時使用不可）

例:

```bash
wt add bugfix-123 --from main
wt add tmp --detach --from HEAD
wt add feat-a --branch-template 'user/{name}'
wt add feat-b --copy dev
```

### 一覧表示

```bash
wt list
```

- デフォルトはタブ区切りで `name / branch / path` を表示します
- DBにあるがGit側に存在しないものは `(missing)` を付けます

オプション:

```bash
wt list --verbose   # 詳細表示（複数行）
wt list --json      # JSONで出力
```

### パスを取得

```bash
wt path <name>
```

DBから `<name>` の worktree パスだけを出力します（スクリプト用途）。

### worktree を削除

```bash
wt rm <name>
```

内部的に `git worktree remove <path>` を実行し、DBからもエントリを削除します。

削除時のオプション:

- `--force`: `git worktree remove --force`
- `--no-guard`: 安全チェックをスキップ（後述）
- `--with-branch`: worktree削除後にローカルブランチも削除（`git branch -D`）
- `--keep-branch`: ブランチは削除しない（`--with-branch` と同時使用不可）
- `--remote <name>`: リモートブランチも削除（`git push <remote> --delete <branch>`）

※ `--remote` は worktree がブランチを持っている場合のみ有効です（detachedだと失敗します）。

### prune

```bash
wt prune
```

- `git worktree prune` を実行
- その後、Git側に存在しなくなった worktree をDBから取り除きます

ドライラン:

```bash
wt prune --dry-run
```

### VS Codeで開く

```bash
wt open <name>
```

DBに登録された `<name>` のworktreeパスを `code` コマンドで開きます。
`code` がパスに通っている必要があります。

## 設定

設定は `wt init` により `.git/wt/config.toml` に作成されます。

### パス関連

- `paths.worktrees_dir`（デフォルト `worktrees`）
- `paths.meta_subdir`（デフォルト `wt`）

`paths.meta_subdir` はメタ情報の格納先（`.git/<meta_subdir>`）です。

### ブランチ命名

- `naming.branch_template`（デフォルト `{name}`）

`wt add <name>` でブランチ名が未指定のとき、`{name}` を `<name>` に置換して使います。

### 削除のデフォルト挙動

- `remove.delete_branch_by_default`（デフォルト `false`）
- `remove.delete_remote_by_default`（デフォルト `false`）
- `remove.require_clean_worktree`（デフォルト `true`）
- `remove.default_target_branch`（デフォルト `main`）

`default_target_branch` は現状の実装では参照されていません（将来用途の可能性があります）。

### copy presets

`wt add --copy <preset>` で、リポジトリ直下から worktree へファイル/ディレクトリをコピーします。

例（`config.toml`）:

```toml
[copy_presets.dev]
overwrite = false
items = [
  ".env",
  "config/local.toml",
  "scripts/",
]
```

- `items`: リポジトリルートからの相対パス
- `overwrite`: `true` の場合、既存ファイルを上書き
- **シンボリックリンクのコピーは未対応**（エラーになります）

## 環境変数・CLIでの上書き

### 環境変数

- `WT_PATHS_WORKTREES_DIR`
- `WT_PATHS_META_SUBDIR`
- `WT_NAMING_BRANCH_TEMPLATE`
- `WT_REMOVE_DEFAULT_TARGET_BRANCH`
- `WT_REMOVE_DELETE_BRANCH_BY_DEFAULT`（`true/false/yes/no/on/off/1/0`）
- `WT_REMOVE_DELETE_REMOTE_BY_DEFAULT`（同上）
- `WT_REMOVE_REQUIRE_CLEAN_WORKTREE`（同上）

### グローバルCLIオプション

全サブコマンドで利用できます:

- `--worktrees-dir <dir>`
- `--meta-subdir <dir>`

例:

```bash
wt --worktrees-dir .worktrees init
wt --meta-subdir .wt init
wt --meta-subdir .wt add foo
```

## 安全チェック（rm時）

`wt rm` は、`--force` や `--no-guard` を指定しない限り、以下をチェックします（設定で一部変更可能）:

- worktreeに未コミット変更がない（`remove.require_clean_worktree = true` のとき）
- 同一ブランチを別worktreeが使用していない
- upstream がある場合に、upstream と diverge していない（ahead/behind が 0）

## ライセンス

（必要なら追記してください）
