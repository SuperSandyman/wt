# wt

`wt` は Git worktree を「名前付き」で管理する小さな CLI です。

通常の `git worktree` に加えて、worktree の名前、作成元、copy preset の実行結果などをリポジトリごとの DB に保存します。

## 前提

- `git` が使えること
- Rust/Cargo が使えること
- `wt init` は対象の Git リポジトリ配下で実行すること
- `list`, `path`, `rm`, `nuke`, `prune`, `open` は対象の Git リポジトリ配下で実行すること
- `add` は対象の Git リポジトリ配下で実行するか、`--start-dir` で対象リポジトリ配下のディレクトリを指定すること

## インストール

```bash
cargo install --path .
```

## クイックスタート

対象リポジトリで一度だけ初期化します。

```bash
wt init
```

worktree を追加します。

```bash
wt add feature/foo
```

作成先はデフォルトで `<repo>/worktrees/feature-foo` です。
worktree 名は DB 上の名前として保存され、ディレクトリ名には安全な名前へ変換された値が使われます。

一覧します。

```bash
wt list
```

削除します。

```bash
wt rm feature/foo
```

## グローバルオプション

```bash
wt [OPTIONS] <COMMAND>
```

| オプション | 説明 |
| --- | --- |
| `--worktrees-dir <dir>` | worktree 作成先ディレクトリ。相対パスはリポジトリルート基準、絶対パスはそのまま使われます。 |
| `--meta-subdir <dir>` | Git common dir 配下に作る `wt` のメタ情報ディレクトリ名。 |

グローバルオプションはサブコマンドより前に指定します。

```bash
wt --worktrees-dir ../worktrees add feature/foo
```

## メタ情報

`wt init` は Git common dir 配下にメタ情報を作成します。

デフォルトでは次のファイルを作ります。

```text
<git-common-dir>/wt/config.toml
<git-common-dir>/wt/db.json
```

通常のリポジトリでは `<git-common-dir>` は `<repo>/.git` です。

`config.toml` には設定、`db.json` には `wt` が管理する worktree の情報が保存されます。`db.json` は手で編集しないでください。

## 設定

`wt init` が作るデフォルト設定は次の内容です。

```toml
[paths]
worktrees_dir = "worktrees"
meta_subdir = "wt"

[naming]
branch_template = "{name}"

[remove]
default_target_branch = "main"
delete_branch_by_default = false
delete_remote_by_default = false
require_clean_worktree = true

[copy_presets]
```

設定の優先順位は次の通りです。

1. コマンドラインオプション
2. 環境変数
3. `config.toml`
4. デフォルト値

ただし、メタ情報の場所を探すための `meta_subdir` は `--meta-subdir`、`WT_PATHS_META_SUBDIR`、デフォルト値 `wt` の順で決まります。

利用できる環境変数は次の通りです。

| 環境変数 | 対応する設定 |
| --- | --- |
| `WT_PATHS_WORKTREES_DIR` | `paths.worktrees_dir` |
| `WT_PATHS_META_SUBDIR` | `paths.meta_subdir` |
| `WT_NAMING_BRANCH_TEMPLATE` | `naming.branch_template` |
| `WT_REMOVE_DEFAULT_TARGET_BRANCH` | `remove.default_target_branch` |
| `WT_REMOVE_DELETE_BRANCH_BY_DEFAULT` | `remove.delete_branch_by_default` |
| `WT_REMOVE_DELETE_REMOTE_BY_DEFAULT` | `remove.delete_remote_by_default` |
| `WT_REMOVE_REQUIRE_CLEAN_WORKTREE` | `remove.require_clean_worktree` |

boolean の環境変数は `1`, `true`, `yes`, `on`, `0`, `false`, `no`, `off` を受け付けます。

## コマンド

### init

```bash
wt init
```

対象リポジトリの Git common dir に `config.toml` と `db.json` を作成します。
すでに同名ファイルがある場合は上書きせずに失敗します。

### add

```bash
wt add [OPTIONS] <name>
```

worktree を作成し、DB に登録します。

主な例:

```bash
wt add feature/foo
wt add feature/foo --from main
wt add feature/foo --branch my-branch
wt add inspect/v1 --detach --from v1.0.0
wt add feature/foo --copy local
```

別ディレクトリから対象リポジトリを指定して追加できます。

```bash
wt add feature/foo --start-dir project-a
```

例えば現在のディレクトリに `project-a` と `project-b` があり、`project-a` が Git リポジトリの場合、上のコマンドは `project-a` を起点にリポジトリルートを解決して worktree を作ります。

| オプション | 説明 |
| --- | --- |
| `--branch <branch>` | 作成または checkout するブランチ名を明示します。 |
| `--from <rev>` | 新規ブランチ作成時、または detached worktree 作成時の開始点を指定します。省略時は `HEAD` 相当です。 |
| `--detach` | detached HEAD の worktree を作成します。`--branch` とは併用できません。 |
| `--copy <preset>` | 作成後に copy preset を実行します。 |
| `--no-copy` | copy preset を実行しません。`--copy` とは併用できません。 |
| `--branch-template <template>` | ブランチ名テンプレートをこの実行だけ上書きします。 |
| `--start-dir <dir>` | Git リポジトリ解決の起点ディレクトリを指定します。 |

