# Measuring the Weights

The weights of the pairs that [Search with Dependency Pairs](dependency_pairs.md) adds to the score, 0.25 for a pair A and 0.5 for a pair B, are measured on [JQaRA](https://huggingface.co/datasets/hotchpotch/JQaRA), a set of Japanese quiz questions, each with candidate passages of Wikipedia judged relevant when they have the answer. Its questions come from [JAQKET](https://sites.google.com/view/project-aio/dataset) (CC BY-SA 4.0), and its passages from Wikipedia (CC BY-SA 4.0 or GFDL). The program in [`eval/`](https://github.com/lindera/lindera-tantivy/tree/main/eval), a Cargo project of its own whose tests CI runs on Linux alone, measures them:

- As the evaluator of JQaRA does, it ranks the candidates of each question among themselves, each as its title and its text, in an index of its own with the fields of the example, with IPADIC: 1,667 questions with 100 candidates each in the split test, and 1,737 with 50 in the split dev.
- A candidate without a word of the question ranks last, as the example does not find it. Candidates of the same score are in the order of a hash of their ID: JQaRA lists the relevant ones near the top.
- It compares four ways: the words alone; the words plus a constant for each pair, as the example; the words plus the BM25 of the pairs times a weight; and the words times 1 plus a weight for each pair.
- For each way, the weights for the pairs A and B with the best nDCG@10 on dev, each among six values, are measured on test. p is that of a paired randomization test of the nDCG@10 of each question against the words alone, with 10,000 rounds.
- The pairs come from the analysis of the dependencies of Lindera, so the rows with the pairs change with its version: the table is that of Lindera 7.4.2. With Lindera 7.2.0, the pairs of some candidates differed (17,181 candidates of test had a pair A of their question, against 17,192 with 7.4.2), and so did the four rows with the pairs.

| Way | Weights | nDCG@10 on dev | nDCG@10 on test | MRR@10 on test | p |
| --- | --- | --- | --- | --- | --- |
| Words alone | - | 0.7681 | 0.4848 | 0.7326 | - |
| Words + constant per pair | A 0.25, B 0.5 | 0.7688 | 0.4872 | 0.7366 | 0.0051 |
| Words + weight × BM25 of the pairs | A 0, B 0.1 | 0.7686 | 0.4862 | 0.7354 | 0.0178 |
| Words × (1 + weight per pair) | A 0, B 0.1 | 0.7689 | 0.4871 | 0.7367 | 0.0104 |
| Words + constant per pair, the former weights of the example | A 1, B 2 | - | 0.4825 | 0.7319 | 0.2859 |

With small weights, the pairs raise nDCG@10 on test by 0.0024 over the words alone, and the pairs B do more than the pairs A, whose weight is 0 in two of the ways. The former weights of the example, 1.0 and 2.0, lowered it by 0.0023, which the test does not tell from chance. A constant for each pair, the simplest of the ways, does as well as the others. The words alone give 0.4848, where the card of JQaRA gives 0.458 for its BM25, which takes every token: the field `text` keeps the content words in their base forms. The relevant passages of JQaRA are those with the answer of a question, not those that state the relations of the question, so these numbers tell how much the pairs help to find the answers of quiz questions.

Run it with the two files of JQaRA. It takes about 35 seconds on a machine with 32 cores:

```shell
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/dev-00000-of-00001.parquet
curl -LO https://huggingface.co/datasets/hotchpotch/JQaRA/resolve/main/data/test-00000-of-00001.parquet
cargo run --release --manifest-path eval/Cargo.toml -- dev-00000-of-00001.parquet test-00000-of-00001.parquet
```
