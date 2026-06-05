#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""为生灵模板表添加常用技巧字段"""

import sqlite3
import sys

def add_column(db_path):
    conn = sqlite3.connect(db_path)
    cursor = conn.cursor()
    
    try:
        # 检查字段是否已存在
        cursor.execute("PRAGMA table_info(生灵模板)")
        字段列表 = [字段[1] for 字段 in cursor.fetchall()]
        
        if '常用技巧' not in 字段列表:
            print("添加 '常用技巧' 字段...")
            cursor.execute("ALTER TABLE 生灵模板 ADD COLUMN 常用技巧 TEXT NOT NULL DEFAULT ''")
            conn.commit()
            print("字段添加成功！")
        else:
            print("'常用技巧' 字段已存在")
        
        # 验证
        cursor.execute("PRAGMA table_info(生灵模板)")
        新字段列表 = [字段[1] for 字段 in cursor.fetchall()]
        print(f"\n当前字段: {新字段列表}")
        
    except Exception as e:
        print(f"错误: {e}")
        conn.rollback()
    finally:
        conn.close()

if __name__ == "__main__":
    db_path = "data/生灵.db"
    if len(sys.argv) > 1:
        db_path = sys.argv[1]
    add_column(db_path)
