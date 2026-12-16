use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

const PERIOD: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Default)]
pub(super) struct Counts {
    pub(super) checks: u64,
    pub(super) consistent: u64,
    pub(super) steps: u64,
    pub(super) exact: u64,
}

impl Counts {
    fn add(self, other: Self) -> Self {
        Self {
            checks: self.checks + other.checks,
            consistent: self.consistent + other.consistent,
            steps: self.steps + other.steps,
            exact: self.exact + other.exact,
        }
    }

    pub(super) fn from_summary(value: &Value) -> Self {
        let fields = value["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|group| group["fields"].as_array().into_iter().flatten());
        let mut counts = Self::default();
        for field in fields {
            counts.checks += field["attempts"].as_u64().unwrap_or_default();
            counts.consistent += field["consistent"].as_u64().unwrap_or_default();
        }
        counts.steps = value["tangent"]["accepted_steps"]
            .as_u64()
            .unwrap_or_default();
        counts.exact = value["exact_sieve_hits"].as_u64().unwrap_or_default();
        counts
    }
}

struct Publisher {
    path: PathBuf,
    id: String,
}

struct Live {
    lanes: [Counts; 16],
    last: Instant,
}

pub(super) struct Telemetry {
    publisher: Publisher,
    wave: u64,
    last_wave: u64,
    completed: usize,
    baseline: Counts,
    live: Mutex<Live>,
}

impl Telemetry {
    pub(super) fn open(scratch: &Path, wave: &str) -> Option<Self> {
        match Self::load(scratch, wave) {
            Ok(telemetry) => telemetry,
            Err(error) => {
                eprintln!("M87 telemetry disabled for {wave}: {error}");
                None
            }
        }
    }

    fn load(scratch: &Path, wave: &str) -> io::Result<Option<Self>> {
        let raw = match fs::read(scratch.join("mv-telemetry.json")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let config: Value = serde_json::from_slice(&raw)?;
        let wave = wave_number(wave).ok_or_else(|| invalid("invalid wave name"))?;
        let last_wave = config["last_wave"]
            .as_u64()
            .filter(|n| *n >= wave)
            .ok_or_else(|| invalid("invalid last_wave"))?;
        let id = string(&config, "experiment_id")?;
        if !valid_id(id) {
            return Err(invalid("invalid experiment_id"));
        }
        let spool = Path::new(string(&config, "spool")?);
        if !spool.is_absolute() || !spool.is_dir() {
            return Err(invalid("spool must be an existing absolute directory"));
        }

        let checkpoints = match fs::read_to_string(string(&config, "checkpoint_log")?) {
            Ok(contents) => contents,
            Err(error) if wave == 1 && error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };
        let mut waves = BTreeMap::new();
        for line in checkpoints
            .split_inclusive('\n')
            .filter(|line| line.ends_with('\n'))
        {
            let value: Value = serde_json::from_str(line)?;
            let previous = wave_number(string(&value, "wave")?)
                .ok_or_else(|| invalid("invalid checkpoint wave"))?;
            if previous < wave {
                waves.insert(previous, Counts::from_summary(&value));
            }
        }
        let baseline = waves.values().copied().fold(Counts::default(), Counts::add);
        let publisher = Publisher {
            path: spool.join(id),
            id: id.into(),
        };
        publisher.prepare(last_wave)?;
        Ok(Some(Self {
            publisher,
            wave,
            last_wave,
            completed: waves.len(),
            baseline,
            live: Mutex::new(Live {
                lanes: [Counts::default(); 16],
                last: Instant::now(),
            }),
        }))
    }

    pub(super) fn start(&self) {
        self.emit(self.completed, Counts::default(), "running");
    }

    pub(super) fn update(&self, worker: usize, counts: Counts) {
        let snapshot = {
            let mut live = self.live.lock().unwrap();
            live.lanes[worker] = counts;
            if live.last.elapsed() < PERIOD {
                return;
            }
            live.last = Instant::now();
            live.lanes.into_iter().fold(Counts::default(), Counts::add)
        };
        self.emit(self.completed, snapshot, "running");
    }

    pub(super) fn finish(&self, counts: Counts, stop_after_record: bool) {
        let status = if self.wave == self.last_wave || stop_after_record {
            "completed"
        } else {
            "running"
        };
        self.emit(self.completed + 1, counts, status);
    }

    fn emit(&self, completed: usize, counts: Counts, status: &str) {
        if let Err(error) =
            self.publisher
                .sample(self.wave, completed, self.baseline.add(counts), status)
        {
            eprintln!("M87 telemetry sample: {error}");
        }
    }
}

impl Publisher {
    fn prepare(&self, last_wave: u64) -> io::Result<()> {
        let definitions = self.path.join("definitions");
        fs::create_dir_all(&definitions)?;
        fs::create_dir_all(self.path.join("pending"))?;
        File::open(&self.path)?.sync_all()?;
        File::open(self.path.parent().unwrap())?.sync_all()?;
        let path = definitions.join("00000001.json");
        let value = definition(&self.id, last_wave);
        if path.exists() {
            if serde_json::from_slice::<Value>(&fs::read(path)?)? != value {
                return Err(invalid("existing telemetry definition differs"));
            }
            return Ok(());
        }
        publish(&path, &value)
    }

