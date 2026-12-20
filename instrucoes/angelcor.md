gatilhos: angelcor, angel cor, angelacor, contrato, contratos, esteira, portabilidade, consignado, refin, troco, averbacao, conformidade, comite, mega, angelbank, angelbridge, inss, siape, convenio, comissao, aguardando saldo, saldo retornado, saldo negado, analise triunfo, verificando restricao, pendencia, triunfo
# AngelCor: contratos (backend Angelacor-backend-v2/source/)

Caminhos relativos a Angelacor-backend-v2/source/. Lógica de contrato em app/core/Contract/ (usecases/, services/, repositorie/PrismaContractRepositorie.ts); model Contract em prisma/schema.prisma.

## Rotas (routes/ContractRoutes.ts, montadas em /contract)
- POST /contract/create-contract: cria.
- GET /contract/find?contractId=: um contrato, com statusHistory.
- GET /contract/list: listagem.
- GET /contract/totals: totais, com os mesmos filtros e escopo da listagem.
- GET /contract/status-groups: os grupos de status.
- GET /contract/status-history?contractId=&page=&pageSize=: {items,total}, no máximo 100 por página.
- GET /contract/finished?since=: contratos do vendedor que viraram PAGO.
- GET /contract/balance-date-counts e GET /contract/financial-period: só a equipe.
- PATCH /contract/update?contractId=: edita o contrato e é o ÚNICO jeito de trocar o status (não há rota de status).
- DELETE /contract/delete?contractId=.

O id vai SEMPRE na query (?contractId=), nunca no caminho: o ApplyUseCase (middlewares/ApllyUseCases.ts) passa req.query como params.
- Erro previsto: {status_code, body}. Erro inesperado: 500 {code:"INTERNAL_ERROR"}.
- find, update, delete e status-history passam por withContractAccess (usecases/CoreContract.ts). Quem não vê o contrato na listagem recebe 404 NOT_FOUND (shared/recordAccess.ts), não 403.

## Criação (usecases/CreateContract.ts)
O payload é JSON em snake_case, conforme entities/IContract.ts.

Obrigatórios:
- status: {status, observations}. O status precisa estar em CONTRACT_STATUS_VALUES e observations não pode vir vazia; senão, 400 (services/contractStatus.ts).
- bank (texto), installment_value, installment_count (inteiro), estimated_rate e final_value. Só o Prisma exige estes: se faltar um, a resposta é 500 CONTRACT_NOT_CREATED, sem mensagem clara.

Opcionais:
- Cliente e proposta: clientId, proposalId (Mega), client_information {fullname,cpf,address,email}.
- Identificação: CONTRATO, agencia, OPERACAO, TIPO (o nome do convênio).
- Valores: taxaDestino, seguroCCA, seguroAG, contabil, SALDO_APROXIMADO, VALOR_QUITACAO, margem, AuthPort.
- Comitê: COMITE e COMITE_STATUS (ANDAMENTO|PRONTO; outro valor dá 400).
- Origem: origem (LOCAL|API_EXTERNA; outro valor dá 400).
- Portabilidade e prazos: bancoPortabilidade, prazoOriginal, prazoPago, prazoRemanescente, prazoContrato.
- Datas: dataSaldo, dataPagSd, dataPagCliente.
- Outros: simulations (JSON), duplicatedFromContractId.

Regras da criação:
- Com proposalId, três erros possíveis (Proposal/services/proposalGuards.ts): 409 CONTRACT_ALREADY_LINKED, 404 PROPOSAL_NOT_FOUND e 409 CLIENT_MISMATCH.
- Equipe = admin, função "operacional" ou colaborador de IA ativo. Todos os outros contam como VENDEDOR na criação, inclusive Coordenador e Coordenador Geral. Para o vendedor:
  - o status enviado é ignorado e o contrato nasce em PENDÊNCIA;
  - um cliente sem dono passa a ser dele.
- contabil e dataSaldo: só a equipe envia (senão, 403). dataSaldo só vale com o status AGUARDANDO SALDO (senão, 409); data inválida dá 400.
- Limites (shared/financialLimits.ts): parcela até 20.000, final_value até 900.000, taxa até 3 e até 180 parcelas. Fora disso: 400 com violations. Mais de 6 tentativas fora do limite BANEM o colaborador.
- Janela de cadastro: um contrato em PENDÊNCIA ou VERIFICANDO RESTRIÇÃO tem o status decidido pelo cadastro do cliente (services/clientContractStatusPolicy.ts, cerca de 23 itens). Incompleto: PENDÊNCIA. Completo: VERIFICANDO RESTRIÇÃO, que a tela chama de "Análise Triunfo".

