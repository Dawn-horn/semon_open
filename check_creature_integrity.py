#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""检查生灵模板完整性（增强版）"""

import sqlite3
import sys
import re

def check_integrity(db_path):
    conn = sqlite3.connect(db_path)
    cursor = conn.cursor()
    
    print("=== 生灵模板完整性检查（增强版）===\n")
    
    # 获取所有技巧ID
    cursor.execute("SELECT id FROM 技巧")
    技巧集合 = set(row[0] for row in cursor.fetchall())
    print(f"技巧总数: {len(技巧集合)}\n")
    
    # 获取表结构
    cursor.execute("PRAGMA table_info(生灵模板)")
    字段信息 = cursor.fetchall()
    字段名列表 = [字段[1] for 字段 in 字段信息]
    print(f"生灵模板字段: {字段名列表}\n")
    
    # 获取所有模板
    cursor.execute("SELECT * FROM 生灵模板")
    
    模板列表 = cursor.fetchall()
    总模板数 = len(模板列表)
    print(f"总模板数: {总模板数}\n")
    
    # 字段索引映射
    字段索引 = {字段名: i for i, 字段名 in enumerate(字段名列表)}
    
    完整模板 = []
    不完整模板 = []
    警告模板 = []
    
    for 行 in 模板列表:
        编号 = 行[字段索引.get('编号', 0)]
        阶段 = 行[字段索引.get('成长阶段', 1)]
        形态 = 行[字段索引.get('形态', 2)]
        名称 = 行[字段索引.get('名称', 3)]
        属相 = 行[字段索引.get('属相', 4)]
        成长度 = 行[字段索引.get('成长度', 5)]
        成长速度 = 行[字段索引.get('成长速度', 6)]
        群类_物理 = 行[字段索引.get('群类_物理', 7)]
        群类_能量 = 行[字段索引.get('群类_能量', 8)]
        群类_物甲 = 行[字段索引.get('群类_物甲', 9)]
        群类_能抗 = 行[字段索引.get('群类_能抗', 10)]
        群类_敏捷 = 行[字段索引.get('群类_敏捷', 11)]
        群类_生存 = 行[字段索引.get('群类_生存', 12)]
        技巧列表字符串 = 行[字段索引.get('技巧列表', 13)]
        常用技巧字符串 = 行[字段索引.get('常用技巧', 14)] if '常用技巧' in 字段索引 else ''
        
        问题列表 = []
        警告列表 = []
        
        # 检查名称
        if not 名称 or (isinstance(名称, str) and 名称.strip() == ""):
            问题列表.append("名称为空")
        
        # 检查属相
        if not 属相 or (isinstance(属相, str) and 属相.strip() == ""):
            问题列表.append("属相为空")
        
        # 检查属相是否有效
        有效属相 = ['普', '木', '火', '水', '雷', '冰', '土', '毒', '岩', '气', '金', '蛊', '斗']
        if 属相 and isinstance(属相, str) and 属相 not in 有效属相:
            问题列表.append(f"无效属相: {属相}")
        
        # 检查群类值范围
        群类值 = [群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷, 群类_生存]
        for i, 值 in enumerate(群类值):
            if 值 is None:
                问题列表.append(f"群类值{i}为NULL")
            elif isinstance(值, (int, float)) and (值 < 0 or 值 > 255):
                问题列表.append(f"群类值{i}超出范围: {值}")
        
        # 检查技巧列表
        if 技巧列表字符串 and isinstance(技巧列表字符串, str) and 技巧列表字符串.strip():
            # 尝试解析技巧列表（TOML格式）
            try:
                # 简单解析：查找所有技巧id
                技巧id列表 = re.findall(r'"技巧id"\s*=\s*(\d+)', 技巧列表字符串)
                for 技巧id字符串 in 技巧id列表:
                    技巧id = int(技巧id字符串)
                    if 技巧id not in 技巧集合:
                        问题列表.append(f"引用不存在的技巧: {技巧id}")
            except Exception as e:
                警告列表.append(f"解析技巧列表失败: {e}")
        else:
            警告列表.append("技巧列表为空")
        
        # 检查常用技巧
        if 常用技巧字符串 and isinstance(常用技巧字符串, str) and 常用技巧字符串.strip():
            常用技巧列表 = [int(x.strip()) for x in 常用技巧字符串.split(',') if x.strip().isdigit()]
            for 技巧id in 常用技巧列表:
                if 技巧id not in 技巧集合:
                    问题列表.append(f"引用不存在的常用技巧: {技巧id}")
        
        if 问题列表:
            不完整模板.append((编号, 阶段, 形态, 名称, 问题列表))
        elif 警告列表:
            警告模板.append((编号, 阶段, 形态, 名称, 警告列表))
        else:
            完整模板.append((编号, 阶段, 形态, 名称))
    
    print(f"=== 完整模板 ({len(完整模板)} 个) ===")
    if len(完整模板) <= 20:
        for (编号, 阶段, 形态, 名称) in 完整模板:
            print(f"  [{编号}] {名称} - {阶段} - {形态}")
    else:
        print(f"  共 {len(完整模板)} 个（不一一列出）")
    
    print(f"\n=== 警告模板 ({len(警告模板)} 个) ===")
    for (编号, 阶段, 形态, 名称, 警告列表) in 警告模板[:10]:
        print(f"  [{编号}] {名称} - {阶段} - {形态}")
        for 警告 in 警告列表:
            print(f"    - {警告}")
    if len(警告模板) > 10:
        print(f"  ... 还有 {len(警告模板) - 10} 个")
    
    print(f"\n=== 不完整模板 ({len(不完整模板)} 个) ===")
    for (编号, 阶段, 形态, 名称, 问题列表) in 不完整模板:
        print(f"  [{编号}] {名称} - {阶段} - {形态}")
        for 问题 in 问题列表:
            print(f"    - {问题}")
    
    print(f"\n=== 统计 ===")
    print(f"总模板数: {总模板数}")
    print(f"完整模板数: {len(完整模板)}")
    print(f"警告模板数: {len(警告模板)}")
    print(f"不完整模板数: {len(不完整模板)}")
    if 总模板数 > 0:
        print(f"完整率: {len(完整模板) / 总模板数 * 100:.2f}%")
    
    # 按编号统计
    print(f"\n=== 按编号统计完整性 ===")
    编号集合 = set()
    for 行 in 模板列表:
        编号集合.add(行[字段索引.get('编号', 0)])
    
    for 编号 in sorted(编号集合):
        # 获取该编号的所有模板
        该编号模板 = [行 for 行 in 模板列表 if 行[字段索引.get('编号', 0)] == 编号]
        该编号完整 = sum(1 for 行 in 该编号模板 
                       if not any(问题 for (n, s, f, name, 问题) in 不完整模板 if n == 编号))
        
        if 该编号完整 < len(该编号模板):
            print(f"  编号 {编号}: {该编号完整}/{len(该编号模板)} 完整")
    
    conn.close()

if __name__ == "__main__":
    db_path = "data/生灵.db"
    if len(sys.argv) > 1:
        db_path = sys.argv[1]
    check_integrity(db_path)
