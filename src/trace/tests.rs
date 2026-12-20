use super::*;

fn traces(tag: &str) -> (PathBuf, Traces) {
    let d = std::env::temp_dir().join(format!("drongo-trace-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let t = Traces::open(&d).unwrap();
    (d, t)
}

#[test]
fn control_files_say_started_or_stopped_and_trace_files_are_not_traces() {
    let (d, t) = traces("list");
    std::fs::write(d.join("NET"), "# a comment\n\nFrames\n").unwrap();
    std::fs::write(d.join("NET_42"), "trace lines").unwrap();
    std::fs::write(d.join("EXEC.old"), "trace lines").unwrap();
    let v = t.list();
    let names: Vec<(&str, bool)> = v.iter().map(|t| (t.name.as_str(), t.started)).collect();
    assert_eq!(names, [("COURIER", false), ("EXEC", false), ("NET", true)]);
    assert_eq!(v[2].comment.as_deref(), Some("Frames"));
    // Opening again keeps a started trace started.
    t.start(EXEC).unwrap();
    let t = Traces::open(&d).unwrap();
    assert!(t.on(EXEC) && !d.join("_EXEC").exists());
}

#[test]
fn delete_removes_a_traces_files_and_keeps_its_control_file() {
    let (d, t) = traces("delete");
    for f in ["EXEC_1", "EXEC.2", "EXECUTE_3", "COURIER_1"] {
        std::fs::write(d.join(f), "x").unwrap();
    }
    t.delete(EXEC).unwrap();
    assert!(!d.join("EXEC_1").exists() && !d.join("EXEC.2").exists());
    assert!(d.join("EXECUTE_3").exists() && d.join("COURIER_1").exists() && d.join("_EXEC").exists());
}

#[test]
fn a_stopped_trace_writes_nothing() {
    let (d, t) = traces("write");
    t.write(COURIER, "call");
    assert!(!d.join(format!("COURIER_{}", std::process::id())).exists());
    t.start(COURIER).unwrap();
    t.write(COURIER, "call");
    assert!(std::fs::read_to_string(d.join(format!("COURIER_{}", std::process::id()))).unwrap().ends_with(" call\n"));
}
