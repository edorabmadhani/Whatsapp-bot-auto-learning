use laravel::db::AnyTransaction;

/// Persona CS per usaha (perintah pemilik 2026-12-05): satu baris per
/// usaha (usaha_id unik) yang memberi NAMA, KARAKTER, dan GAYA BAHASA
/// pada bot CS fungsi `balas` — persona mengatur suara bot, bukan
/// fakta (aturan grounding di prompt tetap menang). Tanpa baris
/// persona = fitur mati untuk usaha itu; prompt sistem kembali ke
/// perilaku lama (gaya_bahasa usaha / kalimat bawaan). Persona yang
/// sama otomatis dipakai Latihan/ujian karena CS latihan berjalan di
/// inti penjawab yang sama (`autoreply::putuskan_jawaban`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("persona", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("nama");
            table.text("karakter");
            table.text("gaya_bahasa");
            table.text("instruksi_wajib").nullable();
            table.text("larangan").nullable();
            table.timestamps();
            table.unique(["usaha_id"]);
        })
        .await
}
