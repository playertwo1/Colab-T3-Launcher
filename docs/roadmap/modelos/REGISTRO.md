# Registro e medição v1

## Por tentativa

Uma linha JSONL por tentativa planejada, inclusive interrupções. Chave única (campanha, configuração, fase, sessão, caso, repetição). Manifesto congelado lista as chaves esperadas. Horário UTC para auditoria e relógio monotônico do PC para durações. Nunca guarde prompts reais, tokens de acesso, nomes pessoais, caminhos privados, IDs de VM ou logs brutos de autenticação.

| Grupo | Campos obrigatórios |
|---|---|
| Identidade | schema_version, campaign_id, config_id, phase, session_alias, case_id, repetition, started_utc, source (real ou fixture) |
| Configuração vinculada por config_id | model_tag, digest, weights, container, template_hash, gpu_requested, gpu_actual, vram_total_mib, ctx_requested, ctx_effective, kv_type, flash, parallel, versions, prompt_hash, suite_hash |
| Resultado | status (PASS, FAIL, NÃO TESTADO), reason, technical_ok, solved, tools_ok, first_pass, scope_violation, invalid_calls, tool_calls, tests_passed, tests_total, evidence_ref |
| Desempenho | cold, ttft_s, duration_s, load_s, prompt_tokens, eval_count, eval_duration_ns, tps, vram_peak_mib, gpu_util_pct, cpu_process_pct, processor, offload, truncation |
| Sessões em arquivo separado | session_alias, config_id, allocated, usage_start_utc, usage_end_utc, balance_before, balance_after, rate_uc_h, other_consumers, stop_confirmed, uc_observed, attribution_ok |

Campos não aplicáveis ou desconhecidos recebem null e motivo. Nunca zero por falha de leitura. Dados agregados de sessão não são repetidos por tarefa. Manifesto de configuração contém versões e hashes. Uma tentativa falha permanece no denominador. Retry tem nova chave e fica fora do lote original. Não executado não é falha observada.

## Procedimento

1. P fixo para velocidade, chat limpo via API Ollama em streaming pelo túnel local, sem ferramentas. “Escreva os números de 1 a 100 em ordem crescente, separados por vírgulas, sem comentário.” Limite 512 tokens. Verifique a sequência inteira após normalizar espaços. Temperatura 0 e seed 42 onde suportado. Anote opções ignoradas. Frio exige modelo descarregado antes da chamada, quente exige residente. Se o launcher já aqueceu o modelo, descarregue apenas o seu modelo na sessão dedicada antes de P frio. Não inclua download no TTFT.
2. TTFT = tempo do envio até primeiro fragmento de conteúdo visível não vazio, excluindo raciocínio e eventos de papel. Resultado final requer conclusão normal e texto útil. TPS = eval_count × 10⁹ / eval_duration_ns na [API chat](https://docs.ollama.com/api/chat). Não use duração total como geração. Conteúdo de raciocínio pode entrar em eval_count. Registre separado de texto visível. Em T3 meça também duração de ponta a ponta com ferramentas. Sem streaming observável, TTFT indisponível.
3. Amostre nvidia-smi e processo Ollama/runner a cada segundo durante P e F. Registre pico de VRAM do dispositivo e mediana de utilização. CPU do processo em % de um núcleo pode ultrapassar 100. Cruze ollama ps e [API ps](https://docs.ollama.com/api/ps), modelo e digest. size_vram indica residência, não percentual de computação. Sem evidência suficiente marque indeterminado. Não confunda CPU de tokenização com pesos descarregados na CPU.
4. [colab usage](https://github.com/googlecolab/google-colab-cli/blob/main/docs/04_automation_and_utility.md) antes e depois por sessão. UC observada = saldo inicial menos final, apenas sem outros consumidores, recarga ou variação ambígua. Delta zero abaixo da resolução não comprova gratuidade. Estimativa por taxa × horas aparece separada e não pontua. Não tratar como crédito Cloud nem franquia mensal. Eventual exportação OpenUsage só recebe agregados locais de saldo, taxa, hora e disponibilidade.
5. Reporte n, mediana e p95 por posto ceil(0,95n), falhas separadas, frio e quente separados. Com n pequeno sinalize p95 exploratório. Falha técnica inclui timeout, HTTP inválido, crash, loop ou ausência de resposta final. Resposta útil errada pode ser tecnicamente válida. Indisponibilidade de GPU antes de inferência é falha de alocação, sem nota do modelo.
