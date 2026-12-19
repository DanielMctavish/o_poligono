// # Node.js SQLite para salvar dados em arquivo: better-sqlite3 (ou node:sqlite) com prepare, run, get, all
// Em JavaScript (Node.js). Para persistir, abra um .db (path.join(__dirname,
// 'dados.db')), nunca ':memory:' (some ao reiniciar). better-sqlite3 é síncrono
// e simples: npm install better-sqlite3. Sem instalar nada: node:sqlite
// (Node 22.5+, DatabaseSync, mesma ideia). O pacote sqlite3 usa callbacks e
// new sqlite3.Database(arquivo) — não existe sqlite3.open().
// Ao criar: res.status(201) com o id de info.lastInsertRowid; ao apagar, se
// info.changes === 0 responda 404.
const path = require('node:path');
const Database = require('better-sqlite3'); // ou: const { DatabaseSync } = require('node:sqlite')

const db = new Database(path.join(__dirname, 'dados.db'));
db.pragma('journal_mode = WAL');
db.exec(`CREATE TABLE IF NOT EXISTS livros (
  id INTEGER PRIMARY KEY AUTOINCREMENT, titulo TEXT NOT NULL, autor TEXT NOT NULL, ano INTEGER)`);

const inserir = db.prepare('INSERT INTO livros (titulo, autor, ano) VALUES (?, ?, ?)');
const porId = db.prepare('SELECT * FROM livros WHERE id = ?');
function criarLivro({ titulo, autor, ano }) {
  const info = inserir.run(titulo, autor, ano ?? null);
  return porId.get(info.lastInsertRowid); // .get -> 1 linha ou undefined; .all -> array
}
const apagarLivro = (id) => db.prepare('DELETE FROM livros WHERE id = ?').run(id).changes > 0;

// # better-sqlite3 transações: db.transaction() (commit automático, rollback se lançar erro)
// db.transaction(fn) devolve uma função: tudo dentro roda num BEGIN/COMMIT, e
// se algo lançar exceção faz ROLLBACK sozinho. Muito mais rápido para inserir
// muitas linhas. Não use await dentro (é síncrono).
const inserirVarios = db.transaction((livros) => {
  for (const l of livros) inserir.run(l.titulo, l.autor, l.ano ?? null);
  return livros.length;
});
// inserirVarios([{ titulo: 'A', autor: 'B' }, { titulo: 'C', autor: 'D' }]);

module.exports = { db, criarLivro, apagarLivro, inserirVarios };
