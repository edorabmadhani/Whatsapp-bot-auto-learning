mod inspire;
pub mod kirim_sinkron;
pub mod masuk_tautan;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("kirim:sinkron").every_five_minutes().without_overlapping();
}
