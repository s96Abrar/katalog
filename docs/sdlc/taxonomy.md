# Taxonomy and domain rules (frozen)

Version: 1.0   Status: Frozen (ADR-12)   Owner: Abrar   Last updated: 2026-12-07

Implementer: copy both tables **verbatim** into `src/categorize/taxonomy.rs` and `src/categorize/rules.rs`. Do not edit, reorder or add rows. Changes go through the plan owner.

## Categories
`(name, description)`; the description is what the embedding model compares against.

| Name | Description |
|------|-------------|
| Development | software development, programming, source code repositories, libraries, frameworks, developer documentation, Swift, iOS, Android, Rust, Python, JavaScript, Stack Overflow questions, code editors, git, pull requests |
| AI & Machine Learning | artificial intelligence, large language models, LLM APIs, AI agents, agent skills, chatbots, prompts, machine learning models, inference, AI coding assistants, Claude, ChatGPT, Hugging Face |
| DevOps & Cloud | cloud hosting, servers, deployment, CI/CD pipelines, GitHub Actions workflows, containers, Docker, Kubernetes, self-hosting, domains, cloud consoles, cron jobs |
| Security | cybersecurity, application security, vulnerabilities, security audits, OWASP, threat modeling, malware, privacy protection, encryption, VPN |
| Design | user interface design, UX, graphic design, icons, app icon generators, fonts, colors, design tools, Figma, illustrations |
| Crypto & Trading | cryptocurrency, Bitcoin, Ethereum, crypto exchanges, trading bots, algorithmic trading, technical analysis, price charts, market forecasts, USDT, Binance |
| Finance | personal finance, banking, payments, budgeting, expenses, money management, investing, taxes, insurance |
| Shopping | online shopping, e-commerce stores, products, prices, buying, orders, checkout, gifts, deals |
| Food & Cooking | food, recipes, cooking, restaurants, groceries, food delivery, snacks, chocolate, baking |
| Movies & TV | movies, TV series, streaming video, anime, cartoons, drama, live TV, IPTV, watch online, subtitles, media servers |
| Music | music streaming, songs, albums, artists, playlists, podcasts, radio |
| Gaming | video games, game stores, game development, Godot, Unity, game releases, esports |
| News | news, headlines, journalism, news aggregators, current events, blogs and newsletters about current events |
| Social | social networks, social media, forums, communities, messaging, Facebook, Twitter, Reddit, Discord |
| Learning | online courses, tutorials, lectures, university classes, academic papers, research, studying, education |
| Reference | encyclopedias, wikis, dictionaries, search engines, maps, weather, help center and support articles, manuals |
| Utilities | online tools, file converters, temporary email, temporary phone numbers, generators, system utilities, repair tools, proxies, macOS and Windows utility apps |
| Careers | jobs, job search, hiring, careers, resumes, CV, ATS checkers, interviews, recruiting |
| Travel | travel, flights, hotels, trips, tourism, vacation rentals, travel reviews |
| Sports | sports, football, soccer, cricket, live scores, sports streaming, matches, leagues |
| Health & Lifestyle | health, fitness, medicine, mental health, religion, spirituality, Islam, self-improvement, lifestyle |

Fallback: `Uncategorized`.

## Domain rules
Single-purpose sites only. Multi-topic hosts (github.com, youtube.com, google.com, duckduckgo.com, medium.com, reddit.com threads by topic, *.github.io, *.onrender.com, *.vercel.app) are deliberately **not** listed: the model decides from the title. Match = host equals the entry or ends with `.` + entry, after stripping a leading `www.`.

| Host | Category |
|------|----------|
| stackoverflow.com | Development |
| stackexchange.com | Development |
| developer.apple.com | Development |
| developer.android.com | Development |
| developer.mozilla.org | Development |
| docs.rs | Development |
| crates.io | Development |
| npmjs.com | Development |
| pypi.org | Development |
| gitlab.com | Development |
| bitbucket.org | Development |
| rust-lang.org | Development |
| python.org | Development |
| go.dev | Development |
| swift.org | Development |
| openai.com | AI & Machine Learning |
| chatgpt.com | AI & Machine Learning |
| claude.ai | AI & Machine Learning |
| anthropic.com | AI & Machine Learning |
| huggingface.co | AI & Machine Learning |
| openrouter.ai | AI & Machine Learning |
| aistudio.google.com | AI & Machine Learning |
| gemini.google.com | AI & Machine Learning |
| perplexity.ai | AI & Machine Learning |
| ollama.com | AI & Machine Learning |
| kaggle.com | AI & Machine Learning |
| vercel.com | DevOps & Cloud |
| netlify.com | DevOps & Cloud |
| console.cloud.google.com | DevOps & Cloud |
| portal.azure.com | DevOps & Cloud |
| console.aws.amazon.com | DevOps & Cloud |
| digitalocean.com | DevOps & Cloud |
| heroku.com | DevOps & Cloud |
| hub.docker.com | DevOps & Cloud |
| owasp.org | Security |
| haveibeenpwned.com | Security |
| figma.com | Design |
| dribbble.com | Design |
| behance.net | Design |
| fonts.google.com | Design |
| canva.com | Design |
| binance.com | Crypto & Trading |
| coinbase.com | Crypto & Trading |
| bybit.com | Crypto & Trading |
| kraken.com | Crypto & Trading |
| tradingview.com | Crypto & Trading |
| coinmarketcap.com | Crypto & Trading |
| coingecko.com | Crypto & Trading |
| paypal.com | Finance |
| wise.com | Finance |
| amazon.com | Shopping |
| ebay.com | Shopping |
| aliexpress.com | Shopping |
| daraz.com.bd | Shopping |
| etsy.com | Shopping |
| allrecipes.com | Food & Cooking |
| foodpanda.com | Food & Cooking |
| netflix.com | Movies & TV |
| primevideo.com | Movies & TV |
| disneyplus.com | Movies & TV |
| imdb.com | Movies & TV |
| crunchyroll.com | Movies & TV |
| spotify.com | Music |
| soundcloud.com | Music |
| music.apple.com | Music |
| store.steampowered.com | Gaming |
| epicgames.com | Gaming |
| itch.io | Gaming |
| twitch.tv | Gaming |
| bbc.com | News |
| cnn.com | News |
| nytimes.com | News |
| theguardian.com | News |
| reuters.com | News |
| news.ycombinator.com | News |
| facebook.com | Social |
| twitter.com | Social |
| x.com | Social |
| instagram.com | Social |
| linkedin.com | Social |
| tiktok.com | Social |
| discord.com | Social |
| coursera.org | Learning |
| udemy.com | Learning |
| edx.org | Learning |
| khanacademy.org | Learning |
| arxiv.org | Learning |
| wikipedia.org | Reference |
| wiktionary.org | Reference |
| britannica.com | Reference |
| weather.com | Reference |
| cloudconvert.com | Utilities |
| translate.google.com | Utilities |
| ilovepdf.com | Utilities |
| indeed.com | Careers |
| glassdoor.com | Careers |
| booking.com | Travel |
| airbnb.com | Travel |
| tripadvisor.com | Travel |
| expedia.com | Travel |
| espn.com | Sports |
| fifa.com | Sports |
| webmd.com | Health & Lifestyle |
| healthline.com | Health & Lifestyle |
