#[cfg(test)]
mod tests {
    use csv::ReaderBuilder;
    use rayon::ThreadPoolBuilder;
    use rayon::prelude::*;
    use std::time::Instant;
    use steam_reviews_parallel_parser::chunk_processor;
    use steam_reviews_parallel_parser::chunk_processor::{merge_data, process_record};
    use steam_reviews_parallel_parser::file_chunking::split_file_into_chunks;
    use steam_reviews_parallel_parser::types::{ColumnIndexes, Data};

    fn create_test_csv_file() -> String {
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_str().unwrap().to_string();

        let mut writer = csv::WriterBuilder::new()
            .has_headers(true)
            .from_path(&path)
            .unwrap();

        writer
            .write_record(["app_name", "review", "votes_helpful", "language"])
            .unwrap();

        writer
            .write_record(["Game1", "Muy buen juego", "10", "spanish"])
            .unwrap();
        writer
            .write_record(["Game1", "Excellent game", "5", "english"])
            .unwrap();
        writer
            .write_record(["Game2", "Not bad", "3", "english"])
            .unwrap();
        writer
            .write_record(["Game2", "Podría ser mejor", "7", "spanish"])
            .unwrap();
        writer
            .write_record(["Game3", "Average", "2", "english"])
            .unwrap();

        writer.flush().unwrap();

        // No llamo a into_temp_path para que el archivo no se elimine
        // al salir de esta función
        std::mem::forget(file);

        path
    }

    fn create_realistic_csv_file() -> String {
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path().to_str().unwrap().to_string();

        let mut writer = csv::WriterBuilder::new()
            .has_headers(true)
            .from_path(&path)
            .unwrap();

        writer
            .write_record(["app_name", "review", "votes_helpful", "language"])
            .unwrap();

        let languages = [
            "english", "spanish", "french", "german", "russian", "chinese", "japanese",
        ];

        for i in 0..50_000 {
            let game = format!("Game{}", i % 1000);

            let lang_idx = i % languages.len();
            let lang = languages[lang_idx];

            let votes = (i % 100).to_string();

            let review_len = 20 + (i % 200);
            let review = "X".repeat(review_len);

            writer.write_record([&game, &review, &votes, lang]).unwrap();
        }

        writer.flush().unwrap();
        std::mem::forget(file);

        path
    }

    fn process_file_sequential(path: &str) -> Data {
        let mut reader = ReaderBuilder::new()
            .flexible(true)
            .has_headers(true)
            .from_path(path)
            .expect("Error reading file");

        let headers = reader
            .byte_headers()
            .expect("Error reading headers")
            .clone();

        let indices = ColumnIndexes::from_byte_headers(&headers).expect("Error parsing headers");

        let mut data = Data::default();

        for record in reader.byte_records().flatten() {
            process_record(&record, &mut data, &indices);
        }

        data
    }

    // Funcion que simula el funcionamiento del programa
    fn process_file_parallel(path: &str, num_threads: usize) -> Data {
        let pool = ThreadPoolBuilder::new()
            .num_threads(num_threads)
            .build()
            .unwrap();

        pool.install(|| {
            let path_buf = std::path::PathBuf::from(path);

            let mut reader = ReaderBuilder::new()
                .flexible(true)
                .has_headers(true)
                .from_path(&path_buf)
                .expect("Error reading file");

            let headers = reader
                .byte_headers()
                .expect("Error reading headers")
                .clone();

            let indices =
                ColumnIndexes::from_byte_headers(&headers).expect("Error parsing headers");

            let chunks = split_file_into_chunks(path, 50 * 1024 * 1024)
                .expect("Error splitting file into chunks");

            chunks
                .par_iter()
                .map(|chunk| {
                    chunk_processor::handle_csv_chunk(path, chunk, &indices).unwrap_or_else(|e| {
                        eprintln!("Error en chunk {}-{}: {}", chunk.start, chunk.end, e);
                        Data::default()
                    })
                })
                .reduce(Data::default, merge_data)
        })
    }

