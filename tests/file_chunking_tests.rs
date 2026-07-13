#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::{BufReader, Read, Seek, SeekFrom, Write};
    use steam_reviews_parallel_parser::file_chunking::split_file_into_chunks;
    use tempfile::NamedTempFile;

    #[test]
    fn test_split_file_into_chunks() -> Result<(), Box<dyn std::error::Error>> {
        let line = "Este es un registro de prueba que termina con CRLF\r\n";
        let lines_per_chunk = 10;
        let expected_chunks = 3;

        let mut temp_file = NamedTempFile::new()?;
        let file_path = temp_file.path().to_str().unwrap().to_string();

        for _ in 0..(lines_per_chunk * expected_chunks) {
            temp_file.write_all(line.as_bytes())?;
        }
        temp_file.flush()?;

        let line_size = line.len() as u64;

        // Tamaño de chunk: casi el tamaño de 10 líneas para "adjusted_end" corte correctamente
        let chunk_size = line_size * lines_per_chunk as u64 - 1;

        let chunks = split_file_into_chunks(&file_path, chunk_size)?;

        assert_eq!(chunks.len(), expected_chunks, "Deberíamos tener 3 chunks");
        assert!(
            chunks[0].is_first,
            "El primer chunk debe tener is_first=true"
        );

        chunks.iter().skip(1).for_each(|chunk| {
            assert!(
                !chunk.is_first,
                "Los chunks no iniciales deben tener is_first=false"
            );
        });

        assert_eq!(chunks[0].start, 0, "El primer chunk debe comenzar en 0");
        assert_eq!(
            chunks.last().unwrap().end,
            temp_file.as_file().metadata()?.len(),
            "El último chunk debe terminar al final del archivo"
        );

        Ok(())
    }

    #[test]
    fn test_chunk_boundaries_aligned_with_crlf() -> Result<(), Box<dyn std::error::Error>> {
        let line = "Línea de prueba\r\n";
        let lines_per_chunk = 5;
        let expected_chunks = 4;

        let mut temp_file = NamedTempFile::new()?;
        let file_path = temp_file.path().to_str().unwrap().to_string();

        for _ in 0..(lines_per_chunk * expected_chunks) {
            temp_file.write_all(line.as_bytes())?;
        }
        temp_file.flush()?;

        let line_size = line.len() as u64;
        // Tamaño de chunk un poco mas chico para probar otro caso de "adjusted_end"
        let chunk_size = line_size * lines_per_chunk as u64 - 3;

        let chunks = split_file_into_chunks(&file_path, chunk_size)?;

        for chunk in &chunks {
            let mut reader = BufReader::new(File::open(&file_path)?);
            reader.seek(SeekFrom::Start(chunk.end - 2))?;

            let mut buffer = [0; 2];
            reader.read_exact(&mut buffer)?;

            assert_eq!(&buffer, b"\r\n", "El chunk debe terminar con CRLF");
        }

        for i in 1..chunks.len() {
            assert_eq!(
                chunks[i].start,
                chunks[i - 1].end,
                "Los chunks deben ser consecutivos"
            );
        }

        Ok(())
    }
}
