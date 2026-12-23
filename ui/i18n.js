// Interface translations. One phrase per line: English | Español | Português | Français.
// The screens are written in English; localize() swaps the text after each render.
// {} stands for a changing part and keeps its order. A missing phrase stays in English.
const PHRASES = `
Today | Hoy | Hoje | Aujourd’hui
Yesterday | Ayer | Ontem | Hier
Recent | Recientes | Recentes | Récentes
now | ahora | agora | en cours
Record | Grabar | Gravar | Enregistrer
Stop | Detener | Parar | Arrêter
Stop and save | Detener y guardar | Parar e salvar | Arrêter et enregistrer
Pause | Pausar | Pausar | Pause
Resume | Reanudar | Retomar | Reprendre
Paused | En pausa | Em pausa | En pause
Open Waffle | Abrir Waffle | Abrir o Waffle | Ouvrir Waffle
Hide to tray | Ocultar en la bandeja | Ocultar na bandeja | Masquer dans la zone de notification
Show the recorder bar | Mostrar la barra de grabación | Mostrar a barra de gravação | Afficher la barre d’enregistrement
Switch light or dark | Cambiar entre claro y oscuro | Alternar entre claro e escuro | Passer du clair au sombre
Minimize | Minimizar | Minimizar | Réduire
Maximize | Maximizar | Maximizar | Agrandir
Restore | Restaurar | Restaurar | Restaurer
Close | Cerrar | Fechar | Fermer
Update {} | Actualizar a {} | Atualizar para {} | Installer {}
Language | Idioma | Idioma | Langue
Languages | Idiomas | Idiomas | Langues
Detect language | Detectar idioma | Detectar idioma | Détecter la langue
Language of names and summaries | Idioma de nombres y resúmenes | Idioma dos nomes e resumos | Langue des titres et résumés
Same as transcript | Igual que la transcripción | Igual à transcrição | Comme la transcription
What to record | Qué grabar | O que gravar | Que faut-il enregistrer
Microphone and speakers | Micrófono y altavoces | Microfone e alto-falantes | Micro et haut-parleurs
Microphone only | Solo micrófono | Só o microfone | Micro seulement
Speakers only | Solo altavoces | Só os alto-falantes | Haut-parleurs seulement
Meetings | Reuniones | Reuniões | Réunions
Calendar | Calendario | Calendário | Agenda
Memory | Memoria | Memória | Mémoire
Settings | Ajustes | Configurações | Réglages
Search meetings | Buscar reuniones | Buscar reuniões | Rechercher une réunion
{} found | {} encontradas | {} encontradas | {} trouvées
Import a WAV file | Importar un archivo WAV | Importar um arquivo WAV | Importer un fichier WAV
New note | Nota nueva | Nova nota | Nouvelle note
Delete meeting | Eliminar reunión | Excluir reunião | Supprimer la réunion
Delete {} | Eliminar {} | Excluir {} | Supprimer {}
Delete | Eliminar | Excluir | Supprimer
Delete "{}"? Its transcript, notes and audio can't be recovered. | ¿Eliminar "{}"? No podrás recuperar la transcripción, las notas ni el audio. | Excluir "{}"? A transcrição, as notas e o áudio não poderão ser recuperados. | Supprimer « {} » ? La transcription, les notes et l’audio seront perdus.
Rename speaker "{}" across this meeting: | Nuevo nombre para "{}" en toda la reunión: | Novo nome para "{}" em toda a reunião: | Nouveau nom de « {} » dans toute la réunion :
No meetings yet | Aún no hay reuniones | Nenhuma reunião ainda | Aucune réunion pour l’instant
Press Record to capture a call or an in-person conversation. | Pulsa Grabar para capturar una llamada o una conversación en persona. | Clique em Gravar para capturar uma chamada ou uma conversa presencial. | Cliquez sur Enregistrer pour capter un appel ou une conversation en personne.
Audio saved | Audio guardado | Áudio salvo | Audio enregistré
Audio kept {} days | El audio se guarda {} días | Áudio mantido por {} dias | Audio conservé {} jours
Set how long audio is kept in Settings | Elige en Ajustes cuánto tiempo se guarda el audio | Escolha nas Configurações por quanto tempo o áudio é mantido | Choisissez la durée de conservation dans les Réglages
Transcribing {}% ({} of {}) | Transcribiendo {} % ({} de {}) | Transcrevendo {}% ({} de {}) | Transcription {} % ({} sur {})
Transcribing {}% | Transcribiendo {} % | Transcrevendo {}% | Transcription {} %
You can keep using Waffle while this runs. | Puedes seguir usando Waffle mientras tanto. | Você pode continuar usando o Waffle enquanto isso. | Vous pouvez continuer à utiliser Waffle pendant ce temps.
Listening. Words appear here as people speak. | Escuchando. Las palabras aparecen aquí a medida que hablan. | Ouvindo. As palavras aparecem aqui conforme as pessoas falam. | À l’écoute. Les mots s’affichent ici au fil de la conversation.
No transcript yet | Aún no hay transcripción | Ainda não há transcrição | Pas encore de transcription
No transcript yet. | Aún no hay transcripción. | Ainda não há transcrição. | Pas encore de transcription.
The audio is saved ({}). Transcribe it with {}, or pick another model first. | El audio está guardado ({}). Transcríbelo con {} o elige antes otro modelo. | O áudio está salvo ({}). Transcreva com {} ou escolha antes outro modelo. | L’audio est enregistré ({}). Transcrivez-le avec {} ou choisissez d’abord un autre modèle.
Transcribe audio | Transcribir audio | Transcrever áudio | Transcrire l’audio
Change model | Cambiar modelo | Trocar modelo | Changer de modèle
Getting transcription ready | Preparando la transcripción | Preparando a transcrição | Préparation de la transcription
Ready to record | Listo para grabar | Pronto para gravar | Prêt à enregistrer
Set up transcription first | Primero configura la transcripción | Configure a transcrição primeiro | Configurez d’abord la transcription
Waffle listens to this computer directly. No bot joins the call. | Waffle escucha directamente este computador. Ningún bot entra a la llamada. | O Waffle ouve este computador diretamente. Nenhum robô entra na chamada. | Waffle écoute directement cet ordinateur. Aucun robot ne rejoint l’appel.
Set up transcription | Configurar transcripción | Configurar transcrição | Configurer la transcription
Setup guide | Guía de configuración | Guia de configuração | Guide de configuration
Your notes | Tus notas | Suas notas | Vos notes
Anything worth remembering. Summaries follow your notes. | Lo que valga la pena recordar. Los resúmenes siguen tus notas. | O que vale a pena lembrar. Os resumos seguem suas notas. | Ce qui mérite d’être retenu. Les résumés suivent vos notes.
Speakers | Participantes | Participantes | Intervenants
Rename {} | Cambiar el nombre de {} | Renomear {} | Renommer {}
Summary | Resumen | Resumo | Résumé
Summary style | Estilo del resumen | Estilo do resumo | Style du résumé
Enhanced Notes | Notas completas | Notas completas | Notes complètes
Executive Brief & Key Takeaways | Informe ejecutivo y puntos clave | Resumo executivo e pontos principais | Synthèse et points clés
Action Items, Owners & Deadlines | Tareas, responsables y fechas | Tarefas, responsáveis e prazos | Actions, responsables et échéances
Engineering Specs & Architecture Decisions | Especificaciones y decisiones técnicas | Especificações e decisões técnicas | Spécifications et décisions techniques
Sales / Customer Discovery Insights | Hallazgos de ventas y clientes | Descobertas de vendas e clientes | Enseignements ventes et clients
Writing… | Escribiendo… | Escrevendo… | Rédaction…
Write again | Escribir de nuevo | Escrever de novo | Réécrire
Write summary | Escribir resumen | Escrever resumo | Rédiger le résumé
Turns the transcript and your notes into a summary you can edit. | Convierte la transcripción y tus notas en un resumen que puedes editar. | Transforma a transcrição e suas notas em um resumo que você pode editar. | Transforme la transcription et vos notes en un résumé modifiable.
Written by {}. | Escrito por {}. | Escrito por {}. | Rédigé par {}.
Uses {}. | Usa {}. | Usa {}. | Utilise {}.
Done | Listo | Pronto | Terminé
Edit | Editar | Editar | Modifier
Copy | Copiar | Copiar | Copier
Copied | Copiado | Copiado | Copié
Ask | Preguntar | Perguntar | Demander
Ask about this meeting | Preguntar sobre esta reunión | Perguntar sobre esta reunião | Poser une question sur cette réunion
Ask your meetings anything | Pregúntales lo que quieras a tus reuniones | Pergunte o que quiser às suas reuniões | Interrogez vos réunions
Waffle looks through your transcripts, notes and summaries, and your AI model answers from what it finds. | Waffle busca en tus transcripciones, notas y resúmenes, y tu modelo de IA responde con lo que encuentra. | O Waffle procura nas suas transcrições, notas e resumos, e o seu modelo de IA responde com o que encontra. | Waffle cherche dans vos transcriptions, notes et résumés, et votre modèle d’IA répond à partir de ce qu’il trouve.
What is still pending, and who has it? | ¿Qué está pendiente y quién lo tiene? | O que está pendente e com quem? | Que reste-t-il à faire, et par qui ?
What did we decide in the last meeting? | ¿Qué decidimos en la última reunión? | O que decidimos na última reunião? | Qu’avons-nous décidé à la dernière réunion ?
Summarize this week | Resume esta semana | Resuma esta semana | Résumez cette semaine
Ask about your meetings | Pregunta sobre tus reuniones | Pergunte sobre suas reuniões | Posez une question sur vos réunions
New chat | Chat nuevo | Nova conversa | Nouvelle discussion
Reading your meetings… | Leyendo tus reuniones… | Lendo suas reuniões… | Lecture de vos réunions…
Attach meetings | Adjuntar reuniones | Anexar reuniões | Joindre des réunions
Searching all meetings | Busca en todas las reuniones | Procura em todas as reuniões | Recherche dans toutes les réunions
Find a meeting | Buscar una reunión | Buscar uma reunião | Chercher une réunion
No meeting has that name. | Ninguna reunión tiene ese nombre. | Nenhuma reunião tem esse nome. | Aucune réunion ne porte ce nom.
Try again | Intentar de nuevo | Tentar de novo | Réessayer
Asking {}… | Preguntando a {}… | Perguntando a {}… | Question envoyée à {}…
Writing the summary with {}… | Escribiendo el resumen con {}… | Escrevendo o resumo com {}… | Rédaction du résumé avec {}…
Find a model | Buscar un modelo | Buscar um modelo | Chercher un modèle
Models | Modelos | Modelos | Modèles
No model has that name. | Ningún modelo tiene ese nombre. | Nenhum modelo tem esse nome. | Aucun modèle ne porte ce nom.
Choose a model | Elige un modelo | Escolha um modelo | Choisissez un modèle
Another model… | Otro modelo… | Outro modelo… | Un autre modèle…
{} (newest) | {} (el más nuevo) | {} (o mais novo) | {} (le plus récent)
{} (chosen in Codex) | {} (el elegido en Codex) | {} (o escolhido no Codex) | {} (choisi dans Codex)
{} (recommended) | {} (recomendado) | {} (recomendado) | {} (recommandé)
{} (smaller) | {} (más liviano) | {} (menor) | {} (plus léger)
{} (older) | {} (anterior) | {} (anterior) | {} (ancien)
Asking for the newest models… | Buscando los modelos más nuevos… | Procurando os modelos mais novos… | Recherche des modèles les plus récents…
Couldn't get the newest models, so these are the usual ones. | No se pudo obtener la lista más nueva, así que estos son los habituales. | Não foi possível obter a lista mais nova, então estes são os habituais. | Impossible d’obtenir la liste à jour ; voici les modèles habituels.
The AI could not answer. | La IA no pudo responder. | A IA não conseguiu responder. | L’IA n’a pas pu répondre.
It didn't answer. Check that it is running. | No respondió. Comprueba que esté abierto. | Não respondeu. Verifique se está aberto. | Pas de réponse. Vérifiez qu’il est lancé.
This is what your account or app offers right now. | Esto es lo que tu cuenta o aplicación ofrece ahora mismo. | Isto é o que sua conta ou aplicativo oferece agora. | Voici ce que votre compte ou votre application propose actuellement.
Question | Pregunta | Pergunta | Question
Thinking… | Pensando… | Pensando… | Réflexion…
Include timestamps | Incluir tiempos | Incluir horários | Inclure les horaires
Copy text | Copiar texto | Copiar texto | Copier le texte
Copy JSON | Copiar JSON | Copiar JSON | Copier le JSON
Raw transcript | Transcripción sin formato | Transcrição sem formatação | Transcription brute
Transcribed with | Transcrito con | Transcrito com | Transcrit avec
Upload saved | Envío ahorrado | Envio economizado | Envoi économisé
{} KB sent | {} KB enviados | {} KB enviados | {} Ko envoyés
Silence skipped | Silencio omitido | Silêncio ignorado | Silence ignoré
{} s not transcribed | {} s sin transcribir | {} s não transcritos | {} s non transcrites
Estimated cost | Costo estimado | Custo estimado | Coût estimé
{} without savings | {} sin ahorros | {} sem economia | {} sans économies
Average delay | Demora promedio | Atraso médio | Délai moyen
{} echoes removed | {} ecos eliminados | {} ecos removidos | {} échos supprimés
Meeting title | Título de la reunión | Título da reunião | Titre de la réunion
Transcript | Transcripción | Transcrição | Transcription
Raw text | Texto simple | Texto simples | Texte brut
Details | Detalles | Detalhes | Détails
Re-transcribe | Volver a transcribir | Transcrever de novo | Retranscrire
Transcribe the saved audio again | Volver a transcribir el audio guardado | Transcrever de novo o áudio salvo | Transcrire à nouveau l’audio enregistré
Name with AI | Nombrar con IA | Nomear com IA | Nommer avec l’IA
Name this meeting from its transcript | Ponerle nombre a la reunión según su transcripción | Dar nome à reunião a partir da transcrição | Nommer la réunion d’après sa transcription
Copy document | Copiar documento | Copiar documento | Copier le document
Open meeting folder | Abrir la carpeta de la reunión | Abrir a pasta da reunião | Ouvrir le dossier de la réunion
Calendar feed | Enlace del calendario | Link do calendário | Lien de l’agenda
Connect a calendar | Conectar un calendario | Conectar um calendário | Connecter un agenda
Work week | Semana laboral | Semana útil | Semaine de travail
Week | Semana | Semana | Semaine
Month | Mes | Mês | Mois
Previous | Anterior | Anterior | Précédent
Next | Siguiente | Próximo | Suivant
Calendar link | Enlace del calendario | Link do calendário | Lien de l’agenda
Paste the .ics link from Google, Outlook or Teams | Pega el enlace .ics de Google, Outlook o Teams | Cole o link .ics do Google, Outlook ou Teams | Collez le lien .ics de Google, Outlook ou Teams
Syncing… | Sincronizando… | Sincronizando… | Synchronisation…
Sync | Sincronizar | Sincronizar | Synchroniser
Open file | Abrir archivo | Abrir arquivo | Ouvrir un fichier
Only show a date range | Mostrar solo un rango de fechas | Mostrar só um período | Afficher une période seulement
From | Desde | De | Du
To | Hasta | Até | Au
Add sample week | Agregar semana de ejemplo | Adicionar semana de exemplo | Ajouter une semaine d’exemple
Active | Activo | Ativo | Actif
Installed | Instalado | Instalado | Installé
Downloading | Descargando | Baixando | Téléchargement
Starting… | Iniciando… | Iniciando… | Démarrage…
{} of {} MB | {} de {} MB | {} de {} MB | {} sur {} Mo
Use | Usar | Usar | Utiliser
Remove | Quitar | Remover | Supprimer
Download | Descargar | Baixar | Télécharger
Hide | Ocultar | Ocultar | Masquer
Reveal | Mostrar | Mostrar | Afficher
Endpoint URL | Dirección del servicio | Endereço do serviço | Adresse du service
API Key (optional) | Clave de API (opcional) | Chave de API (opcional) | Clé d’API (facultative)
API Key | Clave de API | Chave de API | Clé d’API
API key | Clave de API | Chave de API | Clé d’API
Transcription | Transcripción | Transcrição | Transcription
Engine | Motor | Mecanismo | Moteur
Model | Modelo | Modelo | Modèle
On this computer (offline) | En este computador (sin internet) | Neste computador (sem internet) | Sur cet ordinateur (hors ligne)
This computer | Este computador | Este computador | Cet ordinateur
Languages you speak in meetings | Idiomas que hablas en las reuniones | Idiomas que você fala nas reuniões | Langues parlées dans vos réunions
Speech models | Modelos de voz | Modelos de fala | Modèles vocaux
Key saved | Clave guardada | Chave salva | Clé enregistrée
Key needed | Falta la clave | Falta a chave | Clé requise
Loading... | Cargando… | Carregando… | Chargement…
Save and load models | Guardar y cargar modelos | Salvar e carregar modelos | Enregistrer et charger les modèles
AI model | Modelo de IA | Modelo de IA | Modèle d’IA
Provider | Proveedor | Provedor | Fournisseur
Custom OpenAI-Compatible Endpoint | Otro servicio compatible con OpenAI | Outro serviço compatível com OpenAI | Autre service compatible OpenAI
Demo / Dry-Run (No API Key) | Demostración (sin clave) | Demonstração (sem chave) | Démonstration (sans clé)
Model ID | ID del modelo | ID do modelo | Identifiant du modèle
Nothing leaves this computer. A summary takes seconds for a short meeting and a few minutes for a long one. | Nada sale de este computador. Un resumen tarda segundos en una reunión corta y unos minutos en una larga. | Nada sai deste computador. Um resumo leva segundos numa reunião curta e alguns minutos numa longa. | Rien ne quitte cet ordinateur. Un résumé prend quelques secondes pour une réunion courte et quelques minutes pour une longue.
What AI does | Qué hace la IA | O que a IA faz | Ce que fait l’IA
Name meetings automatically | Nombrar reuniones automáticamente | Nomear reuniões automaticamente | Nommer les réunions automatiquement
When you stop, the start of the transcript is sent to the model above | Al detener, el inicio de la transcripción se envía al modelo de arriba | Ao parar, o início da transcrição é enviado ao modelo acima | À l’arrêt, le début de la transcription est envoyé au modèle ci-dessus
Applies the next time one is written | Se aplica la próxima vez que se escriba uno | Vale a partir do próximo que for escrito | S’applique au prochain résumé
Use memory in answers | Usar la memoria en las respuestas | Usar a memória nas respostas | Utiliser la mémoire dans les réponses
Adds related facts from earlier meetings | Agrega datos relacionados de reuniones anteriores | Acrescenta fatos relacionados de reuniões anteriores | Ajoute des faits liés issus de réunions passées
Remember decisions and tasks | Recordar decisiones y tareas | Lembrar decisões e tarefas | Retenir les décisions et les tâches
Saved to Memory when you write a summary | Se guardan en Memoria al escribir un resumen | Salvas na Memória ao escrever um resumo | Enregistrées dans Mémoire à chaque résumé
Your meetings in other AI apps | Tus reuniones en otras apps de IA | Suas reuniões em outros apps de IA | Vos réunions dans d’autres apps d’IA
Let AI apps read your meetings | Permitir que las apps de IA lean tus reuniones | Permitir que apps de IA leiam suas reuniões | Laisser les apps d’IA lire vos réunions
They can search and read, but not change anything. What they read is sent to the company behind the app | Pueden buscar y leer, pero no cambiar nada. Lo que leen se envía a la empresa que hace la app | Podem buscar e ler, mas não mudar nada. O que leem é enviado à empresa que faz o app | Elles peuvent chercher et lire, mais ne peuvent rien modifier. Ce qu’elles lisent est envoyé à l’entreprise qui fait l’app
Connect | Conectar | Conectar | Connecter
Connected | Conectada | Conectado | Connectée
Disconnect | Desconectar | Desconectar | Déconnecter
One moment… | Un momento… | Um momento… | Un instant…
Quit Claude from the icon next to the clock and open it again | Cierra Claude desde el icono junto al reloj y vuelve a abrirlo | Feche o Claude pelo ícone ao lado do relógio e abra de novo | Quittez Claude depuis l’icône près de l’horloge, puis rouvrez-le
Quit ChatGPT and open it again. In Codex, a new chat is enough | Cierra ChatGPT y vuelve a abrirlo. En Codex basta con un chat nuevo | Feche o ChatGPT e abra de novo. No Codex basta uma nova conversa | Quittez ChatGPT, puis rouvrez-le. Dans Codex, une nouvelle conversation suffit
Open a new chat in it | Abre un chat nuevo en ella | Abra uma nova conversa nele | Ouvrez-y une nouvelle conversation
That did not work. Try “Another app” in Settings → AI. | No funcionó. Prueba «Otra app» en Ajustes → IA. | Não funcionou. Tente “Outro app” em Configurações → IA. | Cela n’a pas marché. Essayez « Une autre app » dans Réglages → IA.
Ask your AI apps about your meetings | Pregúntales a tus apps de IA por tus reuniones | Pergunte aos seus apps de IA sobre suas reuniões | Interrogez vos apps d’IA sur vos réunions
Connect the ones you want. They can search and read your meetings, but not change anything. What they read is sent to the company behind the app. | Conecta las que quieras. Pueden buscar y leer tus reuniones, pero no cambiar nada. Lo que leen se envía a la empresa que hace la app. | Conecte os que quiser. Eles podem buscar e ler suas reuniões, mas não mudar nada. O que leem é enviado à empresa que faz o app. | Connectez celles que vous voulez. Elles peuvent chercher et lire vos réunions, mais ne peuvent rien modifier. Ce qu’elles lisent est envoyé à l’entreprise qui fait l’app.
You can change this later in Settings → AI. It also has the steps for other apps. | Puedes cambiarlo después en Ajustes → IA. Ahí también están los pasos para otras apps. | Você pode mudar isso depois em Configurações → IA. Lá também estão os passos para outros apps. | Vous pourrez changer cela dans Réglages → IA, où se trouvent aussi les étapes pour d’autres apps.
Try asking: | Prueba a preguntar: | Experimente perguntar: | Essayez de demander :
What did we decide in my last meeting? | ¿Qué decidimos en mi última reunión? | O que decidimos na minha última reunião? | Qu’avons-nous décidé lors de ma dernière réunion ?
The app may ask for your permission the first time. | Es posible que la app te pida permiso la primera vez. | O app pode pedir sua permissão na primeira vez. | L’app peut demander votre autorisation la première fois.
Another app | Otra app | Outro app | Une autre app
Cursor, LM Studio and most AI apps can add an “MCP server”. Paste this into the app’s MCP settings: | Cursor, LM Studio y la mayoría de las apps de IA pueden añadir un «servidor MCP». Pega esto en los ajustes de MCP de la app: | Cursor, LM Studio e a maioria dos apps de IA podem adicionar um “servidor MCP”. Cole isto nas configurações de MCP do app: | Cursor, LM Studio et la plupart des apps d’IA peuvent ajouter un « serveur MCP ». Collez ceci dans les réglages MCP de l’app :
Websites such as chatgpt.com cannot reach your computer, so this works only with apps installed on it. | Los sitios web como chatgpt.com no pueden acceder a tu computador, así que esto solo funciona con apps instaladas en él. | Sites como chatgpt.com não têm acesso ao seu computador, então isto só funciona com apps instalados nele. | Les sites web comme chatgpt.com ne peuvent pas accéder à votre ordinateur : cela ne marche qu’avec les apps qui y sont installées.
Use earlier meetings in summaries | Usar reuniones anteriores en los resúmenes | Usar reuniões anteriores nos resumos | Utiliser les réunions passées dans les résumés
Claude and Antigravity can open them while they write one for Waffle | Claude y Antigravity pueden abrirlas mientras escriben uno para Waffle | Claude e Antigravity podem abri-las enquanto escrevem um para o Waffle | Claude et Antigravity peuvent les ouvrir pendant qu’ils en rédigent un pour Waffle
Waffle App | Aplicación Waffle | Aplicativo Waffle | Application Waffle
Portable | Portátil | Portátil | Portable
Update available | Hay una actualización | Atualização disponível | Mise à jour disponible
Update and restart | Actualizar y reiniciar | Atualizar e reiniciar | Mettre à jour et redémarrer
Stop recording to update | Detén la grabación para actualizar | Pare a gravação para atualizar | Arrêtez pour mettre à jour
Stop the recording before updating. | Detén la grabación antes de actualizar. | Pare a gravação antes de atualizar. | Arrêtez l’enregistrement avant la mise à jour.
Update | Actualizar | Atualizar | Mettre à jour
Later | Más tarde | Mais tarde | Plus tard
Waffle {}, you have {} | Waffle {}, tienes la {} | Waffle {}, você tem a {} | Waffle {}, vous avez la {}
Updating... | Actualizando… | Atualizando… | Mise à jour…
Checking... | Buscando… | Verificando… | Vérification…
Check for updates | Buscar actualizaciones | Procurar atualizações | Rechercher des mises à jour
Start with Windows | Iniciar con Windows | Iniciar com o Windows | Démarrer avec Windows
Opens quietly in the system tray | Se abre en silencio en la bandeja del sistema | Abre discretamente na bandeja do sistema | S’ouvre discrètement dans la zone de notification
Repair shortcuts | Reparar accesos directos | Reparar atalhos | Réparer les raccourcis
Install | Instalar | Instalar | Installer
Data folder | Carpeta de datos | Pasta de dados | Dossier des données
Benchmarks | Pruebas de rendimiento | Testes de desempenho | Tests de performance
Quit | Salir | Sair | Quitter
Appearance | Apariencia | Aparência | Apparence
Light | Claro | Claro | Clair
Dark | Oscuro | Escuro | Sombre
Language of the app | Idioma de la aplicación | Idioma do aplicativo | Langue de l’application
Audio | Audio | Áudio | Audio
Refresh | Actualizar | Atualizar | Actualiser
Your name | Tu nombre | Seu nome | Votre nom
Microphone | Micrófono | Microfone | Micro
Default ({}) | Predeterminado ({}) | Padrão ({}) | Par défaut ({})
Speaker output | Salida de altavoces | Saída dos alto-falantes | Sortie des haut-parleurs
Automation | Automatización | Automação | Automatisation
Detect calls | Detectar llamadas | Detectar chamadas | Détecter les appels
Shows the recorder bar when a Zoom, Teams or Meet call starts | Muestra la barra de grabación cuando empieza una llamada de Zoom, Teams o Meet | Mostra a barra de gravação quando começa uma chamada do Zoom, Teams ou Meet | Affiche la barre d’enregistrement au début d’un appel Zoom, Teams ou Meet
Stop when the call ends | Detener cuando termine la llamada | Parar quando a chamada terminar | Arrêter à la fin de l’appel
Saves the recording for you | Guarda la grabación por ti | Salva a gravação para você | Enregistre la réunion pour vous
Read speaker names | Leer los nombres de los participantes | Ler os nomes dos participantes | Lire les noms des intervenants
Takes them from the call window | Los toma de la ventana de la llamada | Obtém os nomes da janela da chamada | Les récupère dans la fenêtre de l’appel
Remove echo | Eliminar eco | Remover eco | Supprimer l’écho
Drops lines your microphone picked up from the speakers | Descarta lo que el micrófono captó de los altavoces | Descarta o que o microfone captou dos alto-falantes | Écarte ce que le micro a capté des haut-parleurs
Keep running when closed | Seguir activo al cerrar | Continuar ativo ao fechar | Rester actif après la fermeture
Closing the window hides Waffle in the tray | Al cerrar la ventana, Waffle queda en la bandeja | Ao fechar a janela, o Waffle fica na bandeja | Fermer la fenêtre masque Waffle dans la zone de notification
Start as the recorder bar | Iniciar como barra de grabación | Iniciar como barra de gravação | Démarrer avec la barre d’enregistrement
Opens the small bar instead of this window | Abre la barra pequeña en lugar de esta ventana | Abre a barra pequena em vez desta janela | Ouvre la petite barre au lieu de cette fenêtre
Save audio | Guardar audio | Salvar áudio | Conserver l’audio
Needed to transcribe a meeting again | Necesario para volver a transcribir una reunión | Necessário para transcrever uma reunião de novo | Nécessaire pour retranscrire une réunion
Keep audio for | Guardar el audio durante | Manter o áudio por | Conserver l’audio pendant
Transcripts are kept until you delete them | Las transcripciones se guardan hasta que las elimines | As transcrições ficam salvas até você excluir | Les transcriptions restent jusqu’à leur suppression
3 days | 3 días | 3 dias | 3 jours
7 days | 7 días | 7 dias | 7 jours
14 days | 14 días | 14 dias | 14 jours
30 days | 30 días | 30 dias | 30 jours
Forever | Siempre | Sempre | Toujours
Speech | Voz | Fala | Voix
AI | IA | IA | IA
App and audio | Aplicación y audio | Aplicativo e áudio | Application et audio
Nothing saved yet. Write a summary for a meeting, or tell Waffle something below. | Aún no hay nada guardado. Escribe el resumen de una reunión o dile algo a Waffle abajo. | Nada salvo ainda. Escreva o resumo de uma reunião ou diga algo ao Waffle abaixo. | Rien d’enregistré. Rédigez le résumé d’une réunion ou dites quelque chose à Waffle ci-dessous.
Nothing in memory matches. | Nada en la memoria coincide. | Nada na memória corresponde. | Rien ne correspond dans la mémoire.
Tasks | Tareas | Tarefas | Tâches
People | Personas | Pessoas | Personnes
Topics | Temas | Assuntos | Sujets
Done tasks | Tareas hechas | Tarefas feitas | Tâches terminées
Open tasks | Tareas pendientes | Tarefas pendentes | Tâches en cours
Show {} more | Mostrar {} más | Mostrar mais {} | Afficher {} de plus
Undo last change | Deshacer el último cambio | Desfazer a última mudança | Annuler la dernière modification
Forget | Olvidar | Esquecer | Oublier
Type | Tipo | Tipo | Type
Name | Nombre | Nome | Nom
Send | Enviar | Enviar | Envoyer
Save | Guardar | Salvar | Enregistrer
Before: | Antes: | Antes: | Avant :
Open the meeting | Abrir la reunión | Abrir a reunião | Ouvrir la réunion
Tell Waffle what to remember, correct or forget | Dile a Waffle qué recordar, corregir u olvidar | Diga ao Waffle o que lembrar, corrigir ou esquecer | Dites à Waffle quoi retenir, corriger ou oublier
Memory updated. | Memoria actualizada. | Memória atualizada. | Mémoire mise à jour.
Nothing to change in memory. | No hay nada que cambiar en la memoria. | Nada a mudar na memória. | Rien à modifier dans la mémoire.
Memory could not be saved: {} | No se pudo guardar la memoria: {} | Não foi possível salvar a memória: {} | Impossible d’enregistrer la mémoire : {}
Person | Persona | Pessoa | Personne
Decision | Decisión | Decisão | Décision
Task | Tarea | Tarefa | Tâche
Fact | Dato | Fato | Fait
Person or topic | Persona o tema | Pessoa ou assunto | Personne ou sujet
What should Waffle remember? | ¿Qué debe recordar Waffle? | O que o Waffle deve lembrar? | Que doit retenir Waffle ?
What to remember | Qué recordar | O que lembrar | À retenir
Add | Agregar | Adicionar | Ajouter
Search memory | Buscar en la memoria | Buscar na memória | Rechercher dans la mémoire
Run Benchmark | Ejecutar prueba | Executar teste | Lancer le test
Run the benchmark | Ejecuta la prueba | Execute o teste | Lancez le test
Check again | Comprobar de nuevo | Verificar de novo | Vérifier à nouveau
Check that it works | Comprobar que funciona | Verificar se funciona | Vérifier que ça marche
Checking. This can take a few seconds. | Comprobando. Puede tardar unos segundos. | Verificando. Pode levar alguns segundos. | Vérification. Cela peut prendre quelques secondes.
Working | Funciona | Funcionando | Ça marche
Default model | Modelo predeterminado | Modelo padrão | Modèle par défaut
Speech engine | Motor de voz | Mecanismo de fala | Moteur vocal
Fewer languages | Menos idiomas | Menos idiomas | Moins de langues
More languages | Más idiomas | Mais idiomas | Plus de langues
Made by | Creado por | Criado por | Créé par
License | Licencia | Licença | Licence
Wrong words per 100 | Palabras erradas de cada 100 | Palavras erradas a cada 100 | Mots erronés sur 100
On this computer | En este computador | Neste computador | Sur cet ordinateur
File | Archivo | Arquivo | Fichier
Testing… | Probando… | Testando… | Test en cours…
Test again | Probar de nuevo | Testar de novo | Tester à nouveau
Test on this computer | Probar en este computador | Testar neste computador | Tester sur cet ordinateur
Does not know {} | No conoce {} | Não conhece {} | Ne connaît pas : {}
{} languages | {} idiomas | {} idiomas | {} langues
From Hugging Face | De Hugging Face | Do Hugging Face | Depuis Hugging Face
Older version | Versión anterior | Versão anterior | Ancienne version
Chosen | Elegido | Escolhido | Choisi
Choose | Elegir | Escolher | Choisir
In use | En uso | Em uso | Utilisé
Recommended | Recomendado | Recomendado | Recommandé
{} downloads | {} descargas | {} downloads | {} téléchargements
Loading versions… | Cargando versiones… | Carregando versões… | Chargement des versions…
Q8 is close to the original. Q4 is smaller and makes a few more mistakes. | Q8 es casi igual al original. Q4 es más pequeño y comete algunos errores más. | Q8 é quase igual ao original. Q4 é menor e comete alguns erros a mais. | Q8 est proche de l’original. Q4 est plus léger et fait un peu plus d’erreurs.
Read about it on Hugging Face | Más información en Hugging Face | Saiba mais no Hugging Face | En savoir plus sur Hugging Face
Find more on Hugging Face | Buscar más en Hugging Face | Procurar mais no Hugging Face | En trouver d’autres sur Hugging Face
Search Hugging Face | Buscar en Hugging Face | Buscar no Hugging Face | Rechercher sur Hugging Face
Order | Orden | Ordem | Ordre
Most downloaded | Más descargados | Mais baixados | Les plus téléchargés
Newest | Más recientes | Mais recentes | Les plus récents
Every model listed here runs in Waffle, but only the ones above have been tested. | Todos estos modelos funcionan en Waffle, pero solo probamos los de arriba. | Todos estes modelos rodam no Waffle, mas só testamos os de cima. | Tous ces modèles fonctionnent dans Waffle, mais seuls ceux ci-dessus ont été testés.
Searching… | Buscando… | Buscando… | Recherche…
Nothing found. | No se encontró nada. | Nada encontrado. | Aucun résultat.
Size | Tamaño | Tamanho | Taille
Speed | Velocidad | Velocidade | Vitesse
Mistakes | Errores | Erros | Erreurs
Speed is the time to write down 12 seconds of speech. Mistakes are wrong words per 100. Speed and memory come from our test laptop until you test a model on this computer. | La velocidad es el tiempo para transcribir 12 segundos de voz. Los errores son palabras erradas de cada 100. La velocidad y la memoria son de nuestro portátil de pruebas hasta que pruebes un modelo en este computador. | A velocidade é o tempo para transcrever 12 segundos de fala. Os erros são palavras erradas a cada 100. A velocidade e a memória são do nosso notebook de testes até você testar um modelo neste computador. | La vitesse est le temps nécessaire pour écrire 12 secondes de parole. Les erreurs sont les mots erronés sur 100. Vitesse et mémoire viennent de notre portable de test tant que vous n’avez pas testé un modèle sur cet ordinateur.
Use the graphics chip | Usar el chip gráfico | Usar o chip gráfico | Utiliser la puce graphique
Often faster, but takes more memory | Suele ser más rápido, pero usa más memoria | Costuma ser mais rápido, mas usa mais memória | Souvent plus rapide, mais consomme plus de mémoire
Set up Waffle | Configurar Waffle | Configurar o Waffle | Configurer Waffle
Welcome to Waffle | Te damos la bienvenida a Waffle | Boas-vindas ao Waffle | Bienvenue dans Waffle
Which language should Waffle use? | ¿En qué idioma quieres usar Waffle? | Em que idioma você quer usar o Waffle? | Dans quelle langue utiliser Waffle ?
Which languages do you speak in meetings? | ¿Qué idiomas hablas en las reuniones? | Que idiomas você fala nas reuniões? | Quelles langues parlez-vous en réunion ?
Pick every one you use. Waffle recommends a speech model that knows them. | Elige todos los que uses. Waffle te recomienda un modelo de voz que los conozca. | Escolha todos os que você usa. O Waffle recomenda um modelo de fala que os conheça. | Choisissez toutes celles que vous utilisez. Waffle recommande un modèle vocal qui les connaît.
Choose a speech model | Elige un modelo de voz | Escolha um modelo de fala | Choisissez un modèle vocal
It writes down what is said. It runs on this computer, so audio never leaves your PC. | Escribe lo que se dice. Funciona en este computador, así que el audio nunca sale de tu PC. | Ele escreve o que é dito. Roda neste computador, então o áudio nunca sai do seu PC. | Il écrit ce qui est dit. Il fonctionne sur cet ordinateur : l’audio ne quitte jamais votre PC.
Recommended: accurate | Recomendado: preciso | Recomendado: preciso | Recommandé : précis
Recommended: fast | Recomendado: rápido | Recomendado: rápido | Recommandé : rapide
Fewer mistakes, but slower and takes more memory | Menos errores, pero es más lento y usa más memoria | Menos erros, mas é mais lento e usa mais memória | Moins d’erreurs, mais plus lent et plus gourmand en mémoire
Fast and light, but makes a few more mistakes | Rápido y liviano, pero comete algunos errores más | Rápido e leve, mas comete alguns erros a mais | Rapide et léger, mais fait un peu plus d’erreurs
Best fit for {} | La mejor opción para {} | A melhor opção para {} | Le plus adapté pour : {}
installed | instalado | instalado | installé
to download | por descargar | para baixar | à télécharger
to write 12 s of speech | para escribir 12 s de voz | para escrever 12 s de fala | pour écrire 12 s de parole
wrong words per 100 | palabras erradas de cada 100 | palavras erradas a cada 100 | mots erronés sur 100
memory while listening | de memoria al escuchar | de memória ao ouvir | de mémoire à l’écoute
Advanced settings | Ajustes avanzados | Configurações avançadas | Réglages avancés
Use a cloud service instead | Usar un servicio en la nube | Usar um serviço na nuvem | Utiliser plutôt un service en ligne
Needs your own API key, and audio is sent to them. | Necesita tu propia clave de API y el audio se envía a ese servicio. | Precisa da sua própria chave de API, e o áudio é enviado a esse serviço. | Nécessite votre propre clé d’API, et l’audio est envoyé à ce service.
Service | Servicio | Serviço | Service
Paste your API key | Pega tu clave de API | Cole sua chave de API | Collez votre clé d’API
Add an AI for summaries | Agrega una IA para los resúmenes | Adicione uma IA para os resumos | Ajoutez une IA pour les résumés
Optional. It names your meetings, writes summaries and answers questions. Transcripts are sent to the one you choose. | Opcional. Nombra tus reuniones, escribe resúmenes y responde preguntas. Las transcripciones se envían a la que elijas. | Opcional. Ela dá nome às reuniões, escreve resumos e responde perguntas. As transcrições são enviadas à que você escolher. | Facultatif. Elle nomme vos réunions, rédige des résumés et répond aux questions. Les transcriptions sont envoyées à celle que vous choisissez.
Uses your existing plan | Usa tu plan actual | Usa seu plano atual | Utilise votre abonnement actuel
Offline model | Modelo sin internet | Modelo sem internet | Modèle hors ligne
then | luego | depois | puis
Ready | Listo | Pronto | Prêt
Needs attention | Requiere atención | Precisa de atenção | À vérifier
None | Ninguna | Nenhuma | Aucune
Off | Desactivada | Desativada | Désactivé
Checking | Comprobando | Verificando | Vérification
Not checked | Sin comprobar | Não verificado | Non vérifié
Almost ready | Casi listo | Quase pronto | Presque prêt
Ready for your first meeting | Listo para tu primera reunión | Pronto para sua primeira reunião | Prêt pour votre première réunion
Transcription is not ready yet | La transcripción aún no está lista | A transcrição ainda não está pronta | La transcription n’est pas encore prête
The download continues in the background, so you can open Waffle now. | La descarga sigue en segundo plano, así que ya puedes abrir Waffle. | O download continua em segundo plano, então você já pode abrir o Waffle. | Le téléchargement continue en arrière-plan : vous pouvez déjà ouvrir Waffle.
Waffle can record without it, but nothing will be written down until this is fixed. | Waffle puede grabar sin ella, pero no escribirá nada hasta que se resuelva. | O Waffle pode gravar sem ela, mas nada será escrito até isso ser resolvido. | Waffle peut enregistrer sans elle, mais rien ne sera écrit tant que ce n’est pas résolu.
Press Record when a meeting starts. You can change all of this in Settings. | Pulsa Grabar cuando empiece una reunión. Puedes cambiar todo esto en Ajustes. | Clique em Gravar quando uma reunião começar. Você pode mudar tudo isso nas Configurações. | Cliquez sur Enregistrer au début d’une réunion. Tout se modifie dans les Réglages.
Check the key again | Comprobar la clave de nuevo | Verificar a chave de novo | Vérifier à nouveau la clé
Download again | Descargar de nuevo | Baixar de novo | Télécharger à nouveau
Your name in transcripts | Tu nombre en las transcripciones | Seu nome nas transcrições | Votre nom dans les transcriptions
You | Tú | Você | Vous
Waits in the system tray | Espera en la bandeja del sistema | Aguarda na bandeja do sistema | Attend dans la zone de notification
Notice when a call starts | Avisar cuando empiece una llamada | Avisar quando uma chamada começar | Remarquer le début d’un appel
Shows a small Record bar for Zoom, Teams or Meet | Muestra una barra pequeña para grabar en Zoom, Teams o Meet | Mostra uma pequena barra de gravação para Zoom, Teams ou Meet | Affiche une petite barre d’enregistrement pour Zoom, Teams ou Meet
Download and continue | Descargar y continuar | Baixar e continuar | Télécharger et continuer
Continue without AI | Continuar sin IA | Continuar sem IA | Continuer sans IA
Continue | Continuar | Continuar | Continuer
Step {} of {} | Paso {} de {} | Etapa {} de {} | Étape {} sur {}
Dismiss | Descartar | Dispensar | Ignorer
Back | Atrás | Voltar | Retour
Skip setup | Omitir configuración | Pular configuração | Passer la configuration
Switch model | Cambiar modelo | Trocar modelo | Changer de modèle
Settings saved | Ajustes guardados | Configurações salvas | Réglages enregistrés
Selected {} | Elegido: {} | Escolhido: {} | Choisi : {}
Ready — click Record anytime. | Listo. Pulsa Grabar cuando quieras. | Pronto. Clique em Gravar quando quiser. | Prêt. Cliquez sur Enregistrer quand vous voulez.
Downloading transcription… | Descargando la transcripción… | Baixando a transcrição… | Téléchargement de la transcription…
Transcription is ready. | La transcripción está lista. | A transcrição está pronta. | La transcription est prête.
Transcription stopped. | Transcripción detenida. | Transcrição interrompida. | Transcription arrêtée.
Transcription complete ({} segments). | Transcripción completa ({} segmentos). | Transcrição concluída ({} segmentos). | Transcription terminée ({} segments).
Transcription produced no text; any previous transcript was kept. | La transcripción no produjo texto; se conservó la anterior. | A transcrição não gerou texto; a anterior foi mantida. | La transcription n’a produit aucun texte ; la précédente est conservée.
Call ended — auto-stopped & saved! | La llamada terminó y se guardó. | A chamada terminou e foi salva. | L’appel est terminé et enregistré.
Detected {} call | Llamada de {} detectada | Chamada do {} detectada | Appel {} détecté
Mic active: {} | Micrófono activo: {} | Microfone ativo: {} | Micro actif : {}
System loopback active: {} | Audio del computador: {} | Áudio do computador: {} | Son de l’ordinateur : {}
{} is ready. | {} está listo. | {} está pronto. | {} est prêt.
Recording · {} | Grabando · {} | Gravando · {} | Enregistrement · {}
Re-transcribing with {} | Transcribiendo de nuevo con {} | Transcrevendo de novo com {} | Nouvelle transcription avec {}
Finalizing speech chunks & saving... | Terminando y guardando… | Finalizando e salvando… | Finalisation et enregistrement…
Naming the meeting… | Poniendo nombre a la reunión… | Dando nome à reunião… | Attribution d’un titre…
Meeting named from its transcript. | Reunión nombrada según su transcripción. | Reunião nomeada a partir da transcrição. | Réunion nommée d’après sa transcription.
Generating summary via {}... | Escribiendo el resumen con {}… | Escrevendo o resumo com {}… | Rédaction du résumé avec {}…
Summary ready ({}). Changes in memory: {} | Resumen listo ({}). Cambios en la memoria: {} | Resumo pronto ({}). Mudanças na memória: {} | Résumé prêt ({}). Modifications en mémoire : {}
Summary ready ({}) | Resumen listo ({}) | Resumo pronto ({}) | Résumé prêt ({})
Switched to {} (Auto-detect). | Ahora se usa {} (detecta el idioma). | Agora usando {} (detecta o idioma). | {} est maintenant utilisé (langue détectée).
Removed {} | Se quitó {} | {} foi removido | {} supprimé
Syncing .ics calendar... | Sincronizando el calendario… | Sincronizando o calendário… | Synchronisation de l’agenda…
Synced {} .ics calendar events. | {} eventos sincronizados. | {} eventos sincronizados. | {} événements synchronisés.
Loaded {} calendar events. | {} eventos cargados. | {} eventos carregados. | {} événements chargés.
Loaded sample week into Calendar. | Semana de ejemplo agregada al calendario. | Semana de exemplo adicionada ao calendário. | Semaine d’exemple ajoutée à l’agenda.
You're up to date ({}). | Tienes la última versión ({}). | Você tem a versão mais recente ({}). | Vous avez la dernière version ({}).
Update available: {} | Actualización disponible: {} | Atualização disponível: {} | Mise à jour disponible : {}
Stop this meeting's transcription before deleting it. | Detén la transcripción de esta reunión antes de eliminarla. | Pare a transcrição desta reunião antes de excluí-la. | Arrêtez la transcription de cette réunion avant de la supprimer.
Stop recording before importing WAV. | Detén la grabación antes de importar un WAV. | Pare a gravação antes de importar um WAV. | Arrêtez l’enregistrement avant d’importer un WAV.
Stop recording before testing a model. | Detén la grabación antes de probar un modelo. | Pare a gravação antes de testar um modelo. | Arrêtez l’enregistrement avant de tester un modèle.
Stop active recording first. | Primero detén la grabación. | Pare a gravação primeiro. | Arrêtez d’abord l’enregistrement.
There isn't enough speech in this meeting to name it. | No hay suficiente conversación para nombrar esta reunión. | Não há fala suficiente para dar nome a esta reunião. | Il n’y a pas assez de paroles pour nommer cette réunion.
No saved audio/mixed.wav found for this meeting. | Esta reunión no tiene audio guardado. | Esta reunião não tem áudio salvo. | Cette réunion n’a pas d’audio enregistré.
{} could not be downloaded. Check your internet connection and try again. ({}) | No se pudo descargar {}. Revisa tu conexión a internet e inténtalo de nuevo. ({}) | Não foi possível baixar {}. Verifique sua conexão com a internet e tente de novo. ({}) | Impossible de télécharger {}. Vérifiez votre connexion internet et réessayez. ({})
{} could not be removed: {} | No se pudo quitar {}: {} | Não foi possível remover {}: {} | Impossible de supprimer {} : {}
Hugging Face could not be reached. ({}) | No se pudo conectar con Hugging Face. ({}) | Não foi possível acessar o Hugging Face. ({}) | Hugging Face est injoignable. ({})
The model could not be tested: {} | No se pudo probar el modelo: {} | Não foi possível testar o modelo: {} | Impossible de tester le modèle : {}
Audio capture error: {} | Error al capturar el audio: {} | Erro ao capturar o áudio: {} | Erreur de capture audio : {}
Update check failed: {} | No se pudieron buscar actualizaciones: {} | Falha ao procurar atualizações: {} | Échec de la recherche de mises à jour : {}
Cancel | Cancelar | Cancelar | Annuler
Language of this meeting | Idioma de esta reunión | Idioma desta reunião | Langue de cette réunion
Speech model | Modelo de voz | Modelo de fala | Modèle vocal
Transcribe again | Transcribir de nuevo | Transcrever de novo | Transcrire à nouveau
Whisper keeps to one language for the whole recording. If this meeting mixes languages, choose Cohere Transcribe 2 Nano. | Whisper usa un solo idioma en toda la grabación. Si esta reunión mezcla idiomas, elige Cohere Transcribe 2 Nano. | O Whisper usa um só idioma em toda a gravação. Se esta reunião mistura idiomas, escolha o Cohere Transcribe 2 Nano. | Whisper garde une seule langue pour tout l’enregistrement. Si cette réunion mélange les langues, choisissez Cohere Transcribe 2 Nano.
The names you gave to people are kept. The current text is replaced only when the new one is complete. | Los nombres que pusiste a las personas se conservan. El texto actual solo se reemplaza cuando el nuevo está completo. | Os nomes que você deu às pessoas são mantidos. O texto atual só é substituído quando o novo estiver completo. | Les noms que vous avez donnés sont conservés. Le texte actuel n’est remplacé qu’une fois le nouveau terminé.
Pick the ones you use. When Waffle detects the language, it only looks for these. | Elige los que usas. Al detectar el idioma, Waffle solo busca entre estos. | Escolha os que você usa. Ao detectar o idioma, o Waffle só procura entre estes. | Choisissez ceux que vous parlez. Waffle ne détecte que ces langues.
Who is speaking | Quién habla | Quem está falando | Qui parle
Tell voices apart | Distinguir las voces | Distinguir as vozes | Distinguer les voix
Remember voices | Recordar las voces | Lembrar as vozes | Mémoriser les voix
Suggests who is speaking when someone you named is in another meeting. Voiceprints stay on this computer, encrypted | Sugiere quién habla cuando alguien a quien ya le pusiste nombre está en otra reunión. Las huellas de voz se quedan en este computador, cifradas | Sugere quem está falando quando alguém que você já nomeou está em outra reunião. As impressões de voz ficam neste computador, criptografadas | Suggère qui parle quand une personne déjà nommée participe à une autre réunion. Les empreintes vocales restent sur cet ordinateur, chiffrées
Voice memory | Memoria de voces | Memória de vozes | Mémoire des voix
Voice memory is off, so these are not being used. | La memoria de voces está apagada, así que no se están usando. | A memória de vozes está desligada, então elas não estão em uso. | La mémoire des voix est désactivée, elles ne sont donc pas utilisées.
Voices | Voces | Vozes | Voix
Voice memory is ready. | La memoria de voces está lista. | A memória de vozes está pronta. | La mémoire des voix est prête.
Forget all | Olvidar todas | Esquecer todas | Tout oublier
Forget this voice | Olvidar esta voz | Esquecer esta voz | Oublier cette voix
Forget the voice of {}? | ¿Olvidar la voz de {}? | Esquecer a voz de {}? | Oublier la voix de {} ?
Forget every voice? | ¿Olvidar todas las voces? | Esquecer todas as vozes? | Oublier toutes les voix ?
Is this | ¿Es | É | Est-ce
Yes | Sí | Sim | Oui
No | No | Não | Non
Remember voice | Recordar voz | Lembrar voz | Mémoriser la voix
Waffle will suggest this name in later meetings. Ask the person first | Waffle sugerirá este nombre en otras reuniones. Pídele permiso antes a la persona | O Waffle vai sugerir este nome em outras reuniões. Peça permissão à pessoa antes | Waffle proposera ce nom dans d’autres réunions. Demandez d’abord l’accord de la personne
Waffle will recognise {}. | Waffle reconocerá a {}. | O Waffle vai reconhecer {}. | Waffle reconnaîtra {}.
{} speaks too little in this meeting to learn the voice. | {} habla muy poco en esta reunión para aprender su voz. | {} fala muito pouco nesta reunião para aprender a voz. | {} parle trop peu dans cette réunion pour mémoriser sa voix.
This meeting's audio is no longer kept, so the voice cannot be learned from it. | El audio de esta reunión ya no se conserva, así que no se puede aprender la voz. | O áudio desta reunião não é mais guardado, então não dá para aprender a voz. | L’audio de cette réunion n’est plus conservé, la voix ne peut donc pas être mémorisée.
This voice does not sound like the {} Waffle remembers. Give one of them a fuller name. | Esta voz no se parece a la de {} que Waffle recuerda. Ponle a una de las dos un nombre más completo. | Esta voz não se parece com a de {} que o Waffle lembra. Dê a uma delas um nome mais completo. | Cette voix ne ressemble pas à celle de {} que Waffle connaît. Donnez à l’une des deux un nom plus complet.
A voiceprint identifies a person, so the law treats it as sensitive data. Only remember the voice of people who have agreed. Turn on voice memory? | Una huella de voz identifica a una persona, por eso la ley la trata como dato sensible. Recuerda solo la voz de quienes hayan aceptado. ¿Activar la memoria de voces? | Uma impressão de voz identifica uma pessoa, por isso a lei a trata como dado sensível. Lembre apenas a voz de quem concordou. Ativar a memória de vozes? | Une empreinte vocale identifie une personne : la loi la considère comme une donnée sensible. Ne mémorisez que la voix des personnes qui ont accepté. Activer la mémoire des voix ?
Several people can share one microphone. Names appear about half a minute after the words | Varias personas pueden compartir un micrófono. Los nombres aparecen cerca de medio minuto después de las palabras | Várias pessoas podem usar o mesmo microfone. Os nomes aparecem cerca de meio minuto depois das palavras | Plusieurs personnes peuvent partager un micro. Les noms apparaissent environ trente secondes après les mots
Names while people speak | Nombres mientras hablan | Nomes enquanto falam | Noms pendant la conversation
A little less exact, and needs a graphics chip. Without one it keeps about three processor cores busy during the whole meeting | Un poco menos exacto, y necesita un chip gráfico. Sin él, ocupa unos tres núcleos del procesador durante toda la reunión | Um pouco menos exato, e precisa de um chip gráfico. Sem ele, ocupa cerca de três núcleos do processador durante toda a reunião | Un peu moins exact, et nécessite une puce graphique. Sinon, trois cœurs du processeur environ sont occupés pendant toute la réunion
Tells apart several people who share one microphone. It runs on this computer. | Distingue a varias personas que comparten un micrófono. Funciona en este equipo. | Distingue várias pessoas que usam o mesmo microfone. Funciona neste computador. | Distingue plusieurs personnes qui partagent un micro. Fonctionne sur cet ordinateur.
Another 127 MB runs the model and tells apart people who share one microphone. | Otros 127 MB permiten usar el modelo y distinguir a las personas que comparten un micrófono. | Mais 127 MB permitem usar o modelo e distinguir as pessoas que usam o mesmo microfone. | 127 Mo de plus font fonctionner le modèle et distinguent les personnes qui partagent un micro.
Download, {} | Descargar, {} | Baixar, {} | Télécharger, {}
Voice separation | Separación de voces | Separação de vozes | Séparation des voix
Telling voices apart… | Distinguiendo las voces… | Distinguindo as vozes… | Distinction des voix…
Person {} | Persona {} | Pessoa {} | Personne {}
Speaker {} | Participante {} | Participante {} | Intervenant {}
Identifying… | Identificando… | Identificando… | Identification…
Uses the Claude plan you already have | Usa el plan de Claude que ya tienes | Usa o plano do Claude que você já tem | Utilise l’abonnement Claude que vous avez déjà
Uses the ChatGPT plan you already have | Usa el plan de ChatGPT que ya tienes | Usa o plano do ChatGPT que você já tem | Utilise l’abonnement ChatGPT que vous avez déjà
Uses your Google account | Usa tu cuenta de Google | Usa sua conta do Google | Utilise votre compte Google
OpenRouter, Anthropic, OpenAI, Gemini, Groq or your own server | OpenRouter, Anthropic, OpenAI, Gemini, Groq o tu propio servidor | OpenRouter, Anthropic, OpenAI, Gemini, Groq ou seu próprio servidor | OpenRouter, Anthropic, OpenAI, Gemini, Groq ou votre propre serveur
Free and private, with an offline model, Ollama or LM Studio | Gratis y privado, con un modelo sin internet, Ollama o LM Studio | Grátis e privado, com um modelo sem internet, Ollama ou LM Studio | Gratuit et privé, avec un modèle hors ligne, Ollama ou LM Studio
Connecting | Conectando | Conectando | Connexion
Signed out | Sin sesión | Desconectado | Déconnecté
Installing. This usually takes a minute or two. | Instalando. Suele tardar uno o dos minutos. | Instalando. Costuma levar um ou dois minutos. | Installation. Cela prend en général une ou deux minutes.
Finish the sign-in in your browser. Waffle continues by itself. | Termina de iniciar sesión en tu navegador. Waffle continúa solo. | Conclua a entrada no navegador. O Waffle continua sozinho. | Terminez la connexion dans votre navigateur. Waffle continue tout seul.
Finish the sign-in in the window that opened. Waffle continues by itself. | Termina de iniciar sesión en la ventana que se abrió. Waffle continúa solo. | Conclua a entrada na janela que se abriu. O Waffle continua sozinho. | Terminez la connexion dans la fenêtre qui s’est ouverte. Waffle continue tout seul.
Sign in with a terminal | Iniciar sesión con una terminal | Entrar com um terminal | Se connecter avec un terminal
Waffle installs {}, the official app for it, then your browser opens to sign in. | Waffle instala {}, su aplicación oficial, y luego se abre tu navegador para iniciar sesión. | O Waffle instala {}, o aplicativo oficial, e depois seu navegador abre para você entrar. | Waffle installe {}, l’application officielle, puis votre navigateur s’ouvre pour vous connecter.
Your browser opens to sign in. | Se abre tu navegador para iniciar sesión. | Seu navegador abre para você entrar. | Votre navigateur s’ouvre pour vous connecter.
Install and sign in | Instalar e iniciar sesión | Instalar e entrar | Installer et se connecter
Sign in to {} | Iniciar sesión en {} | Entrar no {} | Se connecter à {}
Sign in | Iniciar sesión | Entrar | Se connecter
Use {} | Usar {} | Usar {} | Utiliser {}
Set up without AI | Configurar sin IA | Configurar sem IA | Configurer sans IA
Get a key | Obtener una clave | Obter uma chave | Obtenir une clé
Opens {} in your browser | Abre {} en tu navegador | Abre {} no seu navegador | Ouvre {} dans votre navigateur
Address | Dirección | Endereço | Adresse
App | Aplicación | Aplicativo | Application
Custom service | Servicio propio | Serviço próprio | Service personnalisé
Download and use | Descargar y usar | Baixar e usar | Télécharger et utiliser
AI engine | Motor de IA | Motor de IA | Moteur d’IA
{} is not running. Open it, then check again. | {} no está abierto. Ábrelo y comprueba de nuevo. | {} não está aberto. Abra e verifique de novo. | {} n’est pas lancé. Ouvrez-le, puis vérifiez à nouveau.
AI for names, summaries and answers | IA para nombres, resúmenes y respuestas | IA para nomes, resumos e respostas | IA pour les titres, résumés et réponses
Fix | Corregir | Corrigir | Corriger
{} needs you to sign in again. | {} necesita que inicies sesión de nuevo. | {} precisa que você entre de novo. | {} vous demande de vous reconnecter.
Could not reach {}. Check that it is running. | No se pudo conectar con {}. Comprueba que esté abierto. | Não foi possível conectar ao {}. Verifique se está aberto. | Impossible de joindre {}. Vérifiez qu’il est lancé.
Could not reach {}. Check your internet connection. | No se pudo conectar con {}. Revisa tu conexión a internet. | Não foi possível conectar ao {}. Verifique sua conexão com a internet. | Impossible de joindre {}. Vérifiez votre connexion internet.
{} says you have reached a limit: {} | {} dice que llegaste a un límite: {} | {} diz que você atingiu um limite: {} | {} indique que vous avez atteint une limite : {}
{} did not accept the API key. Check that it is complete and still active. | {} no aceptó la clave de API. Comprueba que esté completa y siga activa. | {} não aceitou a chave de API. Verifique se está completa e ainda ativa. | {} a refusé la clé d’API. Vérifiez qu’elle est complète et toujours active.
{} could not answer: {} | {} no pudo responder: {} | {} não conseguiu responder: {} | {} n’a pas pu répondre : {}
{} is not installed. | {} no está instalado. | {} não está instalado. | {} n’est pas installé.
{} could not be installed. | No se pudo instalar {}. | Não foi possível instalar o {}. | Impossible d’installer {}.
{} was installed but cannot be found. Restart Waffle and try again. | {} se instaló, pero no se encuentra. Reinicia Waffle e inténtalo de nuevo. | {} foi instalado, mas não foi encontrado. Reinicie o Waffle e tente de novo. | {} est installé mais introuvable. Redémarrez Waffle et réessayez.
Could not download {}. Check your internet connection. | No se pudo descargar {}. Revisa tu conexión a internet. | Não foi possível baixar o {}. Verifique sua conexão com a internet. | Impossible de télécharger {}. Vérifiez votre connexion internet.
The sign-in was not finished. | No se completó el inicio de sesión. | A entrada não foi concluída. | La connexion n’a pas été terminée.
It took too long. | Tardó demasiado. | Demorou demais. | Cela a pris trop de temps.
`.trim().split('\n').map((line) => line.split(' | '));

