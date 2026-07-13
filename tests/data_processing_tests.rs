#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use steam_reviews_parallel_parser::chunk_processor::{
        act_game_data, act_language_data, merge_data_by_game, merge_data_by_language,
    };
    use steam_reviews_parallel_parser::types::Data;
    fn create_empty_data() -> Data {
        Data {
            by_game: HashMap::new(),
            by_language: HashMap::new(),
        }
    }

    // Testeamos la Funcion que actualiza datos por Juego
    mod act_game_data_tests {
        use super::*;
        #[test]
        fn should_add_new_entry_correctly() {
            let mut data = create_empty_data();

            act_game_data(&mut data, "Game1", "English", "Good game", 10);

            assert_eq!(data.by_game.len(), 1, "Debería haber un juego en el mapa");
            let game_entry = data.by_game.get("Game1").unwrap();
            assert_eq!(game_entry.0, 1, "Debería haber 1 review en total");
            assert_eq!(
                game_entry.1.get("English").unwrap().0,
                1,
                "Debería haber 1 review en inglés"
            );
            assert_eq!(game_entry.1.get("English").unwrap().1.text, "Good game");
            assert_eq!(game_entry.1.get("English").unwrap().1.votes, 10);
        }

        #[test]
        fn should_keep_review_with_most_votes() {
            let mut data = create_empty_data();

            act_game_data(&mut data, "Game1", "English", "Good game", 10);
            act_game_data(&mut data, "Game1", "English", "Better game", 20);

            let game_entry = data.by_game.get("Game1").unwrap();
            assert_eq!(game_entry.0, 2, "Debería haber 2 reviews en total");
            assert_eq!(
                game_entry.1.get("English").unwrap().0,
                2,
                "Debería haber 2 reviews en inglés"
            );
            assert_eq!(
                game_entry.1.get("English").unwrap().1.text,
                "Better game",
                "Debería mantener el texto de la review con más votos"
            );
            assert_eq!(
                game_entry.1.get("English").unwrap().1.votes,
                20,
                "Debería mantener los votos de la review con más votos"
            );
        }

        #[test]
        fn should_not_update_best_review_with_lower_votes() {
            let mut data = create_empty_data();

            act_game_data(&mut data, "Game1", "English", "Better game", 20);
            act_game_data(&mut data, "Game1", "English", "Not so good game", 5);

            let game_entry = data.by_game.get("Game1").unwrap();
            assert_eq!(game_entry.0, 2, "Debería haber 2 reviews en total");
            assert_eq!(
                game_entry.1.get("English").unwrap().1.text,
                "Better game",
                "Debería mantener el texto de la review con más votos"
            );
            assert_eq!(
                game_entry.1.get("English").unwrap().1.votes,
                20,
                "Debería mantener los votos de la review con más votos"
            );
        }
    }

    // Testeamos la Funcion que actualiza datos por idioma
    mod act_language_data_tests {
        use super::*;

        #[test]
        fn should_add_new_language_review_correctly() {
            let mut data = create_empty_data();

            act_language_data(&mut data, "English", "Great game!", 10);

            assert_eq!(
                data.by_language.len(),
                1,
                "Debería haber un idioma en el mapa"
            );
            let language_entry = data.by_language.get("English").unwrap();
            assert_eq!(language_entry.0, 1, "Debería haber 1 review en total");
            assert_eq!(
                language_entry.1.len(),
                1,
                "Debería haber 1 review en el heap"
            );
            assert_eq!(language_entry.1.peek().unwrap().text, "Great game!");
            assert_eq!(language_entry.1.peek().unwrap().votes, 10);
        }

        #[test]
        fn should_accumulate_multiple_reviews_of_same_language() {
            let mut data = create_empty_data();

            act_language_data(&mut data, "English", "Great game!", 10);
            act_language_data(&mut data, "English", "Amazing story!", 20);
            act_language_data(&mut data, "English", "Good game", 5);

            let language_entry = data.by_language.get("English").unwrap();
            assert_eq!(language_entry.0, 3, "Debería haber 3 reviews en total");
            assert_eq!(
                language_entry.1.len(),
                3,
                "Debería tener 3 reviews en el heap"
            );
        }

        #[test]
        fn should_keep_only_top_10_reviews_per_language() {
            let mut data = create_empty_data();

            // Agregar 20 reviews
            for i in 1..21 {
                act_language_data(&mut data, "English", &format!("Review {}", i), i);
            }

            let language_entry = data.by_language.get("English").unwrap();
            assert_eq!(language_entry.0, 20, "Debería contar 20 reviews en total");
            assert_eq!(
                language_entry.1.len(),
                10,
                "Debería mantener solo 10 reviews en el heap"
            );

            let mut reviews: Vec<_> = language_entry.1.clone().into_sorted_vec();
            reviews.reverse();
            assert_eq!(
                reviews[0].votes, 11,
                "La review con menor votación debería ser 11"
            );
            assert_eq!(
                reviews[9].votes, 20,
                "La review con mayor votación debería ser 20"
            );
        }
    }

    // Testeamos la Funcion que mergea datos por juego
    mod merge_data_by_game_tests {
        use super::*;

        #[test]
        fn should_correctly_combine_data_from_same_game() {
            let mut acc = create_empty_data();
            let mut additional_data = create_empty_data();

            act_game_data(&mut acc, "Game1", "English", "Good game!", 10);
            act_game_data(&mut acc, "Game1", "English", "Another good game", 5);

            act_game_data(
                &mut additional_data,
                "Game1",
                "English",
                "Amazing game!",
                20,
            );
            act_game_data(
                &mut additional_data,
                "Game1",
                "English",
                "Great gameplay",
                15,
            );

            act_game_data(&mut additional_data, "Game1", "Spanish", "Buen juego!", 15);
            act_game_data(&mut additional_data, "Game1", "Spanish", "Muy divertido", 8);
            act_game_data(&mut additional_data, "Game1", "Spanish", "Excelente", 12);

            merge_data_by_game(&mut acc, &additional_data);

            let game_entry = acc.by_game.get("Game1").unwrap();

            assert_eq!(game_entry.0, 7, "Debería haber 7 reviews en total (2 + 5)");

            // Verificar datos de inglés
            let english_entry = game_entry.1.get("English").unwrap();
            assert_eq!(
                english_entry.0, 4,
                "Debería haber 4 reviews en inglés (2 + 2)"
            );
            assert_eq!(
                english_entry.1.text, "Amazing game!",
                "Debería mantener la review con más votos"
            );
            assert_eq!(
                english_entry.1.votes, 20,
                "Debería mantener los votos de la review"
            );

            // Verificar datos de español, hacemos lo mismo
            let spanish_entry = game_entry.1.get("Spanish").unwrap();
            assert_eq!(spanish_entry.0, 3);
            assert_eq!(spanish_entry.1.text, "Buen juego!");
            assert_eq!(spanish_entry.1.votes, 15);
        }

        #[test]
        fn should_add_new_games_from_additional_data() {
            let mut acc = create_empty_data();
            let mut additional_data = create_empty_data();

            act_game_data(&mut acc, "Game1", "English", "Good game!", 10);
            act_game_data(&mut acc, "Game1", "English", "Nice gameplay", 5);

            act_game_data(&mut additional_data, "Game2", "Spanish", "Buen juego!", 15);
            act_game_data(&mut additional_data, "Game2", "Spanish", "Muy divertido", 8);
            act_game_data(&mut additional_data, "Game2", "Spanish", "Excelente", 12);

            merge_data_by_game(&mut acc, &additional_data);

            assert_eq!(acc.by_game.len(), 2, "Debería haber 2 juegos en total");

            let game1_entry = acc.by_game.get("Game1").unwrap();
            assert_eq!(game1_entry.0, 2, "Game1 debería tener 2 reviews en total");
            let english_entry = game1_entry.1.get("English").unwrap();
            assert_eq!(english_entry.0, 2, "Deberia tener 2 reviews en ignles");

            let game2_entry = acc.by_game.get("Game2").unwrap();
            assert_eq!(game2_entry.0, 3, "Game2 debería tener 3 reviews en total");
            let esp_entry = game2_entry.1.get("Spanish").unwrap();
            assert_eq!(esp_entry.0, 3, "Debería tener 3 reviews en español");
        }
    }

    // Testeamos la Funcion que mergea datos por idioma
    mod merge_data_by_language_tests {
        use super::*;

        #[test]
        fn should_correctly_combine_data_from_same_language() {
            let mut acc = create_empty_data();
            let mut additional_data = create_empty_data();

            act_language_data(&mut acc, "English", "Average", 5);
            act_language_data(&mut acc, "English", "Not bad", 8);
            act_language_data(&mut acc, "English", "Just okay", 3);

            act_language_data(&mut additional_data, "English", "Great!", 15);
            act_language_data(&mut additional_data, "English", "Good game", 10);
            act_language_data(&mut additional_data, "English", "Amazing!", 20);

            merge_data_by_language(&mut acc, &additional_data);

            let english_entry = acc.by_language.get("English").unwrap();
            assert_eq!(
                english_entry.0, 6,
                "Debería haber 6 reviews en total (3 + 3)"
            );
        }

        #[test]
        fn should_add_new_languages_from_additional_data() {
            let mut acc = create_empty_data();
            let mut additional_data = create_empty_data();

            act_language_data(&mut acc, "English", "Average", 5);
            act_language_data(&mut acc, "English", "Not great", 3);

            act_language_data(&mut additional_data, "Spanish", "Buen juego!", 12);
            act_language_data(&mut additional_data, "Spanish", "Está bien", 7);
            act_language_data(&mut additional_data, "Spanish", "Me gusta", 5);
            act_language_data(&mut additional_data, "Spanish", "Regular", 4);

            merge_data_by_language(&mut acc, &additional_data);

            assert_eq!(acc.by_language.len(), 2, "Debería haber 2 idiomas en total");

            let english_entry = acc.by_language.get("English").unwrap();
            assert_eq!(english_entry.0, 2, "Debería tener 2 reviews en inglés");

            let spanish_entry = acc.by_language.get("Spanish").unwrap();
            assert_eq!(spanish_entry.0, 4, "Debería tener 4 reviews en total");
        }

        #[test]
        fn should_keep_only_top_10_reviews_when_combining_many_reviews() {
            let mut acc = create_empty_data();
            let mut additional_data = create_empty_data();

            for i in 1..9 {
                act_language_data(&mut acc, "English", &format!("Review acc {}", i), i);
            }

            for i in 9..17 {
                act_language_data(
                    &mut additional_data,
                    "English",
                    &format!("Review add {}", i),
                    i,
                );
            }

            merge_data_by_language(&mut acc, &additional_data);

            let english_entry = acc.by_language.get("English").unwrap();
            assert_eq!(
                english_entry.0, 16,
                "Debería haber 16 reviews en total (8 + 8)"
            );

            let mut reviews: Vec<_> = english_entry.1.clone().into_sorted_vec();
            assert_eq!(reviews.len(), 10, "Debería mantener solo 10 reviews");

            reviews.reverse();

            assert_eq!(
                reviews[0].votes, 7,
                "La review con menor votación debería ser 7"
            );
            assert_eq!(
                reviews[9].votes, 16,
                "La review con mayor votación debería ser 16"
            );
        }
    }
}