    fn sample(&self, wave: u64, completed: usize, counts: Counts, status: &str) -> io::Result<()> {
        let id = random_id()?;
        let time =
            DateTime::<Utc>::from(SystemTime::now()).to_rfc3339_opts(SecondsFormat::Millis, true);
        let value = json!({
            "protocol_version":1,"experiment_id":self.id,"measurement_id":id,
            "definition_version":1,"observed_at":time,"status":status,
            "datasets":{"progress":[{"time":time,"wave":wave,"waves_done":completed,
                "field_checks":counts.checks,"compatible":counts.consistent,
                "tangent_steps":counts.steps,"exact_hits":counts.exact}]}
        });
        publish(
            &self.path.join("pending").join(format!("{id}.json")),
            &value,
        )
    }
}

fn definition(id: &str, last_wave: u64) -> Value {
    let count =
        |id, label| json!({"id":id,"label":label,"type":"integer","domain":"discrete","min":0});
    let kpi = |field, title| json!({"id":field,"title":title,"kind":"kpi","datasets":["progress"],"field":field,"reduce":"last"});
    let chart = |id, field, title| {
        json!({"id":id,"title":title,"kind":"chart","datasets":["progress"],
         "option":{"xAxis":{"type":"time"},"yAxis":{"type":"value","min":0,"minInterval":1},
                   "series":[{"type":"line","name":title,"symbolSize":4,"encode":{"x":"time","y":field}}]}})
    };
    json!({
        "protocol_version":1,"experiment_id":id,"version":1,"title":"Octonion rank 24 · M87 arithmetic",
        "description":"Live worker counters plus completed wave checkpoints. Exact sieve hits are search diagnostics. The final status describes arithmetic search.",
        "datasets":[{"id":"progress","mode":"append","dimensions":[
            {"id":"time","type":"time","domain":"temporal"},
            count("wave","Wave"),count("waves_done","Completed waves"),
            count("field_checks","Field checks"),count("compatible","Compatible field systems"),
            count("tangent_steps","Accepted tangent steps"),count("exact_hits","Exact sieve hits")
        ]}],
        "widgets":[
            kpi("wave",json!("Wave")),
            kpi("waves_done",json!(format!("Completed waves (of {last_wave})"))),
            kpi("compatible",json!("Compatible field systems")),
            kpi("exact_hits",json!("Exact sieve hits")),
            chart("checks","field_checks","Field checks"),
            chart("steps","tangent_steps","Accepted tangent steps"),
            chart("compatibility","compatible","Compatible field systems"),
            chart("sieve","exact_hits","Exact sieve hits")
        ],
        "layout":[{"title":"M87 arithmetic","panels":[
            {"title":"Progress","columns":4,"widgets":["wave","waves_done","compatible","exact_hits"]},
            {"title":"Search activity","columns":2,"widgets":["checks","steps","compatibility","sieve"]}
        ]}]
    })
}

fn wave_number(name: &str) -> Option<u64> {
    name.strip_prefix("wave")?.parse().ok()
}

fn string<'a>(value: &'a Value, key: &str) -> io::Result<&'a str> {
    value[key]
        .as_str()
        .ok_or_else(|| invalid(format!("missing string {key}")))
}

fn valid_id(id: &str) -> bool {
    (1..=80).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn random_id() -> io::Result<String> {
    let id = fs::read_to_string("/proc/sys/kernel/random/uuid")?
        .trim()
        .to_owned();
    if valid_id(&id) {
        Ok(id)
    } else {
        Err(invalid("invalid random identifier"))
    }
}

fn publish(path: &Path, value: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > 1024 * 1024 {
        return Err(invalid("telemetry document exceeds 1 MiB"));
    }
    let dir = path.parent().unwrap();
    let temporary = dir.join(format!(".m87-{}.pending", random_id()?));
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::hard_link(&temporary, path)?;
        File::open(dir)?.sync_all()
    })();
    let _ = fs::remove_file(temporary);
    result
}
