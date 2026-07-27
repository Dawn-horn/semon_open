import sqlite3
for db_name in ["生灵参考.db", "生灵.db", "用户.db"]:
    conn = sqlite3.connect(f"data/{db_name}")
    tables = [t[0] for t in conn.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()]
    if "技巧" not in tables:
        print(f"{db_name}: no skill table - OK")
        conn.close()
        continue
    found = False
    for col in [c[1] for c in conn.execute("PRAGMA table_info(技巧)").fetchall()]:
        count = conn.execute(f"SELECT count(*) FROM 技巧 WHERE CAST({col} AS TEXT) LIKE '%能力列表%'").fetchone()[0]
        if count > 0:
            print(f"{db_name}.{col}: {count} remaining - FAIL")
            found = True
            break
    if not found:
        print(f"{db_name}: 0 remaining - OK")
    conn.close()
