// # Node.js conectar no PostgreSQL (postgres) com pg: Pool de conexões, query parametrizada ($1) e evitar SQL injection
// Na resposta, escreva o código completo (o usuário não vê esta lição).
// Em JavaScript. Use Pool (não um Client por requisição), configurado por
// variáveis de ambiente (DATABASE_URL). NUNCA monte SQL com template string do
// input do usuário: passe valores em $1, $2 (o driver escapa). Senha: busque o
// hash pelo email e compare com bcrypt; não compare senha dentro do SQL.
const { Pool } = require('pg');
const pool = new Pool({ connectionString: process.env.DATABASE_URL, max: 10 });

async function buscarUsuario(email) {
  const { rows } = await pool.query('SELECT id, email, senha_hash FROM usuarios WHERE email = $1', [email]);
  return rows[0] ?? null;
}
async function transferir(de, para, valor) {
  const c = await pool.connect(); // transação: mesma conexão do BEGIN ao COMMIT
  try {
    await c.query('BEGIN');
    await c.query('UPDATE contas SET saldo = saldo - $1 WHERE id = $2', [valor, de]);
    await c.query('UPDATE contas SET saldo = saldo + $1 WHERE id = $2', [valor, para]);
    await c.query('COMMIT');
  } catch (e) {
    await c.query('ROLLBACK');
    throw e;
  } finally {
    c.release(); // sempre devolva ao pool
  }
}

// # Node.js MySQL com mysql2: createPool, mysql2/promise e placeholders ?
// Pool reaproveita conexões (abrir conexão por requisição é lento e estoura o
// limite do servidor). Use a API de promise e execute() com ?.
const mysql = require('mysql2/promise');
const mysqlPool = mysql.createPool({
  host: process.env.DB_HOST, user: process.env.DB_USER, password: process.env.DB_PASS,
  database: process.env.DB_NAME, connectionLimit: 10,
});
async function produtosBaratos(max) {
  const [linhas] = await mysqlPool.execute('SELECT * FROM produtos WHERE preco <= ?', [max]);
  return linhas;
}

module.exports = { pool, buscarUsuario, transferir, mysqlPool, produtosBaratos };
