/// `(name, description)` pairs, verbatim from docs/sdlc/taxonomy.md (frozen).
pub const CATEGORIES: &[(&str, &str)] = &[
    ("Development", "software development, programming, source code repositories, libraries, frameworks, developer documentation, Swift, iOS, Android, Rust, Python, JavaScript, Stack Overflow questions, code editors, git, pull requests"),
    ("AI & Machine Learning", "artificial intelligence, large language models, LLM APIs, AI agents, agent skills, chatbots, prompts, machine learning models, inference, AI coding assistants, Claude, ChatGPT, Hugging Face"),
    ("DevOps & Cloud", "cloud hosting, servers, deployment, CI/CD pipelines, GitHub Actions workflows, containers, Docker, Kubernetes, self-hosting, domains, cloud consoles, cron jobs"),
    ("Security", "cybersecurity, application security, vulnerabilities, security audits, OWASP, threat modeling, malware, privacy protection, encryption, VPN"),
    ("Design", "user interface design, UX, graphic design, icons, app icon generators, fonts, colors, design tools, Figma, illustrations"),
    ("Crypto & Trading", "cryptocurrency, Bitcoin, Ethereum, crypto exchanges, trading bots, algorithmic trading, technical analysis, price charts, market forecasts, USDT, Binance"),
    ("Finance", "personal finance, banking, payments, budgeting, expenses, money management, investing, taxes, insurance"),
    ("Shopping", "online shopping, e-commerce stores, products, prices, buying, orders, checkout, gifts, deals"),
    ("Food & Cooking", "food, recipes, cooking, restaurants, groceries, food delivery, snacks, chocolate, baking"),
    ("Movies & TV", "movies, TV series, streaming video, anime, cartoons, drama, live TV, IPTV, watch online, subtitles, media servers"),
    ("Music", "music streaming, songs, albums, artists, playlists, podcasts, radio"),
    ("Gaming", "video games, game stores, game development, Godot, Unity, game releases, esports"),
    ("News", "news, headlines, journalism, news aggregators, current events, blogs and newsletters about current events"),
    ("Social", "social networks, social media, forums, communities, messaging, Facebook, Twitter, Reddit, Discord"),
    ("Learning", "online courses, tutorials, lectures, university classes, academic papers, research, studying, education"),
    ("Reference", "encyclopedias, wikis, dictionaries, search engines, maps, weather, help center and support articles, manuals"),
    ("Utilities", "online tools, file converters, temporary email, temporary phone numbers, generators, system utilities, repair tools, proxies, macOS and Windows utility apps"),
    ("Careers", "jobs, job search, hiring, careers, resumes, CV, ATS checkers, interviews, recruiting"),
    ("Travel", "travel, flights, hotels, trips, tourism, vacation rentals, travel reviews"),
    ("Sports", "sports, football, soccer, cricket, live scores, sports streaming, matches, leagues"),
    ("Health & Lifestyle", "health, fitness, medicine, mental health, religion, spirituality, Islam, self-improvement, lifestyle"),
];

/// Fallback category for bookmarks no rule or model assigns.
pub const UNCATEGORIZED: &str = "Uncategorized";
