use std::io::{Read, Write};
pub(crate) trait Control {
    fn status(&mut self) -> Result<Option<bool>, String>;
    fn stop(&mut self);
}
pub(crate) struct Process {
    pub input: Option<Box<dyn Write + Send>>,
    pub output: Option<Box<dyn Read + Send>>,
    pub control: Box<dyn Control>,
}
impl Drop for Process {
    fn drop(&mut self) {
        self.control.stop();
    }
}