O que é gravado:
- Contract, com status, statusObservation, statusUpdatedAt, os valores também em centavos (*Cents) e paidAt, se já nasce PAGO.
- ContractStatusChange com fromStatus null, via recordContractStatusChanges, que também calcula a comissão.
- A reavaliação dos outros contratos do cliente que estão na janela de cadastro.
- Um aviso pelo WebSocket.
- Um History "Contrato criado (status: X)".

A resposta é 201 com o contrato e as relações proposal, client e oldContractAssignment.

## Fluxos de status (services/contractStatusAutomation.ts)
getContractFlowKind decide o fluxo:
- INSS_SIAPE: o TIPO contém INSS ou SIAPE e o contrato não é crédito novo.
- COMPRA_DIV: OPERACAO contém "COMPRA DIV" e não contém "PORTABILIDADE".
- PADRAO: todo o resto (portabilidade e contrato novo).

Crédito novo (isNewCreditContract, Simulator/services/simulationTypes.ts) é um destes casos:
- OPERACAO com NOVO ou COMPRA DIV, sem PORTABILIDADE;
- OPERACAO exatamente igual a REFINANCIAMENTO, CARTAO RMC, CARTAO RCC, FGTS ou CREDITO DO TRABALHADOR.

Esteiras (tabela CONTROLLED_STATUS_TRANSITIONS):
- **Portabilidade:** PENDÊNCIA → VERIFICANDO RESTRIÇÃO → VERIFICANDO AGENCIA → ANALISE AGENCIA → ASSINATURA CLIENTE → ANEXAR DOCUMENTO ASSINADO → AGUARDANDO SALDO → SALDO RETORNADO → SIMULAÇÃO → APROVAR SALDO → AGUARDANDO GERAR REFIN → CONFIRMAR TROCO REFIN → TROCO CONFIRMADO (ou PENDÊNCIA TOKEN) → PAGAMENTO PROCESSADO → PAGO.
- **Contrato novo:** depois do documento assinado, AGUARDANDO CONFORMIDADE/AVERBAÇÃO → CONFIRMAÇÃO BANCO → PAGAMENTO PROCESSADO → PAGO.
  - As etapas de saldo e de refin dão 409 (NEW_CREDIT_UNAVAILABLE_STATUSES).
  - Pedir AGUARDANDO SALDO vira, sem aviso, CONFORMIDADE/AVERBAÇÃO.
- **Compra de dívida:** AGUARDANDO CONFORMIDADE → CONFIRMAÇÃO BANCO → AGUARDANDO PAGAMENTO DO BOLETO → BOLETO PAGO → AGUARDANDO AVERBAÇÃO → PAGAMENTO PROCESSADO → PAGO.
- **INSS/SIAPE:** VERIFICANDO RESTRIÇÃO → GERAR TOKEN PORT → AGUARDANDO AVALIAÇÃO TOKEN → AGUARDANDO SALDO → … → APROVAR SALDO → AGUARDANDO PG SALDO → AGUARDANDO GERAR REFIN → CONFIRMAR TROCO REFIN → GERAR TOKEN REFIN → PAGAMENTO PROCESSADO.
  - Os status antigos passam pela ponte INSS_SIAPE_LEGACY_BRIDGE.
  - Uma rotina a cada 10 minutos (services/inssSiapeSimulationDeadline.ts) passa para SALDO NEGADO o contrato parado há mais de 2 dias em SIMULAÇÃO.

Status fora do fluxo do contrato: 409. Trocar OPERACAO ou TIPO quando a etapa atual não existe no fluxo novo: 409.

## Quem muda o quê (PATCH /contract/update, usecases/UpdateContract.ts)
Admin, Coordenador Geral e o colaborador de IA não passam pela lista de transições nem pela checagem de dono. As regras de fluxo continuam valendo para eles.

Para os demais:
- Transição fora da lista: 400 "O status X aceita apenas as transições: …".
- Status só da equipe (admin, Coordenador Geral, operacional): os outros recebem 403. São eles:
  - ANALISE AGENCIA, AGUARDANDO SALDO, SALDO RETORNADO, APROVAR SALDO, TROCO CONFIRMADO, PAGAMENTO PROCESSADO;
  - as etapas de token e de PG saldo, conformidade, boleto e averbação.
