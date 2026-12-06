//! The embeddings: what turns a text into a vector, for the search by vectors.

use std::fs;
use std::path::Path;

use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::modernbert::{Config, ModernBert};
use rayon::prelude::*;
use tokenizers::{Tokenizer, TruncationParams};

use crate::Result;

/// The files of an embedding model, which the program `index` downloads into one directory.
pub const MODEL_FILES: [&str; 3] = ["config.json", "tokenizer.json", "model.safetensors"];

/// What makes the embeddings of the articles and of a query.
///
/// The index and the search ask for nothing more than this, so the tests put a fake in the
/// place of the model, and need neither its files nor the time that it takes.
pub trait Embedder: Send + Sync {
    /// The number of numbers of an embedding.
    fn dimension(&self) -> usize;

    /// The embeddings of `texts` as documents.
    fn documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;

    /// The embedding of `text` as a query.
    fn query(&self, text: &str) -> Result<Vec<f32>>;
}

/// An embedding model of the architecture ModernBERT, run with candle, with the prefixes of a
/// query and of a document.
///
/// The model reads a text and gives a vector, 256 numbers for the model of the example, such
/// that texts of a similar meaning get vectors that are near each other. The articles are
/// embedded once, by the program `index`; a search embeds the query, and looks for the
/// nearest articles. The query has to be embedded with the same model as the articles: the
/// numbers of two models mean different things.
///
/// candle is a library of machine learning in Rust: it reads the weights of the model from
/// the file that its authors published, and computes on the CPU. The embeddings are those
/// that the Python library sentence-transformers gives for the same model, which the example
/// of lindera-sqlite uses.
pub struct CandleEmbedder {
    encoder: ModernBert,
    tokenizer: Tokenizer,
    device: Device,
    query_prefix: String,
    document_prefix: String,
    dimension: usize,
    /// The threads that embed the documents, one document on a thread at a time.
    pool: rayon::ThreadPool,
}

impl CandleEmbedder {
    /// Loads the model whose files, [`MODEL_FILES`], are in `directory`. `max_tokens` is the
    /// longest input, in tokens, and `threads` the number of documents that
    /// [`Embedder::documents`] embeds at the same time.
    ///
    /// candle computes one text on several cores by itself, unless the environment variable
    /// `RAYON_NUM_THREADS` is 1. For a model as small as that of the example, it gains little
    /// from them, and a text on each core gains much more: the first 200 articles of the dump
    /// take 49 seconds with the threads of candle alone, and 9 with 16 threads here and one
    /// of candle (on 16 cores of a Ryzen AI Max+ 395). The two together are slower than
    /// either, 93 seconds: each of the threads here would start as many again. A query, a
    /// short text, is faster on one thread too. So the two programs set that variable to 1.
    pub fn load(
        directory: &Path,
        query_prefix: &str,
        document_prefix: &str,
        max_tokens: usize,
        threads: usize,
    ) -> Result<Self> {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .build()?;
        let config: Config =
            serde_json::from_str(&fs::read_to_string(directory.join("config.json"))?)?;
        let device = Device::Cpu;
        // The weights are read through a memory map: the system loads the parts of the file
        // as they are used, and the file is not copied into memory first. That is `unsafe`
        // because the file must not change while the program runs.
        //
        // candle looks for the weights of the encoder under the prefix `model.`, as the file
        // of a model with a head on its encoder has them. The file of an embedding model is
        // the encoder alone, without the prefix, so the names are mapped.
        let weights = unsafe {
            VarBuilder::from_mmaped_safetensors(
                &[directory.join("model.safetensors")],
                DType::F32,
                &device,
            )?
        }
        .rename_f(|name| name.strip_prefix("model.").unwrap_or(name).to_string());
        let encoder = ModernBert::load(weights, &config)?;

        // A model reads a text as tokens, pieces of words, up to a limit; what is beyond it
        // is cut. A lower limit is faster, and embeds less of a long article.
        let mut tokenizer = Tokenizer::from_file(directory.join("tokenizer.json"))?;
        tokenizer.with_truncation(Some(TruncationParams {
            max_length: max_tokens,
            ..Default::default()
        }))?;
        Ok(CandleEmbedder {
            encoder,
            tokenizer,
            device,
            query_prefix: query_prefix.to_string(),
            document_prefix: document_prefix.to_string(),
            dimension: config.hidden_size,
            pool,
        })
    }

    /// The embedding of `text`, of the length 1.
    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        // The tokens of the text, as their numbers in the vocabulary of the model, with the
        // special tokens that the model wants at the start and at the end.
        let encoding = self.tokenizer.encode(text, true)?;
        let ids = encoding.get_ids();
        // A tensor is an array of numbers with a shape: here 1 text of `ids.len()` tokens. The
        // mask tells which tokens are real, when several texts of different lengths are given
        // at once and the shorter ones are filled up; one text has real tokens alone.
        let input = Tensor::new(ids, &self.device)?.unsqueeze(0)?;
        let mask = Tensor::ones((1, ids.len()), DType::U32, &self.device)?;
        // The encoder gives one vector for each token. The embedding of the text is their
        // mean, which is how this model was trained to be read.
        let hidden = self.encoder.forward(&input, &mask)?;
        let mean: Vec<f32> = hidden.mean(1)?.squeeze(0)?.to_vec1()?;
        // The vector is made of the length 1. The cosine distance does not need it, but
        // vectors of one length are what most tools expect.
        let length = mean.iter().map(|x| x * x).sum::<f32>().sqrt();
        Ok(mean.iter().map(|x| x / length).collect())
    }
}

impl Embedder for CandleEmbedder {
    fn dimension(&self) -> usize {
        self.dimension
    }

    fn documents(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        // `par_iter` of rayon gives the texts to the threads of the pool, one text to a thread
        // at a time, and `collect` puts the embeddings back in the order of the texts.
        self.pool.install(|| {
            texts
                .par_iter()
                .map(|text| self.embed(&format!("{}{text}", self.document_prefix)))
                .collect()
        })
    }

    fn query(&self, text: &str) -> Result<Vec<f32>> {
        self.embed(&format!("{}{text}", self.query_prefix))
    }
}
