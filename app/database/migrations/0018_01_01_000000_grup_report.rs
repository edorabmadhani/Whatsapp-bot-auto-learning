use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("grup", |table| {
            table.id();
            table.foreign_id("nomor_id").references("nomor").cascade_on_delete();
            table.foreign_id("usaha_id").nullable().references("usaha").null_on_delete();
            table.string("jid");
            table.string("nama");
            table.boolean("direkam").default(false);
            table.string("jam_terbit").nullable();
            table.text("template_report").nullable();
            table.string("gaya_bahasa").nullable();
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
            table.unique(["nomor_id", "jid"]);
        })
        .await?;
    tx.schema()
        .create("pesan_grup", |table| {
            table.id();
            table.foreign_id("grup_id").references("grup").cascade_on_delete();
            table.string("pengirim");
            table.string("nama_pengirim").nullable();
            table.text("isi").nullable();
            table.string("id_eksternal").nullable();
            table.timestamp("waktu");
            table.timestamps();
            table.unique(["grup_id", "id_eksternal"]);
        })
        .await?;
    tx.schema()
        .create("report_grup", |table| {
            table.id();
            table.foreign_id("grup_id").references("grup").cascade_on_delete();
            table.timestamp("periode_mulai");
            table.timestamp("periode_selesai");
            table.text("isi");
            table.string("status").default("draf");
            table.timestamp("dibuat_pada");
            table.timestamp("disetujui_pada").nullable();
            table.timestamp("dikirim_pada").nullable();
            table.text("galat").nullable();
            table.timestamps();
        })
        .await
}
