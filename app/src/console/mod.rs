mod inspire;
pub mod kirim_sinkron;
pub mod latihan_jadwal;
pub mod log_pangkas;
pub mod masuk_tautan;
pub mod pengingat;
pub mod report_terbit;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule
        .command("kirim:sinkron")
        .every_five_minutes()
        .without_overlapping();
    schedule.command("report:terbit").every_minute().without_overlapping();
    schedule.command("log:pangkas").daily().without_overlapping();
    schedule.command("pengingat:sapu").daily().without_overlapping();
    schedule.command("latihan:jadwal").every_minute().without_overlapping();
}
