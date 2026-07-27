import sqlite3

conn = sqlite3.connect("data/生灵.db")
for sid, ability, new_val in [(102, "物理", "[2, 0, 0, 0, 0, 0]"), (103, "敏捷", "[0, 0, 0, 0, 2, 0]")]:
    row = conn.execute("SELECT 作用 FROM 技巧 WHERE id=?", (sid,)).fetchone()
    text = row[0]
    # 生灵.db uses \r\n
    old = f'能力列表 = ["{ability}"]\r\n等级列表 = [2]'
    new = f'等级列表 = {new_val}'
    updated = text.replace(old, new)
    conn.execute("UPDATE 技巧 SET 作用=? WHERE id=?", (updated, sid))
    print(f"生灵.db #{sid}: 已迁移")
conn.commit()

# Verify
count = conn.execute("SELECT count(*) FROM 技巧 WHERE 作用 LIKE '%能力列表%'").fetchone()[0]
print(f"生灵.db: 迁移后剩余旧格式 = {count}")
for sid in [102, 103]:
    row = conn.execute("SELECT id, 名称, 作用 FROM 技巧 WHERE id=?", (sid,)).fetchone()
    print(f"  #{row[0]} {row[1]}: {row[2][:150]}")
conn.close()