- Status só do vendedor dono do cliente (client.colaboratorId): os outros recebem 403. São eles: ASSINATURA CLIENTE, REFIN ASSINADO, ANEXAR DOCUMENTO ASSINADO, SIMULAÇÃO, CONFIRMAR TROCO REFIN, PENDÊNCIA TOKEN e PENDÊNCIA ANÁLISE.
- AGUARDANDO GERAR REFIN é compartilhado: a equipe, o Coordenador da loja ou o vendedor dono.
- Um status sem dono definido (ex.: VERIFICANDO AGENCIA) não tem lista de transições.

Casos especiais:
- A equipe força PENDÊNCIA ou PENDÊNCIA ANÁLISE de qualquer ponto e cancela qualquer pendência.
- Redigitar (de AGUARDANDO SALDO ou APROVAR SALDO para VERIFICANDO RESTRIÇÃO) é só da equipe e limpa a dataSaldo.
- Sair de PENDÊNCIA com o cadastro incompleto dá 409 com a lista do que falta.

Automações dentro do PATCH:
- Quem não é admin e muda um campo financeiro numa etapa de saldo faz o contrato voltar para SALDO RETORNADO.
- Em SALDO RETORNADO, com final_value maior que zero, taxaDestino e margem, o contrato vai sozinho para SIMULAÇÃO.
- Ir para SALDO RETORNADO exige dataSaldo (senão, 409).
- Aprovar o saldo é só do vendedor dono.

Por campo:
- estimated_rate: só admin e Coordenador Geral.
- VALOR_QUITACAO: o vendedor não pode alterar.
- taxaDestino e contabil: só a equipe.
- dataSaldo: a equipe; o operacional só em AGUARDANDO SALDO.

Efeitos de cada troca de status:
- statusUpdatedAt.
- paidAt na primeira vez que o contrato vira PAGO; depois nunca é sobrescrito.
- ContractStatusChange (source: manual, automation, import ou eve).
- Comissão (Commission/commissionSync.ts):
  - PREVISTA quando o status conta (AGUARDANDO SALDO na portabilidade da CAIXA, PAGO no resto);
  - PAGA em PAGO;
  - ESTORNADA em CANCELADO ou SALDO NEGADO.
- Aviso pelo WebSocket e um History "X alterou … (antes → depois)".

Documento assinado (POST /client/upload-document, Client/services/signedDocumentFlow.ts):
- Só é aceito nas etapas de documento, saldo ou conformidade (senão, 409) e só o vendedor dono anexa (senão, 403).
- resolveSignedDocumentNextStatus escolhe o próximo status: AGUARDANDO CONFORMIDADE na compra de dívida, CONFORMIDADE/AVERBAÇÃO no contrato novo e AGUARDANDO SALDO no resto.

Outros caminhos que mudam status: a importação AngelBank (POST /angelbank/import) e a sincronização do cadastro do cliente (services/syncClientContractStatus.ts).

## Listagem (usecases/ListContracts.ts, repositorie/PrismaContractRepositorie.ts)
Query:
- take (tamanho da página) e step (deslocamento).
- cpf, name, bank (por trecho), colaboratorId.
- archived=exclude|only. Arquivados = CANCELADO, SALDO NEGADO e NEGAR SALDO.
- sort=updated|oldest.

filters (JSON, services/contractListFilters.ts):
- statuses[] e operationKind (NOVO|PORTABILIDADE|COMPRA_DIV|PORT_INSS|PORT_SIAPE).
- banks[], agencias[] e convenio (trecho do TIPO).
- storeId ("__none__" = sem loja).
- authPort, comite, comiteStatus, mega=with|without, megaProposal.
- dataSaldoFrom/To e dataPagSdFrom/To (AAAA-MM-DD); createdFromAt/ToAt (ISO).
- editedBy {colaboratorId,from,to}.
- Cada lista tem no máximo 60 itens.

Busca: CPF, nome e número do contrato vêm do JSON clientInformation, sem diferenciar acento nem maiúsculas (services/contractSearchPage.ts).

Ordem padrão: primeiro AGUARDANDO SALDO com Data do Saldo de 2 dias ou mais atrás; depois createdAt desc.

Quem vê:
- Admin: tudo.
- Vendedor: só os dele (o colaboratorId é forçado).
- Coordenador: as lojas dele; sem loja, nada.
- Coordenador Geral e Operacional: tudo.
- Cliente: os contratos dele.
- Outros papéis: 403.

