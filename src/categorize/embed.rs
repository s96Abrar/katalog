use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config};
use tokenizers::{PaddingParams, PaddingStrategy, Tokenizer, TruncationParams};

pub struct Embedder {
    model: BertModel,
    tok: Tokenizer,
}

impl Embedder {
    pub fn new([config, tokenizer, weights]: [Vec<u8>; 3]) -> anyhow::Result<Self> {
        let cfg: Config = serde_json::from_slice(&config)?;
        let vb = VarBuilder::from_buffered_safetensors(weights, DType::F32, &Device::Cpu)?;
        let model = BertModel::load(vb, &cfg)?;
        let mut tok = Tokenizer::from_bytes(&tokenizer).map_err(anyhow::Error::msg)?;
        tok.with_padding(Some(PaddingParams {
            strategy: PaddingStrategy::BatchLongest,
            ..Default::default()
        }));
        tok.with_truncation(Some(TruncationParams {
            max_length: 64,
            ..Default::default()
        }))
        .map_err(anyhow::Error::msg)?;
        Ok(Self { model, tok })
    }

    /// L2-normalised CLS embeddings, one per text.
    pub fn embed(&self, texts: &[String]) -> anyhow::Result<Vec<Vec<f32>>> {
        let mut out = Vec::with_capacity(texts.len());
        for chunk in texts.chunks(64) {
            let enc = self
                .tok
                .encode_batch(chunk.to_vec(), true)
                .map_err(anyhow::Error::msg)?;
            let (n, l) = (enc.len(), enc.first().map_or(0, |e| e.get_ids().len()));
            let flat = |f: fn(&tokenizers::Encoding) -> &[u32]| {
                enc.iter().flat_map(|e| f(e).to_vec()).collect::<Vec<u32>>()
            };
            let ids = Tensor::from_vec(flat(|e| e.get_ids()), (n, l), &Device::Cpu)?;
            let types = Tensor::from_vec(flat(|e| e.get_type_ids()), (n, l), &Device::Cpu)?;
            let mask = Tensor::from_vec(flat(|e| e.get_attention_mask()), (n, l), &Device::Cpu)?;
            let h = self.model.forward(&ids, &types, Some(&mask))?; // (n, l, 384)
            let cls = h.narrow(1, 0, 1)?.squeeze(1)?; // (n, 384)
            let norm = cls.broadcast_div(&cls.sqr()?.sum_keepdim(1)?.sqrt()?)?;
            out.extend(norm.to_vec2::<f32>()?);
        }
        Ok(out)
    }
}
