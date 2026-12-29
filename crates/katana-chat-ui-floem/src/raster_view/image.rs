use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use floem::peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};
use katana_chat_ui::kuc::ChatUiRuntimeRgba;

pub(super) fn image(rgba: &ChatUiRuntimeRgba) -> (ImageBrush, Vec<u8>) {
    let bytes: Vec<u8> = rgba
        .pixels
        .iter()
        .flat_map(|pixel| {
            let [_, red, green, blue] = pixel.to_be_bytes();
            [red, green, blue, u8::MAX]
        })
        .collect();
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let hash = hasher.finish().to_le_bytes().to_vec();
    (
        ImageData {
            data: Blob::new(Arc::new(bytes)),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: rgba.width,
            height: rgba.height,
        }
        .into(),
        hash,
    )
}
