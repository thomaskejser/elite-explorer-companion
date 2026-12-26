import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent.parent))
from common.db import (check_references, connect, merge_counts, prepare_table, report_merge,
                       run_sql_file, table_count, transform_file)

HERE = pathlib.Path(__file__).resolve().parent
TABLE = "exobio_region_variant"


def load(con):
    before = prepare_table(con, TABLE, "staging.canonn_codex_event + main.exobio_variant + transform.exobio_body")
    if not con.execute("""SELECT count(*) FROM duckdb_tables()
                          WHERE schema_name = 'transform' AND table_name = 'exobio_body'""").fetchone()[0]:
        sys.exit("transform.exobio_body does not exist -- run python etl/exobio_odds/refresh.py first")
    if not table_count(con, "exobio_variant"):
        sys.exit("main.exobio_variant is empty -- run python etl/exobio_variant/refresh.py")

    print("\ncounting each region's variants and predicting the unrecorded...", flush=True)
    run_sql_file(con, transform_file(TABLE))

    inserted, updated = merge_counts(con, HERE / "counts.sql")
    run_sql_file(con, HERE / "load.sql")
    orphans = ["/".join(str(c) for c in r)
               for r in run_sql_file(con, HERE / "orphans.sql").fetchall()]
    after = table_count(con, TABLE)
    report_merge(TABLE, before, after, inserted, updated, orphans)

    print("\nreferential integrity:")
    check_references(con, TABLE)

    print(f"\n  {'region':<30}{'recorded':>10}{'predicted':>11}")
    for r in con.execute(f"""SELECT r.region, count(*) FILTER (v.bodies > 0), count(*) FILTER (v.bodies = 0)
                             FROM {TABLE} v JOIN region r USING (region_id)
                             GROUP BY 1 ORDER BY 1""").fetchall():
        print(f"  {r[0]:<30}{r[1]:>10,}{r[2]:>11,}")
    return after


def main():
    con = connect()
    try:
        load(con)
    finally:
        con.close()
    print("DONE_LOAD_EXOBIO_REGION_VARIANT")


if __name__ == "__main__":
    from common.runlog import start
    start()
    main()
