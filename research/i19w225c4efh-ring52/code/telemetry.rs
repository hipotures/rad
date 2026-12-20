use serde_json::{Value, json};
use std::{fs, io::Write, path::PathBuf, process::Command};
pub struct Run {
    dir: PathBuf,
    id: String,
}
fn uuid() -> String {
    fs::read_to_string("/proc/sys/kernel/random/uuid")
        .unwrap()
        .trim()
        .into()
}
fn publish(dir: PathBuf, name: &str, v: Value) {
    fs::create_dir_all(&dir).unwrap();
    let tmp = dir.join(uuid());
    let mut f = fs::File::create_new(&tmp).unwrap();
    write!(f, "{v}").unwrap();
    f.flush().unwrap();
    f.sync_all().unwrap();
    let dest = dir.join(format!("{name}.json"));
    assert!(!dest.exists());
    fs::rename(tmp, dest).unwrap();
    fs::File::open(dir).unwrap().sync_all().unwrap();
}
impl Run {
    pub fn new() -> Self {
        Self::with_definition(include_str!("definition.json"))
    }
    pub fn with_definition(template: &str) -> Self {
        let start = std::time::Instant::now();
        let id = format!("ring52-{}", uuid());
        let dir = PathBuf::from(std::env::var_os("MV_SPOOL").expect("set MV_SPOOL")).join(&id);
        fs::create_dir(&dir).unwrap();
        eprintln!("{}", dir.display());
        let mut def: Value = serde_json::from_str(template).unwrap();
        def["experiment_id"] = json!(id);
        publish(dir.join("definitions"), "00000001", def);
        eprintln!("Definition {:?}", start.elapsed());
        Self { dir, id }
    }
    pub fn finish(&self, rows: &[Value]) {
        let start = std::time::Instant::now();
        let time = Command::new("date")
            .args(["-u", "+%FT%T.%3NZ"])
            .output()
            .unwrap();
        let mid = uuid();
        publish(
            self.dir.join("pending"),
            &mid,
            json!({"protocol_version":1,"experiment_id":self.id,"definition_version":1,"measurement_id":mid,"observed_at":String::from_utf8(time.stdout).unwrap().trim(),"status":"completed","datasets":{"legs":rows}}),
        );
        eprintln!("Measurement {:?}", start.elapsed());
    }
}
