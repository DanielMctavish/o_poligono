// # Node.js testes sem Jest: node:test (test, describe, assert) e node --test
// Em JavaScript. O Node 18+ tem test runner nativo: require('node:test') +
// node:assert/strict. Rode com `node --test` (acha *.test.js, test/**). Testes
// async: a função é async e você usa await (sem done). NÃO misture com
// jest/expect/jest.fn: aqui é assert e mock do próprio node:test.
const { test, describe, afterEach, mock } = require('node:test');
const assert = require('node:assert/strict');

const soma = (a, b) => a + b;
describe('soma', () => {
  test('soma inteiros', () => assert.equal(soma(2, 3), 5));
  test('async', async () => {
    const v = await Promise.resolve(soma(1, 1));
    assert.deepEqual({ v }, { v: 2 });
    await assert.rejects(Promise.reject(new Error('x')), /x/);
  });
});

// # node:test mocks: mock.fn, mock.method, mock.timers (sem jest.fn, sem mockReturnValue)
// API do node:test (NÃO é a do Jest): mock.fn(impl) cria a espiã com a
// implementação; trocar depois: fn.mock.mockImplementation(impl) ou
// fn.mock.mockImplementationOnce(impl); zerar chamadas: fn.mock.resetCalls().
// Ler: fn.mock.callCount(), fn.mock.calls[i].arguments. mock.method(obj,
// 'nome', impl) troca um método (ex.: globalThis, 'fetch'); mock.restoreAll()
// desfaz. NÃO existem mockReturnValue, mockClear, jest.fn nem expect.
// Imports: { test, describe, mock } de 'node:test'; assert SÓ de
// 'node:assert/strict' (não declare assert duas vezes).
// Timers falsos: mock.timers.enable({ apis: ['setTimeout'] }).
describe('mocks', () => {
  afterEach(() => mock.restoreAll()); // desfaz os mocks depois de cada teste
  test('callback chamado', () => {
    const cb = mock.fn();
    [1, 2].forEach(cb);
    assert.equal(cb.mock.callCount(), 2);
    assert.deepEqual(cb.mock.calls[0].arguments.slice(0, 1), [1]);
  });
  test('mock do fetch', async () => {
    mock.method(globalThis, 'fetch', async () => ({ ok: true, json: async () => ({ id: 1 }) }));
    const dados = await (await fetch('http://x')).json();
    assert.deepEqual(dados, { id: 1 });
    assert.equal(globalThis.fetch.mock.callCount(), 1);
  });
});

// # Testar API Express com node:test e fetch nativo (sem supertest): app.listen(0)
// Exporte o app SEM chamar listen (module.exports = app; listen só no
// server.js). No teste suba na porta 0 (porta livre), use fetch global (não
// existe fetch em node:http) e feche no after. Verifique com assert
// (assert.equal(res.status, 200)): expect() é do Jest e NÃO existe no node:test.
// Com supertest + node:test (sem Jest): const request = require('supertest');
// const res = await request(app).get('/saude'); assert.equal(res.status, 200);
// assert.deepEqual(res.body, { ok: true }). Importe test/describe de node:test.
const { before, after } = require('node:test');
const express = require('express');
const app = express().get('/saude', (req, res) => res.json({ ok: true })); // ex.: require('../src/app')
describe('API', () => {
  let server, base;
  before(() => new Promise((ok) => { server = app.listen(0, () => { base = `http://127.0.0.1:${server.address().port}`; ok(); }); }));
  after(() => server.close());
  test('GET /saude', async () => {
    const res = await fetch(`${base}/saude`);
    assert.equal(res.status, 200);
    assert.deepEqual(await res.json(), { ok: true });
  });
});