const Translate = (() => {
  const LANGS = ['en', 'es', 'pt', 'fr'];
  const tables = {};
  const build = (lang) => {
    const column = LANGS.indexOf(lang);
    const exact = new Map(), patterns = [];
    for (const row of PHRASES) {
      if (!row[0].includes('{}')) { exact.set(row[0], row[column]); continue; }
      const source = row[0].split('{}').map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('(.+?)');
      patterns.push([new RegExp(`^${source}$`), row[column]]);
    }
    return { exact, patterns };
  };
  const text = (value, lang) => {
    if (lang === 'en') return value;
    const { exact, patterns } = tables[lang] ||= build(lang);
    const phrase = value.trim().replace(/\s+/g, ' ');
    let found = exact.get(phrase);
    if (!found) {
      for (const [pattern, translated] of patterns) {
        const parts = pattern.exec(phrase);
        if (parts) { let i = 0; found = translated.replace(/\{\}/g, () => parts[++i]); break; }
      }
    }
    return found ? value.replace(/\S[^]*\S|\S/, () => found) : value;
  };
  // What people said, wrote or named stays as it is.
  const SKIP = '[translate=no], textarea, code, script, .selectable, .md, .turn-text, .turn-speaker, .speaker-btn, .meeting-row-title, .cal-event, .cal-month-pill';
  const page = (root, lang) => {
    if (lang === 'en') return;
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node; (node = walker.nextNode());) {
      if (node.data.trim() && !node.parentElement.closest(SKIP)) node.data = text(node.data, lang);
    }
    for (const name of ['placeholder', 'title', 'aria-label']) {
      root.querySelectorAll(`[${name}]`).forEach((el) => el.setAttribute(name, text(el.getAttribute(name), lang)));
    }
  };
  return { LANGS, text, page };
})();
