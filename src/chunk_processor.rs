use std::collections::{BinaryHeap, HashMap};
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::str;

use crate::types::{Chunk, ColumnIndexes, Data, Review};
use csv::{ByteRecord, ReaderBuilder};
use rayon::prelude::*;

const READER_CAPACITY: usize = 1024 * 1024;
const CANT_RECORDS_TO_READ: usize = 1000;

/// Procesa un chunk del archivo CSV, extrayendo y analizando los datos
///
/// Lee un segmento específico del archivo CSV y lo procesa para extraer
/// estadísticas de reseñas por juego e idioma.
///
/// # Argumentos
///
/// * `path` - Ruta al archivo CSV
/// * `chunk` - Definición del segmento (chunk) a procesar
/// * `colum_index` - Índices de las columnas relevantes en el CSV
///
/// # Retorno
///
/// Datos procesados del chunk o un error si ocurre algún problema
pub fn handle_csv_chunk(
    path: &str,
    chunk: &Chunk,
    colum_index: &ColumnIndexes,
) -> Result<Data, Box<dyn Error>> {
    let file = File::open(Path::new(path))?;
    let mut reader = BufReader::with_capacity(READER_CAPACITY, file);

    reader.seek(SeekFrom::Start(chunk.start))?;
    let seek_position = reader.stream_position()?;

    if seek_position >= chunk.end {
        return Ok(Data::default());
    }

    let bytes_to_read = chunk.end - seek_position;
    let limited_reader = reader.take(bytes_to_read);

    let mut csv_reader = ReaderBuilder::new()
        .has_headers(chunk.is_first)
        .flexible(true)
        .terminator(csv::Terminator::CRLF)
        .from_reader(limited_reader);

    let mut total_data = Data::default();

    let mut buffer: Vec<ByteRecord> = Vec::with_capacity(CANT_RECORDS_TO_READ);

    for result in csv_reader.byte_records() {
        let record = result?;
        buffer.push(record);

        if buffer.len() >= CANT_RECORDS_TO_READ {
            let partial_data = collect_data_from_records(&buffer, colum_index);
            total_data = merge_data(total_data, partial_data);
            buffer.clear();
        }
    }

    if !buffer.is_empty() {
        let partial_data = collect_data_from_records(&buffer, colum_index);
        total_data = merge_data(total_data, partial_data);
    }

    Ok(total_data)
}

/// Procesa un conjunto de registros CSV en paralelo
///
/// Divide los registros entre múltiples hilos para procesamiento paralelo
/// y luego combina los resultados.
///
/// # Argumentos
///
/// * `records` - Registros CSV a procesar
/// * `column_indexes` - Índices de las columnas relevantes
///
/// # Retorno
///
/// Datos agregados de todos los registros procesados
pub fn collect_data_from_records(records: &[ByteRecord], column_indexes: &ColumnIndexes) -> Data {
    const WORKER_RECORDS_TO_WORK: usize = CANT_RECORDS_TO_READ / 3;
    records
        .par_iter()
        .with_min_len(WORKER_RECORDS_TO_WORK)
        .map(|record| {
            let mut acc_data = Data::default();

            process_record(record, &mut acc_data, column_indexes);
            acc_data
        })
        .reduce(Data::default, merge_data)
}

/// Procesa un registro CSV individual y actualiza las estructuras de datos parciales
///
/// Extrae información relevante de un registro CSV y actualiza las estadísticas
/// por juego e idioma.
///
/// # Argumentos
///
/// * `record` - Registro CSV a procesar
/// * `acc_data` - Estructura de datos a actualizar
/// * `column_indexes` - Índices de las columnas relevantes
pub fn process_record(record: &ByteRecord, acc_data: &mut Data, column_indexes: &ColumnIndexes) {
    let game_bytes = record.get(column_indexes.app_name).unwrap_or(b"");
    let review_bytes = record.get(column_indexes.review).unwrap_or(b"");
    let language_bytes = record.get(column_indexes.language).unwrap_or(b"");
    let votes_bytes = record.get(column_indexes.votes_helpful).unwrap_or(b"0");

    let game = String::from_utf8_lossy(game_bytes).to_string();
    let review = String::from_utf8_lossy(review_bytes).to_string();
    let language = String::from_utf8_lossy(language_bytes).to_string();

    let votes = String::from_utf8_lossy(votes_bytes)
        .parse::<i32>()
        .unwrap_or(0);

    act_game_data(acc_data, &game, &language, &review, votes);
    act_language_data(acc_data, &language, &review, votes);
}

