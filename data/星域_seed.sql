PRAGMA foreign_keys = ON;

DROP TABLE IF EXISTS 剧情节点;
DROP TABLE IF EXISTS 事件链节点;
DROP TABLE IF EXISTS 事件链;
DROP TABLE IF EXISTS 事件;
DROP TABLE IF EXISTS 格子;
DROP TABLE IF EXISTS 地形能源消耗;
DROP TABLE IF EXISTS 大陆;
DROP TABLE IF EXISTS 星球;
DROP TABLE IF EXISTS 星域;

CREATE TABLE 星域 (星域id INTEGER PRIMARY KEY, 名称 TEXT NOT NULL, 描述 TEXT);
CREATE TABLE 星球 (星球id INTEGER PRIMARY KEY, 所属星域id INTEGER NOT NULL, 名称 TEXT NOT NULL, 描述 TEXT, 解锁条件 TEXT NOT NULL);
CREATE TABLE 大陆 (大陆id INTEGER PRIMARY KEY, 所属星球id INTEGER NOT NULL, 名称 TEXT NOT NULL, 描述 TEXT, 宽度 INTEGER NOT NULL, 高度 INTEGER NOT NULL, 生态系统预留 TEXT NOT NULL);
CREATE TABLE 格子 (格子id INTEGER PRIMARY KEY, 所属大陆id INTEGER NOT NULL, x坐标 INTEGER NOT NULL, y坐标 INTEGER NOT NULL, 地形类型 TEXT NOT NULL, 高度 REAL NOT NULL, 初始迷雾 INTEGER NOT NULL, 事件id INTEGER);
CREATE TABLE 地形能源消耗 (地形类型 TEXT PRIMARY KEY, 能源消耗 REAL NOT NULL);
CREATE TABLE 事件 (事件id INTEGER PRIMARY KEY, 所属大陆id INTEGER NOT NULL, 事件类型 TEXT NOT NULL, 事件数据 TEXT NOT NULL, 所属事件链id INTEGER);
CREATE TABLE 事件链 (事件链id INTEGER PRIMARY KEY, 所属大陆id INTEGER NOT NULL, 名称 TEXT NOT NULL, 描述 TEXT);
CREATE TABLE 事件链节点 (节点id INTEGER PRIMARY KEY, 所属事件链id INTEGER NOT NULL, 关联事件id INTEGER NOT NULL, 前置节点id列表 TEXT NOT NULL, 前置选择条件 TEXT NOT NULL);
CREATE TABLE 剧情节点 (节点id INTEGER PRIMARY KEY, 所属星球id INTEGER NOT NULL, 所属大陆id INTEGER, 节点名称 TEXT NOT NULL, 触发条件 TEXT NOT NULL, 对话序列 TEXT NOT NULL, 后续效果 TEXT NOT NULL, 前置节点id列表 TEXT NOT NULL, 是否主线 INTEGER NOT NULL);

INSERT INTO 星域 VALUES (1, '原型星域', '第一段可完整游玩的探索区域');
INSERT INTO 星球 VALUES (1, 1, '雨幕星', '终年被暖雨和低云覆盖的遗迹星球', '前置星球 = []');
INSERT INTO 大陆 VALUES (1, 1, '迷雾雨林', '青苔遗迹与水路交错的新手区域', 7, 7, '森林遗迹');

INSERT INTO 地形能源消耗 VALUES
  ('平原', 1.0), ('森林', 1.2), ('山地', 1.5), ('水域', 99.0),
  ('沙漠', 1.4), ('岩浆', 99.0), ('海洋', 99.0);

INSERT INTO 事件 VALUES
  (1001, 1, '遭遇战', '名称 = "惊角鹿"' || char(10) || '模板编号 = 79' || char(10) || '成长阶段 = "青"' || char(10) || '难度 = "简单"' || char(10) || '描述 = "一只惊角鹿拦在遗迹石道前。"', NULL),
  (1002, 1, '遭遇战', '名称 = "沼跃鱼"' || char(10) || '模板编号 = 86' || char(10) || '成长阶段 = "青"' || char(10) || '难度 = "普通"' || char(10) || '描述 = "沼跃鱼在桥头附近守着水路。"', NULL),
  (1003, 1, '遭遇战', '名称 = "巨蔓藤"' || char(10) || '模板编号 = 47' || char(10) || '成长阶段 = "熟"' || char(10) || '难度 = "普通"' || char(10) || '首领 = true' || char(10) || '描述 = "巨蔓藤守在遗迹深处的出口前。"', NULL),
  (1101, 1, '拾取', '名称 = "遗迹宝箱"' || char(10) || '奖励能源 = 12' || char(10) || '奖励经验 = 15' || char(10) || '奖励文本 = "获得能源 12 与成长经验 15"', NULL),
  (1201, 1, '补给站', '名称 = "雨林篝火"' || char(10) || '恢复体力 = 6' || char(10) || '描述 = "短暂休整，恢复 6 点探索能源。"', NULL),
  (1301, 1, '剧情节点', '名称 = "古代遗迹线索"' || char(10) || '节点id = 1301' || char(10) || '描述 = "残柱上的刻痕记录着旧时代的迁徙路径。"', NULL);

WITH RECURSIVE 坐标(n) AS (SELECT 0 UNION ALL SELECT n + 1 FROM 坐标 WHERE n < 48)
INSERT INTO 格子 (格子id, 所属大陆id, x坐标, y坐标, 地形类型, 高度, 初始迷雾, 事件id)
SELECT n + 1, 1, n % 7, n / 7,
  CASE
    WHEN printf('%d,%d', n % 7, n / 7) IN ('4,1','5,1','0,2','5,2','6,2','0,3','1,3','6,3','0,4','6,4','0,5','5,5','6,5','0,6','1,6','2,6','6,6') THEN '水域'
    WHEN printf('%d,%d', n % 7, n / 7) IN ('0,0','1,0','2,0','0,1','1,1','2,1','3,1','1,2','2,2','3,2','4,2','2,3','3,3','4,3','5,3','1,4','2,4','3,4','4,4','5,4','1,5','2,5','3,5','4,5','3,6','4,6','5,6') THEN '森林'
    WHEN printf('%d,%d', n % 7, n / 7) = '4,5' THEN '平原'
    ELSE '山地'
  END,
  CASE WHEN printf('%d,%d', n % 7, n / 7) IN ('4,1','5,1','0,2','5,2','6,2','0,3','1,3','6,3','0,4','6,4','0,5','5,5','6,5','0,6','1,6','2,6','6,6') THEN 0.0 ELSE 1.0 END,
  1,
  CASE printf('%d,%d', n % 7, n / 7)
    WHEN '2,1' THEN 1001 WHEN '5,3' THEN 1002 WHEN '4,6' THEN 1003
    WHEN '1,4' THEN 1101 WHEN '4,2' THEN 1201 WHEN '5,6' THEN 1301 ELSE NULL END
FROM 坐标;

INSERT INTO 剧情节点 VALUES (
  1301, 1, 1, '古代遗迹线索',
  '类型 = "踩到指定格子"' || char(10) || '格子id = 48',
  '[[对话]]' || char(10) || '说话者 = "导航核心"' || char(10) || '文本 = "刻痕指向雨林更深处，那里或许还有同类遗迹。"',
  '[[效果]]' || char(10) || '类型 = "推进主线标记"', 'ids = []', 1
);

CREATE INDEX 格子_大陆坐标 ON 格子 (所属大陆id, x坐标, y坐标);
CREATE INDEX 事件_大陆 ON 事件 (所属大陆id);