ブランチ名は次の順で決まります。

1. `--branch` があればその値
2. `--branch-template` があれば、その `{name}` を `<name>` に置換した値
3. `config.toml` の `naming.branch_template` の `{name}` を `<name>` に置換した値

ブランチがすでに存在する場合は、そのブランチを checkout する worktree を作ります。
ブランチが存在しない場合は `git worktree add -b <branch> <path> [from]` で作成します。

既存ブランチに対して `--from` を同時に指定すると失敗します。

### copy preset

`copy_presets` を設定すると、`wt add --copy <preset>` でファイルやディレクトリを新しい worktree にコピーできます。

例:

```toml
[copy_presets.local]
items = [".env", ".env.local", "config/*.local.toml"]
overwrite = false
```

仕様:

- `items` はリポジトリルートからの相対パスです。
- `*`, `?`, `[...]` を含む項目は glob として扱います。
- glob は `.env` のような dotfile も対象にします。
- ディレクトリは再帰的にコピーします。
- symlink はコピーせず失敗扱いになります。
- `overwrite = false` の場合、コピー先に同名ファイルがあればスキップします。
- copy preset の実行結果は DB に保存されます。
- copy preset に失敗があった場合、worktree と DB 登録は作成済みのまま、コマンドは失敗終了します。

### list

```bash
wt list
wt list --verbose
wt list --json
```

Git が認識している worktree と `wt` の DB を突き合わせて表示します。

通常表示は次の形式です。

```text
<name>    <branch>    <path>
```

DB にはあるが Git の worktree 一覧に存在しない項目は `(missing)` と表示されます。

`--verbose` では名前、パス、ブランチ、作成元、作成日時、copy preset、missing 状態を複数行で表示します。
`--json` では同じ情報を JSON 配列で出力します。

### path

```bash
wt path <name>
```

DB に登録されている worktree のパスを出力します。

### rm

```bash
wt rm [OPTIONS] <name>
```

worktree を削除し、DB から登録を削除します。

| オプション | 説明 |
| --- | --- |
| `--with-branch` | worktree 削除後にローカルブランチも `git branch -D` で削除します。 |
| `--keep-branch` | 設定でブランチ削除が有効でもローカルブランチを残します。 |
| `--remote <remote>` | worktree のブランチを指定 remote から削除します。 |
| `--force` | `git worktree remove --force` を使います。削除前ガードもスキップします。 |
| `--no-guard` | 削除前ガードをスキップします。 |

`--with-branch` と `--keep-branch` は併用できません。

`--with-branch` を指定しない場合、ローカルブランチを削除するかは `remove.delete_branch_by_default` に従います。

`--remote` を指定しない場合でも、`remove.delete_remote_by_default = true` なら `origin` から remote branch を削除します。

削除前ガードはデフォルトで有効です。
`--force` または `--no-guard` を指定するとスキップされます。

ガードでは次を確認します。

- `remove.require_clean_worktree = true` の場合、worktree に未コミット変更がないこと
- 同じブランチを他の worktree が使っていないこと
- upstream がある場合、upstream と対象ブランチが ahead/behind していないこと

### nuke

```bash
wt nuke [OPTIONS] <name>
```

worktree を削除し、DB から登録を削除し、ローカルブランチと remote branch も削除します。

`nuke` は常にローカルブランチを `git branch -D` で削除します。
remote は `--remote <remote>` を指定した場合はその remote、指定しない場合は `origin` です。

| オプション | 説明 |
| --- | --- |
| `--remote <remote>` | remote branch を削除する remote 名。 |
| `--force` | `git worktree remove --force` を使います。削除前ガードもスキップします。 |
| `--no-guard` | 削除前ガードをスキップします。 |

detached worktree など、削除対象のブランチ名が取得できない場合は失敗します。

### prune

```bash
wt prune
wt prune --dry-run
```

`git worktree prune` を実行し、その後 Git の worktree 一覧に存在しない DB エントリを削除します。

`--dry-run` の場合は `git worktree prune -n` を実行し、削除される DB エントリ名だけを表示します。DB は更新しません。

### open

```bash
wt open <name>
```

DB に登録されている worktree を VS Code で開きます。

内部では次を実行します。

```bash
code <worktree-path>
```

`code` コマンドが利用できない環境では失敗します。

## 注意点

- `wt` は DB に登録された名前で worktree を管理します。`git worktree` を直接操作した場合は、`wt list` や `wt prune` で状態を確認してください。
- `db.json` に存在しても Git の worktree として存在しない項目は missing 扱いになります。
- `rm` と `nuke` は DB に登録されている worktree だけを対象にします。
- `add --start-dir` は `add` 専用です。他のコマンドは現在のディレクトリから対象リポジトリを解決します。

## ライセンス

MIT License