    #[test]
    fn test_sequential_vs_parallel() {
        let path = create_test_csv_file();

        let sequential_result = process_file_sequential(&path);

        let parallel_result_1 = process_file_parallel(&path, 1);
        let parallel_result_4 = process_file_parallel(&path, 4);

        // 1. tienen exactamente los mismos juegos
        let sequential_games: Vec<_> = sequential_result.by_game.keys().collect();
        let parallel_games_1: Vec<_> = parallel_result_1.by_game.keys().collect();
        let parallel_games_4: Vec<_> = parallel_result_4.by_game.keys().collect();

        assert_eq!(sequential_games.len(), parallel_games_1.len());
        assert_eq!(sequential_games.len(), parallel_games_4.len());

        for game in sequential_games {
            assert!(parallel_result_1.by_game.contains_key(game));
            assert!(parallel_result_4.by_game.contains_key(game));
        }

        // 2. tienen igual conteo total de reseñas por juego
        for (game, (seq_count, _)) in &sequential_result.by_game {
            let (par1_count, _) = &parallel_result_1.by_game[game];
            let (par4_count, _) = &parallel_result_4.by_game[game];

            assert_eq!(seq_count, par1_count);
            assert_eq!(seq_count, par4_count);
        }

        // 3. Tienen misma cantidad de idiomas
        assert_eq!(
            sequential_result.by_language.keys().len(),
            parallel_result_1.by_language.keys().len()
        );
        assert_eq!(
            sequential_result.by_language.keys().len(),
            parallel_result_4.by_language.keys().len()
        );

        // 4. Tiene los mismos datos para cada idioma
        for (lang, (seq_count, seq_top_reviews)) in &sequential_result.by_language {
            let (par1_count, par1_top_reviews) = &parallel_result_1.by_language[lang];
            let (par4_count, par4_top_reviews) = &parallel_result_4.by_language[lang];

            assert_eq!(seq_count, par1_count);
            assert_eq!(seq_count, par4_count);

            // mismo número de reseñas top 10
            assert_eq!(seq_top_reviews.len(), par1_top_reviews.len());
            assert_eq!(seq_top_reviews.len(), par4_top_reviews.len());

            let seq_reviews: Vec<_> = seq_top_reviews.iter().collect();
            let par1_reviews: Vec<_> = par1_top_reviews.iter().collect();
            let par4_reviews: Vec<_> = par4_top_reviews.iter().collect();

            // las reseñas tienen los mismos votos
            for i in 0..seq_reviews.len() {
                assert_eq!(seq_reviews[i].votes, par1_reviews[i].votes);
                assert_eq!(seq_reviews[i].votes, par4_reviews[i].votes);
            }
        }
    }

    #[test]
    fn test_performance_scaling() {
        // Aumentar el Tamaño para ver diferencias en rendimiento para mas threads
        let path = create_realistic_csv_file();

        let mut times = Vec::new();
        let thread_counts = [1, 2, 4, 8];

        const NUM_RUNS: usize = 3;

        for &thread_count in &thread_counts {
            let mut times_for_this_config = Vec::with_capacity(NUM_RUNS);

            for _ in 0..NUM_RUNS {
                let start = Instant::now();
                let _ = process_file_parallel(&path, thread_count);
                times_for_this_config.push(start.elapsed());
            }

            let avg_time = times_for_this_config.iter().sum::<std::time::Duration>()
                / (times_for_this_config.len() as u32);

            times.push(avg_time);
            println!("Tiempo promedio con {} hilos: {:?}", thread_count, avg_time);
        }

        // Imprimir mejora porcentual
        for i in 1..thread_counts.len() {
            let improvement = (times[0].as_millis() as f64 - times[i].as_millis() as f64)
                / times[0].as_millis() as f64
                * 100.0;

            println!(
                "Mejora con {} hilos vs 1 hilo: {:.2}%",
                thread_counts[i], improvement
            );
        }

        // No hago assert directo sobre el rendimiento ya que puede variar dependiendo del sistema
    }
}