/// Actualiza los datos por juego
///
/// Registra una reseña en las estadísticas por juego, manteniendo
/// la mejor reseña por idioma para cada juego.
///
/// # Argumentos
///
/// * `general_data` - Datos a actualizar
/// * `game` - Nombre del juego
/// * `language` - Idioma de la reseña
/// * `review` - Texto de la reseña
/// * `review_votes` - Cantidad de votos de la reseña
pub fn act_game_data(
    general_data: &mut Data,
    game: &str,
    language: &str,
    review: &str,
    review_votes: i32,
) {
    let game_data_entry = general_data
        .by_game
        .entry(game.to_owned())
        .or_insert_with(|| (0, HashMap::new()));

    game_data_entry.0 += 1;

    let entry_review_game_language = game_data_entry
        .1
        .entry(language.to_owned())
        .or_insert_with(|| (0, Review::default()));

    entry_review_game_language.0 += 1;

    if review_votes > entry_review_game_language.1.votes {
        entry_review_game_language.1 = Review {
            votes: review_votes,
            text: review.to_owned(),
        };
    }
}

/// Actualiza los datos por idioma
///
/// Registra una reseña en las estadísticas por idioma, manteniendo
/// las 10 mejores reseñas para cada idioma.
///
/// # Argumentos
///
/// * `datos` - Datos a actualizar
/// * `language` - Idioma de la reseña
/// * `review` - Texto de la reseña
/// * `votes` - Cantidad de votos de la reseña
pub fn act_language_data(datos: &mut Data, language: &str, review: &str, votes: i32) {
    let language_entry = datos
        .by_language
        .entry(language.to_owned())
        .or_insert_with(|| (0, BinaryHeap::new()));

    language_entry.0 += 1;

    if language_entry.1.len() < 10 || votes > language_entry.1.peek().unwrap().votes {
        language_entry.1.push(Review {
            votes,
            text: review.to_string(),
        });

        if language_entry.1.len() > 10 {
            language_entry.1.pop();
        }
    }
}

/// Combina dos estructuras de datos parciales en una sola
///
/// Fusiona las estadísticas de dos conjuntos de datos, tanto por juego como por idioma.
///
/// # Argumentos
///
/// * `acc` - Datos donde quedara el resultado
/// * `data_to_merge` - Nuevos datos a combinar
///
/// # Retorno
///
/// La estructura de datos combinada
pub fn merge_data(mut acc: Data, data_to_merge: Data) -> Data {
    merge_data_by_game(&mut acc, &data_to_merge);
    merge_data_by_language(&mut acc, &data_to_merge);
    acc
}

/// Combina datos por juego entre dos estructuras de datos parciales
///
/// Fusiona las estadísticas de juegos, manteniendo la mejor reseña por idioma para cada juego.
///
/// # Argumentos
///
/// * `acc` - Datos acumulados a actualizar
/// * `additional_data` - Nuevos datos a combinar
pub fn merge_data_by_game(acc: &mut Data, additional_data: &Data) {
    for (game, (review_count, game_language_reviews_data)) in &additional_data.by_game {
        let entry_game_acc = acc
            .by_game
            .entry(game.clone())
            .or_insert_with(|| (0, HashMap::new()));
        entry_game_acc.0 += review_count;

        for (language, (total_cant_reviews, best_review)) in game_language_reviews_data {
            let entry_language_acc = entry_game_acc
                .1
                .entry(language.clone())
                .or_insert_with(|| (0, Review::default()));
            entry_language_acc.0 += total_cant_reviews;

            if best_review.votes > entry_language_acc.1.votes {
                entry_language_acc.1 = Review {
                    votes: best_review.votes,
                    text: best_review.text.clone(),
                };
            }
        }
    }
}

/// Combina datos por idioma entre dos estructuras de datos parciales
///
/// Fusiona las estadísticas por idioma, manteniendo las 10 mejores reseñas para cada idioma.
///
/// # Argumentos
///
/// * `acc` - Datos acumulados a actualizar
/// * `additional_data` - Nuevos datos a combinar
pub fn merge_data_by_language(acc: &mut Data, additional_data: &Data) {
    for (language, (language_review_count, top_10_reviews)) in &additional_data.by_language {
        let entry_language_acc = acc
            .by_language
            .entry(language.clone())
            .or_insert_with(|| (0, BinaryHeap::new()));

        entry_language_acc.0 += language_review_count;

        let acc_top_10_reviews = &mut entry_language_acc.1;

        for review in top_10_reviews {
            if acc_top_10_reviews.len() < 10
                || review.votes > acc_top_10_reviews.peek().unwrap().votes
            {
                acc_top_10_reviews.push(Review {
                    votes: review.votes,
                    text: review.text.clone(),
                });

                if acc_top_10_reviews.len() > 10 {
                    acc_top_10_reviews.pop();
                }
            }
        }
    }
}
