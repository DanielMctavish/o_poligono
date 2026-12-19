// # API Express com banco SQLite persistente (CRUD de livros): listar, criar, buscar por id, apagar; dados salvos ao reiniciar
// server.js completo: npm install express better-sqlite3 (na pasta do projeto).
// better-sqlite3 exporta só a classe: new Database(caminho) — não existe open().
// Banco num .db ao lado do código. Teste com iniciar_servidor + curl.
const path = require('node:path');
const express = require('express');
const Database = require('better-sqlite3');
const banco = new Database(path.join(__dirname, 'livros.db'));
banco.exec('CREATE TABLE IF NOT EXISTS livros (id INTEGER PRIMARY KEY AUTOINCREMENT, titulo TEXT NOT NULL, autor TEXT NOT NULL, ano INTEGER)');
const app = express();
app.use(express.json()); // sem isso req.body fica undefined
app.get('/livros', (req, res) => res.json(banco.prepare('SELECT * FROM livros').all()));
app.get('/livros/:id', (req, res) => {
  const l = banco.prepare('SELECT * FROM livros WHERE id = ?').get(Number(req.params.id));
  l ? res.json(l) : res.status(404).json({ erro: 'livro não encontrado' });
});
app.post('/livros', (req, res) => {
  const { titulo, autor, ano } = req.body ?? {};
  if (typeof titulo !== 'string' || !titulo.trim() || typeof autor !== 'string' || !autor.trim()) {
    return res.status(400).json({ erro: 'titulo e autor são obrigatórios' });
  }
  const info = banco.prepare('INSERT INTO livros (titulo, autor, ano) VALUES (?, ?, ?)').run(titulo.trim(), autor.trim(), ano ?? null);
  res.status(201).json({ id: Number(info.lastInsertRowid), titulo, autor, ano });
});
app.delete('/livros/:id', (req, res) => {
  const info = banco.prepare('DELETE FROM livros WHERE id = ?').run(Number(req.params.id));
  info.changes ? res.status(204).end() : res.status(404).json({ erro: 'livro não encontrado' });
});
if (require.main === module) app.listen(3000, () => console.log('http://localhost:3000'));

module.exports = { app };
