/**
 * What's new in each version (#180), shown once after an update and from
 * Settings → About. Written with each release, in both languages: a text
 * missing in either fails `npm run check`. Nothing downloaded is shown.
 *
 * A release adds its entry on top and drops the oldest beyond `MAX_SHOWN`
 * (src/splash/versions.ts), with its images. An image is a release note's
 * picture squeezed to about 50 KB (a JPEG flattened on `--surface-solid`).
 * A version with no `items` is fixes only: the update screen stays as it
 * was, with a small "What changed" that opens this list.
 */

import type { Language } from "../shared/i18n";
import type { IslandTab, SettingsPage } from "../shared/ipc";
import history from "./news/v0.12.0-history.jpg";
import island from "./news/v0.12.0-island.jpg";
import mascot from "./news/v0.12.0-mascot.jpg";
import review from "./news/v0.12.0-review.jpg";
import code from "./news/v0.13.0-code.jpg";
import ferlo from "./news/v0.13.0-ferlo.jpg";
import home from "./news/v0.13.0-home.jpg";
import tasks from "./news/v0.13.0-tasks.jpg";
import files from "./news/v0.14.0-files.jpg";
import merge from "./news/v0.14.0-merge.jpg";
import plan from "./news/v0.14.0-plan.jpg";
import runs from "./news/v0.14.0-runs.jpg";

type Text = Record<Language, string>;
/** The island's tabs always there: PRs needs GitHub, and Atlantis a pull request it ran on since Ferlo started. */
type AlwaysTab = Extract<IslandTab, "notices" | "agents">;

export interface Release {
  version: string;
  /** The release day, as `YYYY-MM-DD`. */
  date: string;
  /** What there is to see, one to four; `where` it is, a page of Settings or a tab of the island ("See where it is ›", #265). */
  items: { title: Text; text: Text; image?: string; where?: { settings: SettingsPage } | { island: AlwaysTab } }[];
  fixes: Text[];
}

