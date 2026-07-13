use crate::types::Data;
use serde::Serialize;
use serde_json::{Value, json};
use std::error::Error;
use std::fs::File;
use std::io::Write;

/// Estructura del resultado final para serialización JSON
#[derive(Serialize)]
struct FinalResult {
    /// Los 3 juegos con más reseñas y sus estadísticas
    top_games: Vec<Value>,
    /// Los 3 idiomas con más reseñas y sus estadísticas
    top_languages: Vec<Value>,
}

/// Estructura para la información de un juego en el resultado
#[derive(Serialize)]
struct GameInfo {
    /// Nombre del juego
    game: String,
    /// Cantidad total de reseñas
    review_count: i32,
    /// Los 3 idiomas más usados en las reseñas de este juego
    languages: Vec<Value>,
}

/// Estructura para la información de un idioma dentro de un juego
#[derive(Serialize)]
struct LanguageInfo {
    /// Nombre del idioma
    language: String,
    /// Cantidad de reseñas en este idioma
    review_count: i32,
    /// La mejor reseña en este idioma (con más votos)
    top_review: String,
    /// Cantidad de votos de la mejor reseña
    top_review_votes: i32,
}

/// Estructura para la información de un idioma en el resultado global
#[derive(Serialize)]
struct TopLanguageInfo {
    /// Nombre del idioma
    language: String,
    /// Cantidad total de reseñas en este idioma
    review_count: i32,
    /// Las 10 mejores reseñas en este idioma
    top_reviews: Vec<Value>,
}

/// Estructura para la información de una reseña
#[derive(Serialize)]
struct ReviewInfo {
    /// Texto de la reseña
    review: String,
    /// Cantidad de votos de la reseña
    votes: i32,
}

/// Crea y escribe el archivo JSON de resultados
///
/// Genera la estructura final del reporte con los mejores juegos e idiomas
/// y escribe el resultado en formato JSON embellecido.
///
/// # Argumentos
///
/// * `result` - Los datos procesados a incluir en el resultado
///
/// # Retorno
///
/// `Ok(())` si se escribió correctamente el archivo, o un error en caso contrario
///
pub fn create_result_json_file(result: Data, output_filename: &str) -> Result<(), Box<dyn Error>> {
    let top_games = get_top_games(&result);
    let top_languages = get_top_languages(&result);

    let final_result = FinalResult {
        top_games,
        top_languages,
    };

    let mut file = File::create(output_filename)?;
    file.write_all(serde_json::to_string_pretty(&final_result)?.as_bytes())?;

    Ok(())
}

/// Obtiene los 3 juegos con más reseñas y sus estadísticas
///
/// # Argumentos
///
/// * `result` - Los datos procesados de donde extraer la información
///
/// # Retorno
///
/// Vector con información de los 3 juegos con más reseñas
fn get_top_games(result: &Data) -> Vec<Value> {
    let mut sorted_games: Vec<_> = result.by_game.iter().collect();
    sorted_games.sort_by_key(|b| std::cmp::Reverse(b.1.0));

    sorted_games
        .iter()
        .take(3)
        .map(|(game, (total_review_count, languages))| {
            let mut sorted_languages: Vec<_> = languages.iter().collect();
            sorted_languages.sort_by_key(|b| std::cmp::Reverse(b.1.0));

            let top_languages = sorted_languages
                .iter()
                .take(3)
                .map(|(language, (review_count, review))| {
                    json!(LanguageInfo {
                        language: language.to_string(),
                        review_count: *review_count,
                        top_review: review.text.to_string(),
                        top_review_votes: review.votes,
                    })
                })
                .collect();

            json!(GameInfo {
                game: game.to_string(),
                review_count: *total_review_count,
                languages: top_languages,
            })
        })
        .collect()
}

/// Obtiene los 3 idiomas con más reseñas y sus estadísticas
///
/// # Argumentos
///
/// * `result` - Los datos procesados de donde extraer la información
///
/// # Retorno
///
/// Vector con información de los 3 idiomas con más reseñas
fn get_top_languages(result: &Data) -> Vec<Value> {
    let mut sorted_languages: Vec<_> = result.by_language.iter().collect();
    sorted_languages.sort_by_key(|b| std::cmp::Reverse(b.1.0));

    sorted_languages
        .iter()
        .take(3)
        .map(|(language, (total_review_count, heap))| {
            let mut reviews: Vec<_> = heap.iter().collect();
            reviews.sort_by_key(|b| std::cmp::Reverse(b.votes));

            let top_reviews: Vec<Value> = reviews
                .iter()
                .take(10)
                .map(|review| {
                    json!(ReviewInfo {
                        review: review.text.to_string(),
                        votes: review.votes,
                    })
                })
                .collect();

            json!(TopLanguageInfo {
                language: language.to_string(),
                review_count: *total_review_count,
                top_reviews,
            })
        })
        .collect()
}
