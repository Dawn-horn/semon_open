//! 字体支持模块（Bevy + egui）
//!
//! 使用 `rust-embed` 嵌入字体文件，在 Bevy Startup 阶段注入到 egui Context。
//! 此函数由 `src/client/gui.rs::加载字体系统` 调用。

use rust_embed::RustEmbed;
use bevy_egui::egui::{self, FontDefinitions};

#[derive(RustEmbed)]
#[folder = "fonts/"]
pub struct 字体资源;

/// 加载嵌入的 HarmonyOS Sans SC 字体并设置为 egui 默认字体。
///
/// 此函数接收 `&egui::Context`，在 Bevy 中通过 `EguiContexts::ctx_mut()` 获取。
pub fn 加载自定义字体(ctx: &egui::Context) {
    let mut 字体 = FontDefinitions::default();
    
    // 加载 HarmonyOS Sans SC 字体
    if let Some(字体文件) = 字体资源::get("HarmonyOS_SansSC_Semibold.ttf") {
        let 字体数据: std::sync::Arc<egui::FontData> = 
            egui::FontData::from_owned(字体文件.data.into_owned()).into();
        
        字体.font_data.insert(
            "harmonyos_sans_sc".to_owned(),
            字体数据,
        );
        
        // 设置为默认比例字体
        字体
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "harmonyos_sans_sc".to_owned());
        
        // 同时用于等宽字体
        字体
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("harmonyos_sans_sc".to_owned());
    }
    
    ctx.set_fonts(字体);
}