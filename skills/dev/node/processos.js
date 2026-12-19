// # Node.js EventEmitter: criar, on, once, emit, off e evento 'error' (módulo node:events)
// Em JavaScript: estenda EventEmitter ou crie uma instância. emit é síncrono
// (chama os listeners na hora, na ordem). Emitir 'error' sem listener LANÇA a
// exceção e derruba o processo: sempre registre on('error').
const { EventEmitter, once } = require('node:events');
class Pedido extends EventEmitter {
  pagar(valor) {
    if (valor <= 0) return this.emit('error', new Error('valor inválido'));
    this.emit('pago', { valor });
  }
}
const p = new Pedido();
p.on('pago', ({ valor }) => console.log('pago', valor));
p.once('pago', () => console.log('só na primeira vez'));
p.on('error', (err) => console.error(err.message));
// esperar um evento com promise: const [dados] = await once(p, 'pago');

// # Node.js child_process: executar comando do sistema e pegar a saída (execFile, exec, spawn em tempo real)
// Na resposta, escreva o código completo (o usuário não vê esta lição).
// execFile + promisify: saída inteira no fim, sem shell (seguro com argumentos
// do usuário). exec usa shell (pipes, *), cuidado com injeção. spawn: saída
// em TEMPO REAL por stream (comandos longos, muita saída).
const { execFile, spawn } = require('node:child_process');
const { promisify } = require('node:util'); // promisify vem de node:util, NÃO de child_process
const execFileP = promisify(execFile);
async function versaoGit() {
  const { stdout } = await execFileP('git', ['--version']);
  return stdout.trim();
}
function rodarAoVivo(cmd, args) {
  return new Promise((resolve, reject) => {
    const filho = spawn(cmd, args); // ou { stdio: 'inherit' } para herdar o terminal
    filho.stdout.on('data', (d) => process.stdout.write(d));
    filho.stderr.on('data', (d) => process.stderr.write(d));
    filho.on('error', reject); // comando não existe
    filho.on('close', (code) => (code === 0 ? resolve() : reject(new Error('saiu com ' + code))));
  });
}

// # Node.js graceful shutdown: servidor Express/http ao receber SIGTERM ou SIGINT (Ctrl+C)
// Em JavaScript (Node.js): pare de aceitar conexões com server.close(), espere
// as requisições em andamento, feche banco e saia. Ponha um prazo máximo.
function desligarComCalma(server, fecharRecursos = async () => {}) {
  async function desligar(sinal) {
    console.log(`${sinal}: encerrando...`);
    setTimeout(() => process.exit(1), 10_000).unref(); // prazo de 10 s
    server.close(async () => {
      await fecharRecursos(); // ex.: await pool.end()
      process.exit(0);
    });
    server.closeIdleConnections?.(); // derruba keep-alive ociosas (Node 18.2+)
  }
  process.once('SIGTERM', desligar);
  process.once('SIGINT', desligar);
}
// const server = app.listen(3000); desligarComCalma(server, () => pool.end());

module.exports = { versaoGit, rodarAoVivo, desligarComCalma };
