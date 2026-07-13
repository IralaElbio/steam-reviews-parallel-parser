mod chunk_processor;
mod file_chunking;
mod output;
mod types;

use clap::Parser;
use csv::ReaderBuilder;
use rayon::ThreadPoolBuilder;
use rayon::prelude::*;
use std::env;
use std::error::Error;
use std::fs::read_dir;
use std::path::{Path, PathBuf};

use chunk_processor::merge_data;
use file_chunking::split_file_into_chunks;
use output::create_result_json_file;
use types::{ColumnIndexes, Data};

/// Tamaño de cada chunk de archivo en bytes (30MB)
const CHUNK_SIZE: u64 = 30 * 1024 * 1024;

/// Parsea reviews de juegos en archivos CSV y genera estadísticas.
#[derive(Parser, Debug)]
#[command(name = "steam-reviews-parallel-parser")]
#[command(author = "Elbio")]
#[command(version = "0.1.0")]
#[command(about = "Parsea reviews de juegos en archivos CSV y genera estadísticas.", long_about = None)]
struct Cli {
    /// Path al directorio que contiene los archivos CSV
    #[arg(value_name = "INPUT_PATH")]
    input_path: String,

    /// Cantidad de hilos a usar en el pool de hilos de rayon
    #[arg(value_name = "NUM_THREADS")]
    num_threads: usize,

    /// Nombre del archivo JSON de salida
    #[arg(value_name = "OUTPUT_FILE")]
    output_file: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();

    let file_path = &cli.input_path;
    let thread_pool_size = cli.num_threads;
    let output_filename = &cli.output_file;

    let start_time = std::time::Instant::now();

    ThreadPoolBuilder::new()
        .num_threads(thread_pool_size)
        .build_global()
        .unwrap();

    let paths = read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(file_path))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .collect::<Vec<PathBuf>>();

    if paths.is_empty() {
        eprintln!("No CSV files were found in the specified directory");
        std::process::exit(1);
    }

    let result = paths
        .par_iter()
        .map(|path| {
            let mut reader = ReaderBuilder::new()
                .flexible(true)
                .has_headers(true)
                .from_path(path)
                .expect("Error reading file");

            let headers = reader
                .byte_headers()
                .expect("Error reading headers")
                .clone();

            let indices =
                ColumnIndexes::from_byte_headers(&headers).expect("Error parsing headers");

            let chunks = split_file_into_chunks(path.to_str().expect("Invalid path"), CHUNK_SIZE)
                .expect("Error splitting file into chunks");

            let file_result: Data = chunks
                .par_iter()
                .map(|chunk| {
                    chunk_processor::handle_csv_chunk(
                        path.to_str().expect("Invalid path"),
                        chunk,
                        &indices,
                    )
                    .unwrap_or_else(|e| {
                        eprintln!("Error en chunk {}-{}: {}", chunk.start, chunk.end, e);
                        Data::default()
                    })
                })
                .reduce(Data::default, merge_data);

            file_result
        })
        .reduce(Data::default, merge_data);

    create_result_json_file(result, output_filename)?;

    let elapsed = start_time.elapsed();
    println!("Procesamiento completado con éxito.");
    println!("Tiempo transcurrido total: {:.2?}", elapsed);

    Ok(())
}