O responsável efetivo, nesta ordem: oldContractAssignment, o dono do cliente, o colaborador da Mega.

Resposta: 200 com um array de contratos, mais os cabeçalhos X-Total-Count, X-Contract-Filters e X-Contract-Sort. Sem take, ou com mais de 1000 linhas, a listagem conta como exportação completa: com EXPORT_LIMIT_FULL_CONTRACT_LIST ligado, dá 429 EXPORT_LIMIT.

Outros acessos:
- Agentes do Triunfo AI usam as ferramentas criar_contrato e atualizar_contrato (Agent/services/agentContractTools.ts), que chamam os mesmos usecases. As rotas POST e PATCH diretas ficam bloqueadas para eles.
- AngelBridge: /bridge/:key com GET, POST e PATCH ?contractId=. Age como o colaborador dono do cartão e tem cotas por plano.

## Chamando a API (ferramenta requests_http, api "angelcor")
- Passe só o caminho, com o id na query: /contract/find?contractId=ID. O endereço e o token já estão configurados.
- O corpo é JSON em snake_case, com os nomes exatos desta página. Números vão como números: 350.5, não "350,50".
- Use SÓ os dados que o usuário deu. NUNCA invente cliente, CPF, nome, e-mail, endereço, clientId nem proposalId: se ele não deu, deixe o campo de fora.
- Faltou um obrigatório (status com observations, bank, installment_value, installment_count, estimated_rate, final_value)? Pergunte antes de enviar.
- Para mudar um contrato: GET /contract/find?contractId=ID primeiro, depois PATCH /contract/update?contractId=ID com só os campos que mudam.
- Formato da criação (os <...> são os dados DO USUÁRIO; nunca copie valores de exemplo): POST /contract/create-contract com {"status":{"status":"<status>","observations":"<observação>"},"bank":"<banco>","installment_value":<parcela>,"installment_count":<nº de parcelas>,"estimated_rate":<taxa>,"final_value":<valor final>}.
- Listagem: GET /contract/list?take=10 (sempre com take, senão conta como exportação completa e pode dar 429).

## Glossário
- **Cliente:** Client. No contrato, clientId mais uma cópia em clientInformation.
- **Colaborador:** Colaborator.function (Vendedor, Coordenador, COORDENADOR GERAL, Operacional, Financeiro). O dono do contrato é client.colaboratorId.
- **Convênio:** Contract.TIPO (texto livre). Convenio.tipoConvenio (INSS, SIAPE, ESTADUAL, MUNICIPAL) é do simulador e NÃO decide o fluxo.
- **Banco:** bank, texto "código | nome | …". bancoPortabilidade é o banco de origem.
- **Operação:** OPERACAO, texto livre: PORTABILIDADE…, CONTRATO NOVO, COMPRA DIV ou os tipos S3.
- **Parcela:** installment_value.
- **Prazo:** installment_count e os campos prazo*.
- **Taxa:** estimated_rate (taxa de origem) e taxaDestino.
- **Saldo:**
  - VALOR_QUITACAO é o saldo devedor ou quitação (texto);
  - final_value é o saldo retornado ou valor final;
  - SALDO_APROXIMADO.
- **Troco:** o valor líquido para o cliente, em simulations (trocoLiquido).
- **Mega:** Proposal, ligada ao contrato por proposalId.
- **Simulação:** o JSON Contract.simulations, mais o model Simulation e a ligação SimulationContract.

## Armadilhas
- Texto livre comparado por trecho: "INSS" ou "SIAPE" em qualquer parte do TIPO muda o fluxo. Banco, agência e convênio são filtrados com contains.
- Trocar OPERACAO ou TIPO no PATCH pode dar 409.
- NEGAR SALDO é o nome antigo de SALDO NEGADO. "Análise Triunfo" é o nome na tela para VERIFICANDO RESTRIÇÃO.
- O Coordenador Geral é tratado como vendedor na criação (o status é forçado) e como admin na edição.
- Falha do repositório na criação vira 500 genérico: confira os campos obrigatórios do Prisma.
- Estourar os limites financeiros mais de 6 vezes bane o colaborador: nunca teste com valores fora do limite numa conta real.
- Os campos sensíveis de colaborador são filtrados na resposta (protectColaboratorSensitiveFields).
- Mais arquivos de serviço em app/core/Contract/services/: contractStatusGroups, contractStatusHistory e syncClientContractStatus.
- Fora da pasta de contratos, as permissões ficam em shared/colaboratorAccessScope.ts.
