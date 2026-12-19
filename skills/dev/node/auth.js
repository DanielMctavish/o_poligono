// # Node.js JWT (jsonwebtoken): gerar token com expiresIn e verificar; segredo do process.env
// Em JavaScript. jwt.sign(payload, segredo, { expiresIn: '1h' }); jwt.verify
// (síncrono) LANÇA erro: TokenExpiredError (expirado) ou JsonWebTokenError
// (inválido) — os dois devem virar 401, nunca 500. Segredo longo vindo do
// ambiente (nunca fixo no código); falhe ao iniciar se não existir. No payload
// vá só o id (sub), nada de senha.
const jwt = require('jsonwebtoken');
const SEGREDO = process.env.JWT_SECRET;
if (!SEGREDO) throw new Error('defina JWT_SECRET (ex.: node --env-file=.env app.js)');

const gerarToken = (usuario) => jwt.sign({ sub: usuario.id, email: usuario.email }, SEGREDO, { expiresIn: '1h' });

// # Express: middleware de autenticação JWT (Authorization: Bearer) e onde guardar o token
// Leia o header "Authorization: Bearer <token>", separe o "Bearer ", verifique
// e ponha o usuário em req.user. Sem token ou token ruim/expirado: 401.
// Onde guardar no navegador: cookie httpOnly + Secure + SameSite (o JS da página
// não lê, protege de XSS); localStorage é mais simples mas exposto a XSS.
function autenticar(req, res, next) {
  const [tipo, token] = (req.headers.authorization ?? '').split(' ');
  if (tipo !== 'Bearer' || !token) return res.status(401).json({ erro: 'token ausente' });
  try {
    req.user = jwt.verify(token, SEGREDO);
    next();
  } catch (err) {
    const msg = err.name === 'TokenExpiredError' ? 'token expirado' : 'token inválido';
    res.status(401).json({ erro: msg });
  }
}
// app.get('/perfil', autenticar, (req, res) => res.json({ id: req.user.sub }));

// # Node.js bcrypt: hash de senha no cadastro e bcrypt.compare assíncrono no login (nunca md5)
// Em JavaScript (pacote bcrypt ou bcryptjs, mesma API). Use as versões async
// (não bloqueiam o event loop). Guarde só o hash. No login, mesma mensagem para
// "email não existe" e "senha errada" (401). Email repetido no cadastro: 409.
const bcrypt = require('bcrypt');
async function cadastrar(usuarios, email, senha) {
  if (usuarios.some((u) => u.email === email)) return { status: 409, erro: 'email já cadastrado' };
  const hash = await bcrypt.hash(senha, 12); // 12 = custo (salt rounds)
  usuarios.push({ id: usuarios.length + 1, email, hash });
  return { status: 201 };
}
async function login(usuarios, email, senha) {
  const u = usuarios.find((x) => x.email === email);
  const ok = u && (await bcrypt.compare(senha, u.hash));
  if (!ok) return { status: 401, erro: 'email ou senha inválidos' };
  return { status: 200, token: gerarToken(u) };
}

module.exports = { gerarToken, autenticar, cadastrar, login };
