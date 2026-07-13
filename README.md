# Steam Reviews Parallel Parser

![Rust Version](https://img.shields.io/badge/rust-1.75%2B-orange.svg)
![License](https://img.shields.io/badge/license-MIT-blue.svg)

Un motor CLI escrito en **Rust** para parsear, analizar y agregar de manera concurrente y paralela grandes conjuntos de datos de reseñas de videojuegos de Steam. El parser procesa archivos CSV de múltiples gigabytes en segundos mediante la división física de archivos basada en offsets de bytes alineados y la reducción paralela de datos con el pool de hilos de **Rayon**.

---

## 💡 Características Principales

- **Paralelismo de Dos Niveles**: 
  1. **Nivel de Archivo**: Distribuye el procesamiento de múltiples archivos CSV de forma concurrente.
  2. **Nivel de Chunk**: Divide internamente cada archivo CSV grande en segmentos (chunks) de tamaño configurable (por defecto 30MB) procesados en paralelo.
- **Sin Data Races**: Evita data races gracias al modelo de propiedad (*ownership*) y concurrencia segura de Rust.
- **Bajo Consumo de Memoria**: Lee segmentos limitados por bytes de forma secuencial en cada hilo de trabajo.
- **Alineación de Registros por Offset**: Algoritmo que busca el final de registro (`CRLF`) más cercano al límite físico del chunk para evitar la pérdida o corrupción de registros CSV divididos.
- **CLI Sencilla**: Desarrollado con la biblioteca `clap`, proporcionando validación de tipos de datos, mensajes de error legibles y una interfaz de ayuda (`--help`).

---

## Arquitectura y Flujo de Concurrencia

El siguiente diagrama detalla cómo los datos fluyen a través de las etapas del pipeline concurrente:

```mermaid
graph TD
    A[Directorio de Entrada] --> B(Mapeo Paralelo de Archivos - Rayon)
    B --> C1[Archivo 1.csv]
    B --> C2[Archivo 2.csv]
    
    C1 --> D{split_file_into_chunks}
    D -->|Offset 0 - 30MB| E1[Chunk 1]
    D -->|Offset 30MB - 60MB| E2[Chunk 2]
    
    E1 -->|Hilo 1| F1[handle_csv_chunk]
    E2 -->|Hilo 2| F2[handle_csv_chunk]
    
    F1 --> G1[(Data Parcial 1)]
    F2 --> G2[(Data Parcial 2)]
    
    G1 & G2 -->|Reducción Concurrente| H[(Data Combinada por Archivo)]
    H -->|Reducción Global| I[(Data Combinada Global)]
    I --> J[create_result_json_file]
    J --> K[output.json]
```

---

## 🛠️ Requisitos Previos y Compilación

Asegúrate de tener instalado el toolchain de Rust (versión 1.75 o superior).

1. Clona el repositorio:
   ```bash
   git clone https://github.com/IralaElbio/steam-reviews-parallel-parser.git
   cd steam-reviews-parallel-parser
   ```

2. Compila el proyecto en modo release para habilitar las optimizaciones de rendimiento del compilador:
   ```bash
   cargo build --release
   ```
   El binario ejecutable se generará en `./target/release/steam-reviews-parallel-parser`.

---

## 🚀 Uso de la CLI

El programa requiere tres argumentos posicionales obligatorios: el directorio de entrada, el número de hilos de procesamiento y el nombre del archivo JSON de salida.

### Formato de Ejecución
```bash
cargo run --release -- <input-path> <num-threads> <output-file-name>
```

### Ejemplo Práctico
1. Descarga el dataset de reseñas desde [Steam Reviews 2021 de Kaggle](https://www.kaggle.com/datasets/najzeko/steam-reviews-2021).
2. Coloca y descomprime los CSVs en un directorio, por ejemplo: `./dataset/`.
3. Ejecuta el parser usando 8 hilos para procesar las reseñas y exportarlas a `reviews_report.json`:
   ```bash
   cargo run --release -- ./dataset 8 reviews_report.json
   ```

### Menú de Ayuda Interactivo
Gracias a `clap`, puedes invocar el comando `--help` para ver detalles adicionales:
```bash
cargo run -- --help
```

---

## 📈 Rendimiento y Escalabilidad

A continuación se presentan las métricas de rendimiento reales obtenidas al analizar el dataset completo de Steam de **8.17 GB** (`steam_reviews.csv`) en una computadora portátil equipada con un procesador **Intel Core i7-1165G7 @ 2.80GHz** y un disco de estado sólido (SSD NVMe):

### Benchmarks con resultados aproximados

#### Dataset Real (8.17 GB)

| Configuración de Hilos | Tiempo Promedio de Procesamiento | Rendimiento Equivalente | Mejora (vs. 1 Hilo) |
| :---: | :---: | :---: | :---: |
| **1 Hilo** | 53s | 154 MB/s | *Referencia* |
| **2 Hilos** | 39s | 209 MB/s | **+35%** |
| **4 Hilos** | 30s | 272 MB/s | **+76%** |
| **8 Hilos** | 25s | 326 MB/s | **+112%** |
| **12 Hilos** | 25s | 326 MB/s | **+112%** (Límite alcanzado) |

---

### 🔍 Análisis de Escalabilidad (Límites de Rendimiento)

A medida que aumentamos los hilos de procesamiento, el programa se ejecuta más rápido, pero esta mejora se estabiliza a partir de los **8 hilos**. Esto se debe principalmente a tres factores:

1. **Límite de lectura de disco (E/S)**:
   Leer un único archivo gigante de 8.17 GB al mismo tiempo desde varios hilos satura la velocidad de lectura del disco. Llega un punto en el que el procesador debe esperar a que el disco termine de entregarle los datos, por lo que el almacenamiento se convierte en el límite.

2. **Límite de núcleos reales de la CPU**:
   Los procesadores (como el i7 que se menciona en los benchmarks) tienen un número limitado de núcleos de procesamiento reales. Aunque el sistema operativo muestre más "hilos lógicos" virtuales, el cálculo intensivo necesario para parsear texto y estructurar datos requiere núcleos reales. Por encima de 8 hilos, ya se está utilizando toda la potencia real del chip.

3. **Costo de unificar los datos**:
   Al dividir el archivo en muchas partes para procesarlas en paralelo, el programa debe realizar un esfuerzo adicional al final para juntar todos los resultados parciales en el JSON definitivo. Este paso final de combinación no se puede paralelizar, por lo que a mayor cantidad de hilos, mayor es el tiempo dedicado a coordinar e integrar las partes.

---

## 🧪 Pruebas Unitarias y de Integración

Este proyecto incluye una amplia suite de pruebas para verificar tanto la lógica de agregación de datos como la concurrencia.

Para ejecutar todas las pruebas:
```bash
cargo test
```

Los tests cubren:
- **Pruebas de datos**: Casos límite de acumulación por juegos y lenguajes.
- **Pruebas de chunking**: Verificación de alineación con bytes CRLF.
- **Pruebas de concurrencia**: Pruebas de consistencia de resultados de procesamiento secuencial vs paralelo.

---

## 📁 Estructura del Código

```text
├── .github/workflows/  # Pipelines de CI/CD para GitHub Actions
├── src/
│   ├── main.rs         # Inicialización de la CLI y el pool de Rayon
│   ├── lib.rs          # Exposición de módulos del parser
│   ├── types.rs        # Estructuras de datos (Chunk, Review, Data)
│   ├── file_chunking.rs# Algoritmo de división física del archivo por bytes
│   ├── chunk_processor.rs # Lógica de parseo CSV y reducción multihilo
│   └── output.rs       # Exportador JSON de resultados agregados
└── tests/              # Suite de pruebas unitarias e integración
```