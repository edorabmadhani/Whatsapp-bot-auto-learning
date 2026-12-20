use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;

use crate::http::handlers::masuk;
use crate::models::{TautanMasuk, User};

pub async fn buka(
    Params(nonce): Params<String>,
    auth: Auth<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(request.has_valid_signature(), 403)?;

    let Some(mut tautan) = TautanMasuk::first_where(TautanMasuk::nonce.eq(nonce.as_str())).await?
    else {
        return Err(laravel::abort(404));
    };

    if tautan.dipakai_pada.is_some() || laravel::now().timestamp() > tautan.kedaluwarsa_pada {
        return Err(laravel::abort(403));
    }

    let Some(email) = masuk::email_superadmin_pertama() else {
        return Err(laravel::abort(403));
    };

    let Some(user) = User::first_where(User::email.eq(email.as_str())).await? else {
        return Err(laravel::abort(403));
    };

    update!(tautan { dipakai_pada: laravel::now() }).await?;
    auth.login(&user).remember(true).await?;

    Ok(Redirect::to("/"))
}
