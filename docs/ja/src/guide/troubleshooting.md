# トラブルシューティング

## `commit` が「An error occurred in a thread」を返す

Tantivy のトークナイザーはエラーを返せないので、Lindera がテキストに対してエラーを返すと、`LinderaTokenizer` は panic します。索引では、`add_document` は `Ok` を返していて、文書を索引に入れるスレッドが panic し、`IndexWriter::commit` が「An error occurred in a thread」というメッセージのエラーを返します。Lindera のメッセージは、標準エラー出力の panic の出力にしか出ません。

トークンフィルター `japanese_dependency_pair` を、前に `japanese_dependency` を置かずに使うと、これが起きます。トークンのあるテキストに対してエラーを返し、panic にはフィルターのメッセージが出ます。「犬が人を噛んだ。」では、crate のテストが次のように出力します。

```text
called `Result::unwrap()` on an `Err` value: LinderaError { kind: Args, source: japanese_dependency_pair: token 0 ("犬") has no dependency; put the token filter japanese_dependency before this one }
```

[係り受けペアによる検索](dependency_pairs.md#ペアのフィールドの設定ファイル)のように、`japanese_dependency` を `japanese_dependency_pair` の前に置きます。

## 更新した後、フレーズの検索でテキストが見つからない

バージョン 7.4.2 までは、`japanese_compound_word` のようにフィルターがまとめたトークンは、元のトークンのすべての位置を占めていました。今は 1 つの位置を占め、次のトークンはその次の位置に来ます（[構成](../development/architecture.md#テキストが-tantivy-のトークンになるまで)を参照）。前のバージョンで作った索引には古い位置が入っているので、まとめたトークンの後ろに語が続くフレーズでは、そのテキストが見つかりません。索引を作り直してください。`korean_decompound` がモード `mixed` で残した複合語も、後のフィルターがその断片をすべて捨てるときは同じです。

前のバージョンの `examples/lindera.yml` で作った索引も、プログラムで新しいファイルを使うときは作り直しが必要です。数のトークンが変わり、開き括弧、て のような接続助詞、ASCII の記号がトークンにならなくなっています。

Lindera 7.5.0 では、次の 2 種類の索引でもトークンが変わるので、作り直しが必要です。

- SudachiDict で作った索引。辞書が新しいリリースになり、単語の追加と削除があります。防災庁 は 防災 と 庁 の 2 つのトークンでしたが、今は 1 つのトークンです。
- 大文字と小文字を 1 文字に収めた文字（タイトルケースの文字）を含むテキストから、フィルター `lowercase` か `uppercase` を使って作った索引。`lowercase` は ǅungla をそのまま残していましたが、今は ǆungla にします。

それ以外の索引は、そのままで使えます。

## リンクが「relocation R_X86_64_PC32 out of range」で失敗する

1 つのバイナリにすべての辞書は入りません。辞書を合わせると約 4.4 GB になり、x86-64 の Linux では、10 個すべてを組み込んだバイナリのリンクがこのメッセージで失敗します。プログラムが使う辞書の feature だけを有効にし、ほかの辞書はディレクトリから読み込みます（[インストール](installation.md)を参照）。

## `from_file` が `japanese_dependency` を受け付けない

トークンフィルター `japanese_dependency` は、feature `dependency` か、それを有効にする `embed-dependency-*` のどれかを有効にしたビルドにだけあります。これらがないと、`LinderaTokenizer::from_file` は、このフィルターを指定した設定ファイルに対してエラーを返します。メッセージには次の文が入ります。

```text
the token filter japanese_dependency needs a build with the feature `dependency`
```

## `new` がエラーを返す

`LinderaTokenizer::new` は、環境変数 `LINDERA_CONFIG_FILE` が指す設定ファイルを読みます。この変数も、以前の名前の `LINDERA_CONFIG_PATH` もないとき、ファイルを読めないとき、設定が正しくないときに、エラーを返します。[トークナイザー](tokenizer.md#環境変数から作る)を参照してください。

## `LINDERA_CONFIG_PATH` についての警告

`LINDERA_CONFIG_PATH` は `LINDERA_CONFIG_FILE` の以前の名前です。以前の名前だけがあるとき、Lindera はそれを読み、標準エラー出力に次の警告を書きます。

```text
Warning: LINDERA_CONFIG_PATH is deprecated and will be removed in v8.0.0; set LINDERA_CONFIG_FILE instead
```

両方があるときは、Lindera は `LINDERA_CONFIG_FILE` を読み、`LINDERA_CONFIG_PATH` を無視するという警告を書きます。`LINDERA_CONFIG_FILE` だけを設定してください。
