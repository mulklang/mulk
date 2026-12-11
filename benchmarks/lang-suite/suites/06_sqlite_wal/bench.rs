use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::ptr;
use std::time::Instant;

unsafe extern "C" {
    fn sqlite3_open(filename: *const c_char, ppDb: *mut *mut c_void) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_exec(db: *mut c_void, sql: *const c_char, cb: *const c_void, arg: *mut c_void, errmsg: *mut *mut c_char) -> c_int;
    fn sqlite3_prepare_v2(db: *mut c_void, zSql: *const c_char, nByte: c_int, ppStmt: *mut *mut c_void, pzTail: *mut *const c_char) -> c_int;
    fn sqlite3_step(pStmt: *mut c_void) -> c_int;
    fn sqlite3_reset(pStmt: *mut c_void) -> c_int;
    fn sqlite3_finalize(pStmt: *mut c_void) -> c_int;
    fn sqlite3_bind_text(pStmt: *mut c_void, idx: c_int, val: *const c_char, n: c_int, d: isize) -> c_int;
    fn sqlite3_bind_int64(pStmt: *mut c_void, idx: c_int, val: i64) -> c_int;
    fn sqlite3_column_int64(pStmt: *mut c_void, iCol: c_int) -> i64;
    fn sqlite3_column_text(pStmt: *mut c_void, iCol: c_int) -> *const c_char;
}

fn main() {
    let path = "/tmp/mulk_bench_sq3_rs.db";
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file("/tmp/mulk_bench_sq3_rs.db-wal");
    let _ = std::fs::remove_file("/tmp/mulk_bench_sq3_rs.db-shm");

    let keys: Vec<CString> = (0..20).map(|i| CString::new(format!("k{i}")).unwrap()).collect();
    let tbl = CString::new("items").unwrap();
    let pval = CString::new("payload_val").unwrap();

    let t0 = Instant::now();
    let mut total = 0i64;
    unsafe {
        let mut db: *mut c_void = ptr::null_mut();
        let cpath = CString::new(path).unwrap();
        assert_eq!(sqlite3_open(cpath.as_ptr(), &mut db), 0);
        for s in [
            "CREATE TABLE IF NOT EXISTS _mulk_kv (tbl TEXT NOT NULL, col_key TEXT NOT NULL, col_val TEXT NOT NULL, amount INTEGER NOT NULL DEFAULT 0);",
            "PRAGMA journal_mode=WAL;",
            "PRAGMA synchronous=NORMAL;",
            "CREATE INDEX IF NOT EXISTS idx_kv_key ON _mulk_kv(tbl, col_key);",
            "BEGIN;",
        ] {
            let cs = CString::new(s).unwrap();
            sqlite3_exec(db, cs.as_ptr(), ptr::null(), ptr::null_mut(), ptr::null_mut());
        }
        let mut ins: *mut c_void = ptr::null_mut();
        let ins_sql = CString::new("INSERT INTO _mulk_kv (tbl, col_key, col_val, amount) VALUES (?1, ?2, ?3, ?4);").unwrap();
        sqlite3_prepare_v2(db, ins_sql.as_ptr(), -1, &mut ins, ptr::null_mut());
        for i in 0..100000i64 {
            sqlite3_reset(ins);
            sqlite3_bind_text(ins, 1, tbl.as_ptr(), -1, 0);
            sqlite3_bind_text(ins, 2, keys[(i % 20) as usize].as_ptr(), -1, 0);
            sqlite3_bind_text(ins, 3, pval.as_ptr(), -1, 0);
            sqlite3_bind_int64(ins, 4, i);
            sqlite3_step(ins);
        }
        sqlite3_finalize(ins);
        let cmt = CString::new("COMMIT;").unwrap();
        sqlite3_exec(db, cmt.as_ptr(), ptr::null(), ptr::null_mut(), ptr::null_mut());

        let mut cnt_st: *mut c_void = ptr::null_mut();
        let cnt_sql = CString::new("SELECT COUNT(*) FROM _mulk_kv WHERE tbl = ?1;").unwrap();
        sqlite3_prepare_v2(db, cnt_sql.as_ptr(), -1, &mut cnt_st, ptr::null_mut());
        sqlite3_bind_text(cnt_st, 1, tbl.as_ptr(), -1, 0);
        let cnt = if sqlite3_step(cnt_st) == 100 { sqlite3_column_int64(cnt_st, 0) } else { 0 };
        sqlite3_finalize(cnt_st);

        let mut sel: *mut c_void = ptr::null_mut();
        let sel_sql = CString::new("SELECT col_val FROM _mulk_kv WHERE tbl = ?1 AND col_key = ?2 ORDER BY rowid DESC LIMIT 1;").unwrap();
        sqlite3_prepare_v2(db, sel_sql.as_ptr(), -1, &mut sel, ptr::null_mut());
        let mut hits = 0i64;
        for q in 0..50000usize {
            sqlite3_reset(sel);
            sqlite3_bind_text(sel, 1, tbl.as_ptr(), -1, 0);
            sqlite3_bind_text(sel, 2, keys[q % 20].as_ptr(), -1, 0);
            if sqlite3_step(sel) == 100 {
                let p = sqlite3_column_text(sel, 0);
                if !p.is_null() && CStr::from_ptr(p).to_str() == Ok("payload_val") {
                    hits += 1;
                }
            }
        }
        sqlite3_finalize(sel);
        sqlite3_close(db);
        total = cnt + hits;
    }
    let dt = t0.elapsed().as_nanos() as u64;
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file("/tmp/mulk_bench_sq3_rs.db-wal");
    let _ = std::fs::remove_file("/tmp/mulk_bench_sq3_rs.db-shm");

    let ops = (total as f64) * 1e9 / (dt.max(1) as f64);
    println!("BENCH ns={dt} val={ops:.1} unit=ops/s sum={total}");
}
