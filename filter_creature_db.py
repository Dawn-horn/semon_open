#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""从生灵参考.db复制并创建新的生灵.db，只保留完整模板（有技巧列表的条目）"""

import sqlite3
import shutil
import os

def create_filtered_db(source_db, target_db):
    # 复制数据库文件
    shutil.copy2(source_db, target_db)
    print(f"已复制 {source_db} 为 {target_db}")
    
    # 连接到新数据库
    conn = sqlite3.connect(target_db)
    cursor = conn.cursor()
    
    try:
        # 检查并删除常用技巧字段（如果存在）
        cursor.execute("PRAGMA table_info(生灵模板)")
        字段列表 = [字段[1] for 字段 in cursor.fetchall()]
        
        if '常用技巧' in 字段列表:
            print("删除 '常用技巧' 字段...")
            # SQLite不支持直接删除列，需要重建表
            cursor.execute("""
                CREATE TABLE 生灵模板_新 AS 
                SELECT 编号, 成长阶段, 形态, 名称, 属相, 成长度, 成长速度,
                       群类_物理, 群类_能量, 群类_物甲, 群类_能抗, 群类_敏捷, 群类_生存,
                       技巧列表
                FROM 生灵模板
            """)
            cursor.execute("DROP TABLE 生灵模板")
            cursor.execute("ALTER TABLE 生灵模板_新 RENAME TO 生灵模板")
            conn.commit()
            print("'常用技巧' 字段已删除")
        
        # 查询有技巧列表的模板（技巧列表不为空）
        cursor.execute("""
            SELECT COUNT(*) FROM 生灵模板 
            WHERE 技巧列表 IS NOT NULL AND 技巧列表 != ''
        """)
        完整模板数 = cursor.fetchone()[0]
        
        print(f"\n有技巧列表的模板数: {完整模板数}")
        
        # 删除技巧列表为空的模板
        cursor.execute("""
            DELETE FROM 生灵模板 
            WHERE 技巧列表 IS NULL OR 技巧列表 = ''
        """)
        删除数 = cursor.rowcount
        conn.commit()
        
        print(f"已删除 {删除数} 个无技巧列表的模板")
        
        # 验证结果
        cursor.execute("SELECT COUNT(*) FROM 生灵模板")
        剩余数 = cursor.fetchone()[0]
        
        print(f"\n剩余模板数: {剩余数}")
        
        # 显示保留的模板
        cursor.execute("SELECT 编号, 成长阶段, 形态, 名称 FROM 生灵模板 ORDER BY 编号, 成长阶段")
        保留模板 = cursor.fetchall()
        
        print(f"\n=== 保留的完整模板 ({len(保留模板)} 个) ===")
        for 编号, 阶段, 形态, 名称 in 保留模板:
            print(f"  [{编号}] {名称} - {阶段} - {形态}")
        
        print("\n操作完成！")
        
    except Exception as e:
        print(f"错误: {e}")
        conn.rollback()
        raise
    finally:
        conn.close()

if __name__ == "__main__":
    源数据库 = "data/生灵参考.db"
    目标数据库 = "data/生灵.db"
    
    if not os.path.exists(源数据库):
        print(f"错误: {源数据库} 不存在")
        exit(1)
    
    create_filtered_db(源数据库, 目标数据库)
