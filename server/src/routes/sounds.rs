//! Os sons de entrada e saída de cada pessoa (`proto::sound`): enviar, voltar ao padrão e baixar.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use proto::{
    MySound, MySounds, SoundId, SoundKind, UserId, UserSounds,
    sound::{MAX_BYTES, check_pcm, clean_name, samples},
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    state::AppState,
    upload::Upload,
};

/// O pico de todo som guardado (metade da escala): um áudio estourado de propósito chega no
/// mesmo nível de um baixo.
const PEAK: f32 = 16_384.0;
/// E a energia média, no máximo: um som "quadrado" no pico ainda seria alto demais.
const MAX_RMS: f32 = 5_000.0;

/// Os sons de `user`, para o `VoiceState` e para o app.
pub async fn load(db: &PgPool, user: UserId) -> AppResult<UserSounds> {
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, kind FROM user_sounds WHERE user_id = $1")
            .bind(user.0)
            .fetch_all(db)
            .await?;
    let mut sounds = UserSounds::default();
    for (id, kind) in rows {
        if let Some(kind) = SoundKind::parse(&kind) {
            sounds.set(kind, Some(SoundId(id)));
        }
    }
    Ok(sounds)
}

/// Os seus sons com os nomes, para as Configurações.
async fn load_mine(db: &PgPool, user: UserId) -> AppResult<MySounds> {
    let rows: Vec<(Uuid, String, String)> =
        sqlx::query_as("SELECT id, kind, name FROM user_sounds WHERE user_id = $1")
            .bind(user.0)
            .fetch_all(db)
            .await?;
    let mut sounds = MySounds::default();
    for (id, kind, name) in rows {
        let sound = Some(MySound { id: SoundId(id), name });
        match SoundKind::parse(&kind) {
            Some(SoundKind::Join) => sounds.join = sound,
            Some(SoundKind::Leave) => sounds.leave = sound,
            None => {}
        }
    }
    Ok(sounds)
}

/// Guarda os ids novos para os eventos de voz e devolve os seus sons.
async fn changed(state: &AppState, user: UserId) -> AppResult<Json<MySounds>> {
    state.voice_states.set_sounds(user, load(&state.db, user).await?);
    Ok(Json(load_mine(&state.db, user).await?))
}

#[derive(Deserialize)]
pub struct UploadQuery {
    /// O nome do arquivo escolhido.
    #[serde(default)]
    name: String,
}

fn kind(raw: &str) -> AppResult<SoundKind> {
    SoundKind::parse(raw).ok_or(AppError::NotFound)
}

/// `GET /users/@me/sounds`
pub async fn mine(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<Json<MySounds>> {
    Ok(Json(load_mine(&state.db, user).await?))
}

/// `PUT /users/@me/sounds/{kind}`: o corpo é o PCM (ver `proto::sound`). Troca o anterior, com
/// um id novo.
pub async fn upload(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(raw): Path<String>,
    Query(query): Query<UploadQuery>,
    body: Upload,
) -> AppResult<Json<MySounds>> {
    let body = body.bytes;
    let kind = kind(&raw)?;
    state.limits.user_sound.check(user)?;
    check_pcm(&body, MAX_BYTES).map_err(AppError::Validation)?;
    sqlx::query(
        "INSERT INTO user_sounds (id, user_id, kind, name, pcm) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (user_id, kind)
         DO UPDATE SET id = EXCLUDED.id, name = EXCLUDED.name, pcm = EXCLUDED.pcm,
                       created_at = now()",
    )
    .bind(Uuid::now_v7())
    .bind(user.0)
    .bind(kind.as_str())
    .bind(clean_name(&query.name))
    .bind(normalize(&body))
    .execute(&state.db)
    .await?;
    changed(&state, user).await
}

/// `DELETE /users/@me/sounds/{kind}`: volta ao som padrão.
pub async fn reset(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(raw): Path<String>,
) -> AppResult<Json<MySounds>> {
    let kind = kind(&raw)?;
    sqlx::query("DELETE FROM user_sounds WHERE user_id = $1 AND kind = $2")
        .bind(user.0)
        .bind(kind.as_str())
        .execute(&state.db)
        .await?;
    changed(&state, user).await
}

/// `GET /user-sounds/{id}`: o PCM, só para o dono e para quem tem um servidor em comum com ele.
/// O id muda a cada troca, então a resposta não muda nunca.
pub async fn get(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    state.limits.download.check(user)?;
    let pcm: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT s.pcm FROM user_sounds s
         WHERE s.id = $1 AND (s.user_id = $2 OR EXISTS (
             SELECT 1 FROM guild_members a JOIN guild_members b ON a.guild_id = b.guild_id
             WHERE a.user_id = s.user_id AND b.user_id = $2))",
    )
    .bind(id)
    .bind(user.0)
    .fetch_optional(&state.db)
    .await?;
    Ok(audio_response(pcm.ok_or(AppError::NotFound)?))
}

/// O áudio de um som ou de uma música.
pub(super) fn audio_response(audio: Vec<u8>) -> Response {
    file_response("application/octet-stream", audio)
}

/// Um arquivo que veio de alguém e nunca muda para o mesmo endereço. Nenhum navegador o abre como
/// página, nem de outro site.
pub(super) fn file_response(content_type: &'static str, bytes: Vec<u8>) -> Response {
    let headers = [
        (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
        (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
        (header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox")),
        (header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment")),
        (header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=31536000, immutable")),
        (
            header::HeaderName::from_static("cross-origin-resource-policy"),
            HeaderValue::from_static("same-origin"),
        ),
    ];
    (headers, bytes).into_response()
}

/// Leva o pico a [`PEAK`] e limita a energia a [`MAX_RMS`].
pub(super) fn normalize(pcm: &[u8]) -> Vec<u8> {
    let values: Vec<f32> = samples(pcm).map(f32::from).collect();
    let peak = values.iter().fold(0.0_f32, |m, v| m.max(v.abs())).max(1.0);
    #[allow(clippy::cast_precision_loss)] // até 72 mil amostras
    let rms = (values.iter().map(|v| v * v).sum::<f32>() / values.len().max(1) as f32).sqrt();
    let gain = (PEAK / peak).min(MAX_RMS / rms.max(1.0));
    values
        .iter()
        .flat_map(|v| {
            #[allow(clippy::cast_possible_truncation)] // já limitado ao i16
            let out = (v * gain).clamp(-32_768.0, 32_767.0) as i16;
            out.to_le_bytes()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loud_and_quiet_sounds_end_at_the_same_level() {
        let square = |amp: i16| -> Vec<u8> {
            (0..2400).flat_map(|i| (if i % 2 == 0 { amp } else { -amp }).to_le_bytes()).collect()
        };
        for amp in [i16::MAX, 2000, 100] {
            let out: Vec<i16> = samples(&normalize(&square(amp))).collect();
            let peak = out.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!((4_900..=5_100).contains(&peak), "{amp} virou {peak}");
        }
        // Um estalo só, no meio do silêncio: a energia é baixa, e quem limita é o pico.
        let mut click = vec![0_u8; 4800];
        click[2400..2402].copy_from_slice(&1000_i16.to_le_bytes());
        let peak = samples(&normalize(&click)).map(i16::unsigned_abs).max().unwrap();
        assert_eq!(peak, 16_384);
    }
}
