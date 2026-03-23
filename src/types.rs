pub enum ToUi {
    Frame(Vec<u8>, i32, i32),
    Preview(Vec<u8>, i32, i32),
    Progress(f64, f64),
    Status(String),
    Ended,
    Error(String),
}

pub enum ToWorker {
    PlayPause,
    Volume(f64),
    Seek(f64),
    Stop,
}
