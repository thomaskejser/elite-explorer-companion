import sys, pathlib
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent.parent))
from common.db import (connect, merge_counts, prepare_table, report_merge,
                       run_sql_file, table_count, transform_file)

HERE = pathlib.Path(__file__).resolve().parent
TABLE = "exobio_variant"


def load(con):
    before = prepare_table(con, TABLE, "staging.canonn_codex_event + main.exobio_species + main.system_body")
    if not con.execute("""SELECT count(*) FROM duckdb_tables()
                          WHERE schema_name = 'transform' AND table_name = 'exobio_body'""").fetchone()[0]:
        sys.exit("transform.exobio_body does not exist -- run python etl/exobio_odds/refresh.py first")
    if not table_count(con, "exobio_species"):
        sys.exit("main.exobio_species is empty -- run python etl/exobio_species/refresh.py")

    print("\nreading what decides each variant's colour...", flush=True)
    run_sql_file(con, transform_file(TABLE))

    inserted, updated = merge_counts(con, HERE / "counts.sql")
    run_sql_file(con, HERE / "load.sql")
    orphans = ["/".join(str(c) for c in r)
               for r in run_sql_file(con, HERE / "orphans.sql").fetchall()]
    after = table_count(con, TABLE)
    report_merge(TABLE, before, after, inserted, updated, orphans)

    print(f"\n  {'decided by':<12}{'species':>9}{'variants':>10}{'bodies':>12}")
    for r in con.execute(f"""SELECT decided_by, count(DISTINCT species), count(*), sum(bodies)
                             FROM {TABLE} GROUP BY 1 ORDER BY 4 DESC""").fetchall():
        print(f"  {r[0]:<12}{r[1]:>9,}{r[2]:>10,}{r[3]:>12,}")
    return after


def main():
    con = connect()
    try:
        load(con)
    finally:
        con.close()
    print("DONE_LOAD_EXOBIO_VARIANT")


if __name__ == "__main__":
    from common.runlog import start
    start()
    main()
