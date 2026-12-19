// # Express: upload de arquivo simples com multer (upload.single, req.file)
// npm install express multer (sem versão inventada; sem express-form-data).
// O cliente manda multipart/form-data; o nome do campo bate com
// upload.single('arquivo'); o arquivo salvo fica em req.file. Escreva este
// código na resposta:
const express = require('express');
const multer = require('multer');
const uploadSimples = multer({ dest: 'uploads/' }); // cria a pasta e salva com nome aleatório
const appSimples = express();
appSimples.post('/upload', uploadSimples.single('arquivo'), (req, res) => {
  if (!req.file) return res.status(400).json({ erro: "envie o campo 'arquivo'" });
  res.status(201).json({ salvo: req.file.filename, original: req.file.originalname });
});
// curl -F "arquivo=@foto.png" http://localhost:3000/upload

// # Express upload com multer: limite de tamanho (fileSize), só png/jpeg (fileFilter), erro 400 em JSON
// Na resposta, escreva o código completo (o usuário não vê esta lição).
// Só multer; não misture com express-form-data/body-parser. Arquivo em req.file
// (req.files em .array). Erros do multer (LIMIT_FILE_SIZE) e do fileFilter chegam pelo callback:
// chame upload como função para responder 400 em JSON. Crie a pasta antes.
// (requires: express, multer como acima)
const path = require('node:path');
const fs = require('node:fs');
const crypto = require('node:crypto');

const PASTA = path.join(__dirname, 'uploads');
fs.mkdirSync(PASTA, { recursive: true });

const upload = multer({
  storage: multer.diskStorage({
    destination: PASTA,
    filename: (req, file, cb) => cb(null, crypto.randomUUID() + path.extname(file.originalname).toLowerCase()),
  }),
  limits: { fileSize: 2 * 1024 * 1024 }, // 2 MB
  fileFilter: (req, file, cb) => {
    if (['image/png', 'image/jpeg'].includes(file.mimetype)) return cb(null, true);
    cb(new Error('só png ou jpeg'));
  },
}).single('foto');

const app = express();
app.post('/upload', (req, res) => {
  upload(req, res, (err) => {
    if (err) {
      const msg = err.code === 'LIMIT_FILE_SIZE' ? 'arquivo maior que 2 MB' : err.message;
      return res.status(400).json({ erro: msg });
    }
    if (!req.file) return res.status(400).json({ erro: "envie o arquivo no campo 'foto'" });
    res.status(201).json({ arquivo: req.file.filename, tamanho: req.file.size });
  });
});
if (require.main === module) app.listen(3000, () => console.log('http://localhost:3000')); // sem listen nada roda
// teste: curl -F "foto=@gato.png" http://localhost:3000/upload

module.exports = { app, appSimples };
