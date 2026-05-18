//! 字体支持模块

use rust_embed::RustEmbed;
use eframe::egui;

#[derive(RustEmbed)]
#[folder = "fonts/"]
pub struct 字体资源;

pub fn 加载自定义字体(ctx: &egui::Context) {
    let mut 字体 = egui::FontDefinitions::default();
    
    // 加载 HarmonyOS Sans SC 字体
    if let Some(字体文件) = 字体资源::get("HarmonyOS_SansSC_Semibold.ttf") {
        // 使用 into() 自动转换类型
        let 字体数据: std::sync::Arc<egui::FontData> = 
            egui::FontData::from_owned(字体文件.data.into_owned()).into();
        
        字体.font_data.insert(
            "harmonyos_sans_sc".to_owned(),
            字体数据,
        );
        
        // 设置为默认字体
        字体
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "harmonyos_sans_sc".to_owned());
        
        字体
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("harmonyos_sans_sc".to_owned());
    }
    
    ctx.set_fonts(字体);
}