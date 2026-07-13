use csv::ByteRecord;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::error::Error;

/// Representa un chunk de archivo para procesamiento paralelo
///
/// Esta estructura define un segmento de archivo que será procesado
/// por un hilo de trabajo independiente, manteniendo información sobre
/// su posición en el archivo original.
pub struct Chunk {
    /// Posición de inicio del chunk en bytes
    pub start: u64,
    /// Posición final del chunk en bytes
    pub end: u64,
    /// Indica si este chunk es el primero del archivo (contiene headers)
    pub is_first: bool,
}

/// Almacena los índices de las columnas relevantes en el archivo CSV
///
/// Esta estructura mapea los nombres de las columnas importantes a sus
/// posiciones en el archivo CSV, facilitando el acceso a los datos.
pub struct ColumnIndexes {
    /// Índice de la columna que contiene el nombre de la aplicación/juego
    pub app_name: usize,
    /// Índice de la columna que contiene el texto de la reseña
    pub review: usize,
    /// Índice de la columna que contiene los votos útiles de la reseña
    pub votes_helpful: usize,
    /// Índice de la columna que contiene el idioma de la reseña
    pub language: usize,
}

impl ColumnIndexes {
    /// Crea una nueva instancia de ColumnIndexes a partir de los headers del CSV
    ///
    /// # Argumentos
    ///
    /// * `headers` - Registro que contiene los headers del archivo CSV
    ///
    /// # Retorno
    ///
    /// * `Result<Self, Box<dyn Error>>` - Una instancia de ColumnIndexes si todos los
    ///   headers requeridos son encontrados, o un error si alguno falta
    pub fn from_byte_headers(headers: &ByteRecord) -> Result<Self, Box<dyn Error>> {
        let app_name = headers
            .iter()
            .position(|h| h == b"app_name")
            .ok_or("Column 'app_name' not found")?;
        let review = headers
            .iter()
            .position(|h| h == b"review")
            .ok_or("Column 'review' not found")?;
        let votes_helpful = headers
            .iter()
            .position(|h| h == b"votes_helpful")
            .ok_or("Column 'votes_helpful' not found")?;
        let language = headers
            .iter()
            .position(|h| h == b"language")
            .ok_or("Column 'language' not found")?;

        Ok(ColumnIndexes {
            app_name,
            review,
            votes_helpful,
            language,
        })
    }
}

/// Representa una reseña individual de un juego
///
/// Contiene la información relevante de una reseña, incluyendo
/// los votos útiles y el texto completo. Implementa varios traits
/// para permitir ordenamiento y comparación basados en los votos.
#[derive(Debug, Clone, Eq, Default)]
pub struct Review {
    /// Cantidad de votos útiles que recibió la reseña
    pub votes: i32,
    /// Texto completo de la reseña
    pub text: String,
}

impl PartialEq for Review {
    /// Compara dos reseñas basándose únicamente en la cantidad de votos
    ///
    /// # Argumentos
    ///
    /// * `other` - Otra reseña para comparar
    ///
    /// # Retorno
    ///
    /// * `bool` - `true` si ambas reseñas tienen la misma cantidad de votos
    fn eq(&self, other: &Self) -> bool {
        self.votes == other.votes
    }
}

impl PartialOrd for Review {
    /// Implementa ordenamiento parcial para reseñas
    ///
    /// # Argumentos
    ///
    /// * `other` - Otra reseña para comparar
    ///
    /// # Retorno
    ///
    /// * `Option<Ordering>` - El resultado de la comparación
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Review {
    /// Implementa ordenamiento total para reseñas
    ///
    /// Ordena las reseñas por número de votos en orden descendente,
    /// lo que permite usar un BinaryHeap como cola de prioridad de máximos.
    ///
    /// # Argumentos
    ///
    /// * `other` - Otra reseña para comparar
    ///
    /// # Retorno
    ///
    /// * `Ordering` - El resultado de la comparación
    fn cmp(&self, other: &Self) -> Ordering {
        other.votes.cmp(&self.votes)
    }
}

/// Tipo alias para las estadísticas de un idioma dentro de un juego
///
/// Contiene el número total de reseñas en ese idioma y la mejor reseña
/// (la que tiene más votos útiles)
type LanguageStats = (i32, Review);

/// Tipo alias para las estadísticas de un juego
///
/// Contiene el número total de reseñas del juego y un mapa con
/// las estadísticas por idioma
type GameStats = (i32, HashMap<String, LanguageStats>);

/// Tipo alias para los datos agrupados por idioma
///
/// Contiene el número total de reseñas en ese idioma y un heap
/// con las 10 mejores reseñas (las que tienen más votos útiles)
type LanguageData = (i32, BinaryHeap<Review>);

/// Estructura principal para almacenar todos los datos procesados
///
/// Contiene estadísticas organizadas por juego y por idioma para
/// facilitar la generación de los reportes finales.
#[derive(Default)]
pub struct Data {
    /// Mapa que asocia cada juego con sus estadísticas
    pub by_game: HashMap<String, GameStats>,
    /// Mapa que asocia cada idioma con sus estadísticas
    pub by_language: HashMap<String, LanguageData>,
}
