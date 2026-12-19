// Lições de busca: previsão do tempo.

// # Previsão do tempo, clima, temperatura hoje e amanhã numa cidade
// buscar não traz a previsão. Não use buscar: chame abrir com a Open-Meteo
// (pública, sem chave), passando a latitude e a longitude da cidade:
// https://api.open-meteo.com/v1/forecast?latitude=LAT&longitude=LON&daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=3
// Exemplos: São Paulo -23.55,-46.63; Rio de Janeiro -22.91,-43.17;
// Brasília -15.78,-47.93. Se não souber as coordenadas, abra antes
// https://geocoding-api.open-meteo.com/v1/search?name=CIDADE&count=1&language=pt
// Em "daily", as listas têm a mesma ordem de "time": a posição 0 é hoje, a 1
// é amanhã e a 2 é depois de amanhã. Para "amanhã", use a posição 1 de cada
// lista: máxima, mínima e chance de chuva (%). Diga a data. Fonte: open-meteo.com.