export const RELEASES: Release[] = [
  {
    version: "0.14.0",
    date: "2026-12-29",
    items: [
      {
        image: files,
        title: { en: "GitHub, inside Ferlo", pt: "O GitHub dentro do Ferlo" },
        where: { settings: "github" },
        text: {
          en: "PRs is now GitHub. A click on a pull request opens its page: the conversation, the commits and every changed file, in one column or side by side. The + on a line says something there, and it all goes with your review. Approve lights up once you marked every file as seen. Code shows the folders and files of your repositories.",
          pt: "A aba PRs agora é GitHub. Um clique num PR abre a página dele: a conversa, os commits e todos os arquivos alterados, em uma coluna ou lado a lado. O + numa linha comenta ali, e tudo vai junto com a sua revisão. O Aprovar acende quando você marcou todos os arquivos como vistos. Código mostra as pastas e os arquivos dos seus repositórios.",
        },
      },
      {
        image: runs,
        title: { en: "What is running, live", pt: "O que está rodando, ao vivo" },
        text: {
          en: "A pull request's page shows all that runs on it: the tests, other apps' checks and Atlantis, step by step. Its Actions tab has each job's log, opened at the error, and Run again. Actions, beside Pull requests, has the runs of the whole repository.",
          pt: "A página do PR mostra tudo o que roda nele: os testes, os checks de outros apps e o Atlantis, etapa por etapa. A guia Actions tem o log de cada job, aberto no erro, e o Rodar de novo. Actions, ao lado de Pull requests, tem as execuções do repositório inteiro.",
        },
      },
      {
        image: plan,
        title: { en: "Atlantis, one project at a time", pt: "O Atlantis, um projeto de cada vez" },
        text: {
          en: "The Atlantis tab of a pull request has the whole plan by project: each resource field by field, why it is replaced, and the outputs. When one project fails, plan only that one again, and apply only the ones you want.",
          pt: "A guia Atlantis do PR tem o plan inteiro por projeto: cada recurso campo a campo, por que ele é recriado, e os outputs. Quando um projeto falha, rode o plan só dele, e aplique só os que quiser.",
        },
      },
      {
        image: merge,
        title: { en: "Merge, by GitHub's rules", pt: "O merge, com as regras do GitHub" },
        text: {
          en: "The page lists what is missing for the merge: approvals, checks, conversations, conflicts, who may merge. With nothing missing, Merge… asks how, and merges. What Atlantis planned must be applied first, and no rule is ever skipped, not even for an admin.",
          pt: "A página lista o que falta para o merge: aprovações, checks, conversas, conflitos, quem pode fazer. Sem nada faltando, Fazer o merge… pergunta como, e faz. O que o Atlantis planejou precisa estar aplicado antes, e nenhuma regra é furada, nem por quem é admin.",
        },
      },
    ],
    fixes: [
      {
        en: "A review sent from Ferlo is yours alone on GitHub: it no longer ends with \"Sent with Ferlo\".",
        pt: "Uma revisão enviada pelo Ferlo é só sua no GitHub: ela não termina mais com \"Sent with Ferlo\".",
      },
    ],
  },
  {
    version: "0.13.1",
    date: "2026-12-28",
    items: [],
    fixes: [
      {
        en: "A failed action's notice can be let go in PRs: Ignore on each one, or ignore all. It also leaves by itself once the action passes or its branch is gone.",
        pt: "O aviso de uma action que falhou pode sair em PRs: Ignorar em cada um, ou ignorar todos. Ele também sai sozinho quando a action passa ou o ramo é apagado.",
      },
      {
        en: "See the error opens the run that failed, not the repository's list.",
        pt: "Ver o erro abre a execução que falhou, não a lista do repositório.",
      },
      {
        en: "Ferlo's guide through the island also shows on a new install, and goes through Tasks, Notes and PRs. Settings → About plays it again.",
        pt: "O guia do Ferlo pela ilha também aparece em quem instala agora, e passa por Tarefas, Notas e PRs. Ajustes → Sobre mostra de novo.",
      },
    ],
  },
  {
    version: "0.13.0",
    date: "2026-12-28",
    items: [
      {
        image: home,
        title: { en: "The new island", pt: "A ilha nova" },
        where: { island: "notices" },
        text: {
          en: "Closed, it says one thing at a time: what waits for you. A click opens the talk with Ferlo; another opens it all, with Home, Tasks, Notes, Agents, PRs, Atlantis, Jira, Cleanup and Settings at the side, and Music on the Mac. Minimize, always in the top right corner, makes it small again; opened again within half an hour, it is where you were.",
          pt: "Fechada, ela diz uma coisa de cada vez: o que espera por você. Um clique abre a conversa com o Ferlo; outro abre tudo, com Início, Tarefas, Notas, Agentes, PRs, Atlantis, Jira, Limpeza e Ajustes do lado, e Música no Mac. O Minimizar, sempre no canto de cima à direita, deixa ela pequena de novo; aberta outra vez em até meia hora, ela está onde você parou.",
        },
      },
      {
        image: ferlo,
        title: { en: "Ask Ferlo, in your own words", pt: "Peça ao Ferlo, do seu jeito" },
        text: {
          en: "One line can ask for several things: a reminder, a note, a Jira card, a change in Settings. The JiraBot looks after your cards and Confluence pages, and the ObsidianBot after your notes. What changes something there shows first, and waits for your Allow.",
          pt: "Uma frase pode pedir várias coisas: um lembrete, uma nota, um card do Jira, uma mudança nos Ajustes. O JiraBot cuida dos seus cards e das páginas do Confluence, e o ObsidianBot das suas notas. O que muda algo lá aparece antes, e espera o seu Permitir.",
        },
      },
      {
        image: code,
        title: { en: "The code beside the conversation", pt: "O código ao lado da conversa" },
        where: { island: "agents" },
        text: {
          en: "Follow what Claude Code and Codex do, step by step, with the project's folders and each change beside it. Edit a file right there, open the terminal in the project's folder, and create the pull request with who approves, by a click or just asking.",
          pt: "Acompanhe o que o Claude Code e o Codex fazem, passo a passo, com as pastas do projeto e cada mudança do lado. Edite um arquivo ali mesmo, abra o terminal na pasta do projeto, e crie o PR com quem aprova, num clique ou só pedindo.",
        },
      },
      {
        image: tasks,
        title: { en: "Tasks and reminders", pt: "Tarefas e lembretes" },
        text: {
          en: "Write it your way, \"meeting with Ana tomorrow at 2pm, important\", and Ferlo reads the day, the hour and the urgency. At its time the island tells you, and an urgent one rings again until you answer.",
          pt: "Escreva do seu jeito, \"reunião com a Ana amanhã às 14h, importante\", e o Ferlo entende o dia, a hora e a urgência. Na hora, a ilha avisa, e um urgente toca de novo até você responder.",
        },
      },
    ],
    fixes: [
      {
        en: "An agent that waits for you is no longer forgotten after 30 minutes, and a click on Allow is no longer lost when an agent takes a step while you press.",
        pt: "Um agente que espera por você não é mais esquecido depois de 30 minutos, e um clique em Permitir não se perde mais quando um agente dá um passo na mesma hora.",
      },
      {
        en: "Lighter: closed and with nothing going on, the island rests, and with agents at work it takes a third of the processor it took, or less.",
        pt: "Mais leve: fechada e sem nada acontecendo, a ilha descansa, e com agentes trabalhando ela usa um terço do processador que usava, ou menos.",
      },
    ],
  },
  {
    version: "0.12.1",
    date: "2026-12-14",
    items: [],
    fixes: [
      {
        en: "Windows, island in a bottom corner: it no longer jumps out of its place as it opens or while its grip is held.",
        pt: "Windows, ilha num canto de baixo: ela não pula mais de lugar ao abrir nem com a alça segura.",
      },
    ],
  },
  {
    version: "0.12.0",
    date: "2026-12-06",
    items: [
      {
        image: island,
        title: { en: "A new island", pt: "Uma ilha nova" },
        where: { island: "notices" },
        text: {
          en: "The tabs stay put: Notices and Agents always, PRs with GitHub, Atlantis once it runs on a pull request, each with its count in the color of the most urgent; drag one to move it. Each kind of notice has a box that says what it is, notices arrive in line, one after another, and a number on the mascot counts what you have not seen.",
          pt: "As abas ficam no lugar: Avisos e Agentes sempre, PRs com o GitHub, Atlantis assim que ele roda num PR, cada uma com a contagem na cor do mais urgente; arraste uma para mudá-la de lugar. Cada tipo de aviso tem uma caixa que diz o que ele é, os avisos chegam em fila, um depois do outro, e um número no mascote conta o que você ainda não viu.",
        },
      },
      {
        image: history,
        title: { en: "Every conversation, in Agents", pt: "Todas as conversas, em Agentes" },
        where: { island: "agents" },
        text: {
          en: "All lists every Claude Code and Codex conversation on this computer, by day, with a search. A click opens its history: what you wrote, the answers, each command and file; Continue goes on with it in the island's terminal. The box, now at the top of Agents, starts a new conversation with each message.",
          pt: "Todas lista cada conversa do Claude Code e do Codex neste computador, por dia, com busca. Um clique abre o histórico: o que você escreveu, as respostas, cada comando e arquivo; Continuar segue com ela no terminal da ilha. A caixa, agora no topo de Agentes, começa uma conversa nova a cada mensagem.",
        },
      },
      {
        image: review,
        title: { en: "GitHub, from the island", pt: "O GitHub pela ilha" },
        where: { settings: "github" },
        text: {
          en: "Mentions, comments and change requests arrive with who did it: change requests within seconds, the others usually within a minute. Approve… and Request changes… on a review request, Reply… on a comment, Run plan and Apply… on a pull request's Atlantis line: all go as your account, and a review or an apply asks first.",
          pt: "Menções, comentários e pedidos de mudança chegam com quem fez: pedidos de mudança em segundos, os outros em geral em até um minuto. Aprovar… e Pedir mudanças… num pedido de revisão, Responder… num comentário, Rodar plan e Aplicar… na linha do Atlantis de um PR: tudo vai como a sua conta, e uma revisão ou um apply pergunta antes.",
        },
      },
      {
        image: mascot,
        title: { en: "Your mascot has volume", pt: "O seu mascote tem volume" },
        where: { settings: "island" },
        text: {
          en: "Its face follows the mouse over a thicker body; clicks make it happy, dizzy or angry, each with its sound, and it comes in three sizes. Settings is new too: a sidebar with a search, previews for the choices, and a light look when the system is light.",
          pt: "O rosto segue o mouse sobre um corpo mais grosso; os cliques o deixam feliz, tonto ou bravo, cada um com o seu som, e ele vem em três tamanhos. Os Ajustes também são novos: uma barra lateral com busca, prévias para as escolhas e um visual claro quando o sistema está claro.",
        },
      },
    ],
    fixes: [
      {
        en: "Always is no longer offered for interpreters and package runners (python -c, node -e, npx…) or for a command that asks to run outside the sandbox. Rules saved for them stop applying.",
        pt: "Sempre não é mais oferecido para interpretadores e executores de pacotes (python -c, node -e, npx…) nem para um comando que pede para rodar fora do sandbox. As regras salvas para eles deixam de valer.",
      },
      {
        en: "An agent no longer waits almost two minutes for an answer Ferlo was never going to give.",
        pt: "Um agente não espera mais quase dois minutos por uma resposta que o Ferlo nunca ia dar.",
      },
      {
        en: "Windows: the request box no longer loses the keyboard while you type.",
        pt: "Windows: a caixa de pedido não perde mais o teclado enquanto você digita.",
      },
      {
        en: "A double click on an approval card no longer answers the next one too.",
        pt: "Um clique duplo num cartão de aprovação não responde mais o próximo também.",
      },
    ],
  },
];
