pub mod core;
pub mod db;
pub mod creature_db;
pub mod creature_core;
pub mod battle_db;
pub mod battle_core;
pub mod effects;            // 效果处理器模块（事件驱动管线）
pub mod npc_ai;             // 6.2.1 NPC AI 系统
pub mod skill_rating;       // 技巧强度评分引擎（SPI）
pub mod skill_designer;     // 技巧自动设计器
pub mod npc_battle_core;    // 6.2.1 NPC 战斗处理器
pub mod star_region_db;
pub mod exploration_db;
pub mod exploration_core;   // 6.2 探索引擎核心

pub use core::{服务器核心, 服务器配置};