use crate::types::Chunk;
use std::error::Error;
use std::error::Error as StdError;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};

/// Divide un archivo en chunks alineados con finales de línea para procesamiento paralelo.
///
/// Esta función calcula los puntos de división en el archivo respetando los finales de línea (CRLF),
/// para asegurar que cada chunk contenga registros CSV completos.
///
/// # Argumentos
///
/// * `path` - Ruta al archivo que se dividirá
/// * `chunk_size` - Tamaño aproximado de cada chunk en bytes
///
/// # Retorno
///
/// Vector de chunks que cubren todo el archivo
pub fn split_file_into_chunks(
    path: &str,
    chunk_size: u64,
) -> Result<Vec<Chunk>, Box<dyn StdError>> {
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    let total_size = metadata.len();

    let mut chunks = Vec::new();
    let mut start = 0;

    while start < total_size {
        let end = (start + chunk_size).min(total_size);
        let mut reader = BufReader::new(File::open(path)?);

        let adjusted_end = find_next_record_end(&mut reader, end)?;

        chunks.push(Chunk {
            start,
            end: adjusted_end,
            is_first: start == 0,
        });

        start = adjusted_end;
    }

    Ok(chunks)
}

/// Encuentra el próximo fin de registro (línea) después de una posición específica.
///
/// Busca el siguiente final de línea (CRLF) a partir de la posición dada para
/// asegurar que los chunks terminen en límites de registros completos.
///
/// # Argumentos
///
/// * `reader` - BufReader del archivo
/// * `start_position` - Posición a partir de la cual buscar el final de línea
///
/// # Retorno
///
/// Posición del final de registro encontrado
pub fn find_next_record_end(
    reader: &mut BufReader<File>,
    start_position: u64,
) -> Result<u64, Box<dyn Error>> {
    reader.seek(SeekFrom::Start(start_position))?;
    let mut buffer = [0; 8192];
    let mut pos = start_position;
    let mut prev_byte = 0;

    loop {
        let bytes_read = reader.read(&mut buffer)?;
        if bytes_read == 0 {
            return Ok(pos);
        }

        for (i, &byte) in buffer.iter().take(bytes_read).enumerate() {
            if prev_byte == b'\r' && byte == b'\n' {
                return Ok(pos + i as u64 + 1);
            }
            prev_byte = byte;
        }

        pos += bytes_read as u64;
    }
}
