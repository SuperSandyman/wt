# wt

Git worktreeを「名前付き」で管理する小さなCLIです。
`wt init`でメタ情報（設定/DB）を作成し、`wt add`でworktreeを増やします。

- バイナリ名: `wt`
- サブコマンド: `init`, `add`, `list`, `path`, `rm`, `nuke`, `prune`, `open`（詳細は`--help`）

## 前提

- `git`が使えること
- Rust/Cargo（ビルド・インストール用）
- **Gitリポジトリ配下**で実行（`git rev-parse --show-toplevel`が通ること）

## インストール

このリポジトリをクローンした状態で:

```bash
cargo install --path .
```

## 使い方

対象のGitリポジトリで一度だけ:

```bash
wt init
```

worktreeの追加:

```bash
wt add feature-foo
```

一覧:

```bash
wt list
```

パス取得:

```bash
wt path <name>
```

削除:

```bash
wt rm <name>
```

nuke (worktree + local/remote branch):

```bash
wt nuke <name>
```

prune:

```bash
wt prune
```

VS Codeで開く:

```bash
wt open <name>
```

## ライセンス

MIT License
