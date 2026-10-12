use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};
use skia_safe::{Data, FontMgr};


pub struct FontRegistry {
    pub collection: FontCollection,
    pub font_provider: TypefaceFontProvider,
}

impl Default for FontRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FontRegistry {
    pub fn new() -> Self {
        let font_provider = TypefaceFontProvider::new();
        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(Some(font_provider.clone().into()));
        collection.set_default_font_manager(FontMgr::default(), None);

        Self {
            collection,
            font_provider,
        }
    }


    pub fn load_font(&mut self, family: &str, data: &[u8]) -> Result<(), String> {
        let font_mgr = FontMgr::default();
        let skia_data = Data::new_copy(data);
        let typeface = font_mgr
            .new_from_data(&skia_data, None)
            .ok_or_else(|| "Failed to parse typeface data".to_string())?;

        self.font_provider.register_typeface(typeface, Some(family));
        Ok(())
    }
}
