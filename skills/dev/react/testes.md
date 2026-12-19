# Testar componente React com Vitest e Testing Library: instalar, configurar jsdom e testar clique

No Vitest use `vi.fn()` (NUNCA `jest.fn()`: jest não existe no Vitest). Na
resposta, mostre a configuração e o teste completos em blocos de código.

Instalar (na pasta do projeto Vite):
`npm install -D vitest @testing-library/react @testing-library/jest-dom @testing-library/user-event jsdom`
e no package.json `"test": "vitest run"`. No vite.config.js que já existe,
UMA editar_arquivo: trecho antigo `plugins: [react()],` → novo
`plugins: [react()],` + a linha `test: {...}` (como abaixo):

```js
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  test: { environment: 'jsdom', globals: true, setupFiles: './src/setupTests.js' },
})
```

`src/setupTests.js` tem UMA linha: `import '@testing-library/jest-dom/vitest'`

Teste ao lado do componente (`src/Botao.test.jsx`). Teste SÓ o que o
componente faz de verdade: leia o componente antes e use os textos, props e
valores dele (ex.: "zerar" volta para o valor inicial que ele usa). Toda
linha de render fecha o parêntese: `render(<Contador />)` (sem o `)` o Vitest
dá erro de sintaxe; corrija essas linhas antes de rodar de novo):

```jsx
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import Curtir from './Curtir'

describe('Curtir', () => {
  it('soma ao clicar', async () => {
    render(<Curtir inicial={2} />)
    await userEvent.click(screen.getByRole('button', { name: 'Curtir' }))
    expect(screen.getByText('3 curtidas')).toBeInTheDocument()
  })

  it('não mostra aviso no começo', () => {
    render(<Curtir inicial={0} />)
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
```

Função passada por prop: `const onX = vi.fn()` (import { vi } from 'vitest'),
`render(<C onX={onX} />)` e `expect(onX).toHaveBeenCalledWith(1)`.
Rodar: `npx vitest run` (mostra "Tests N passed"). Em projeto existente
(pasta = o caminho EXATO da pergunta, com Desktop: ~/Desktop/nome; nunca ~/nome)
(~/Desktop/<nome>): caminhos completos, vite.config.js com editar_arquivo,
`cd ~/Desktop/<nome> && npx vitest run` e mostre o resumo na resposta. Falhou? leia a mensagem,
corrija e rode de novo. Para afirmar que algo NÃO aparece:
`expect(screen.queryByText('x')).not.toBeInTheDocument()`.

# Testar componente React que faz fetch com Vitest: mock do fetch, findBy e estado de erro

Substitua o fetch global com `vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response(...))`
e espere o texto aparecer com `await screen.findByText(...)` (findBy espera;
getBy não). Restaure os mocks depois de cada teste. Precisa da configuração
jsdom + setupTests do Vitest. Na resposta, mostre o código completo num bloco ```jsx (se é só pergunta, responda sem usar ferramentas).

```jsx
// src/Usuarios.test.jsx
import { render, screen } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'
import Usuarios from './Usuarios'

afterEach(() => vi.restoreAllMocks())

describe('Usuarios', () => {
  it('mostra carregando e depois a lista', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(
      new Response(JSON.stringify([{ id: 1, nome: 'Ana' }]), { status: 200 }),
    )
    render(<Usuarios />)
    expect(screen.getByText('Carregando...')).toBeInTheDocument()
    expect(await screen.findByText('Ana')).toBeInTheDocument()
    expect(fetch).toHaveBeenCalledWith('/usuarios.json', expect.anything())
  })

  it('mostra erro quando o servidor responde 500', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('erro', { status: 500 }))
    render(<Usuarios />)
    expect(await screen.findByRole('alert')).toHaveTextContent('HTTP 500')
  })
})
```

O componente testado faz `fetch(url, { signal })`, trata `!r.ok` com
`throw new Error('HTTP ' + r.status)` e mostra o erro em `<p role="alert">`.
