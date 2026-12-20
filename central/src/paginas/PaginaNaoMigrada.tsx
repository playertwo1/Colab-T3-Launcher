interface PropsPaginaNaoMigrada {
  nome: string;
}

/** Aviso honesto para páginas que ainda existem só na versão WPF. */
export function PaginaNaoMigrada({ nome }: PropsPaginaNaoMigrada) {
  return (
    <section aria-labelledby="titulo-pagina">
      <h1 id="titulo-pagina" className="text-2xl font-semibold">
        {nome}
      </h1>
      <div className="mt-6 rounded-lg border border-borda bg-superficie p-5">
        <p className="font-medium">Ainda não migrada — use a versão WPF</p>
        <p className="mt-2 text-sm text-texto-suave">
          Esta página ainda não foi portada para a Central em Rust. Até a migração chegar aqui, use a versão WPF.
        </p>
      </div>
    </section>
  );
}
