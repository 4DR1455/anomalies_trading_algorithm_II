# Mean Reversion Trading System with Adaptive Kalman Filtering & Regime-Adaptive Capital Allocation (v2.1)

<div align="center">

[![Online Dashboard](https://img.shields.io/badge/ONLINE%20DASHBOARD-24%2F7%20LIVE%20%E2%80%A2%20HTTPS%20SSL%20%E2%80%A2%20SOL%2FUSD%20REAL--TIME%20TELEMETRY%20%E2%80%A2%20STATUS%3A%20ACTIVE-00C853?style=for-the-badge&logo=googlechrome&logoColor=white)](https://adria-trading-bot.duckdns.org/)

</div>

---

## 💡 Value Proposition & Bot Strategy

### The Problem

When you look at a stock market chart, you will frequently see prices **drop** and then **recover**. What is easy to overlook is that these recurring pullbacks cost far more compounded value than is obvious at first glance. Consider a simple example:

* Take two assets, **Stock A** and **Stock B**, both starting at **<span>$</span>100**.
* Each time unit (`tu`), both normally increase in price by **1%**.
* Every 3rd time unit, however, **Stock A** drops by **1%** instead of growing.

At first glance, an occasional 1% dip may not seem like a major issue. Once you run the compounding math over **100 tu**, the impact becomes clear:

* After **100 tu**, **Stock A** reaches **~<span>$</span>138.87**, whereas **Stock B** reaches **~<span>$</span>270.48**:

$$
\text{Price}_{A,\,100\text{tu}} = \$100 \times \left(1.01^2 \times 0.99\right)^{100/3} \approx \$138.87
$$

$$
\text{Price}_{B,\,100\text{tu}} = \$100 \times 1.01^{100} \approx \$270.48
$$

As you can see, **Stock B** ends up nearly **2× higher** in price than **Stock A**—meaning a recurring dip occurring just one-third of the time erodes roughly **half of the final portfolio value** (and over three-quarters of the net profit).

### The Strategy & Purpose

Given this compounding drag, the core idea behind this bot is to hold dedicated cash reserves specifically to capitalize on these temporary price inefficiencies—what I call **single-stock market anomalies** (or simply **anomalies**). Whenever an anomaly occurs, the engine executes a **"Market Hunt"**: buying at the undervalued dip and selling once the price reverts toward its expected fair value—the price it would have traded at without the inefficiency.

> [!IMPORTANT]
> This strategy aims solely to extract profit from temporary market inefficiencies rather than lose returns to them. It is a focused anomaly-harvesting strategy—**not** a holistic combined strategy.

### Empirical Validation

Based on prior research and prototyping, systematically capturing these short-term inefficiencies is viable and profitable. The earlier study and prototype can be found in [Microtrading_bot](https://github.com/4DR1455/Microtrading_bot).

---

## 🏗 System Architecture

The v2.1 system follows a strict "Separation of Concerns" principle to maximize runtime resilience, eliminate IPC fragility, and guarantee zero crashes.

```mermaid
flowchart TD
    A["Alpaca Markets API<br/>REST v2 and v1beta3"]
    G["params.json<br/>Dynamic Config"]

    subgraph EngineCore ["Engine Core (Rust v2.1 / adria user)"]
        B["Unified Trading Engine<br/>Rust 2021 + Tokio + rust_decimal"]
        C["Strategy Brain<br/>Adaptive 1D Kalman + Regime Controller"]
        H["Execution & Reconciliation FSM<br/>HiddenMM + Fee-Floor Pricing + Reversal Hygiene"]
        S[("State, Metrics & Telemetry Store<br/>data/*.json")]

        B --- C
        B --- H
        B -- "Atomic fsync + replace" --> S
    end

    A -- "HTTPS / Pure TLS" --> B
    B -- "Orders, Quotes & CFEE" --> A
    G -. "Dynamic Parameters" .-> B

    subgraph WebStack ["Web Analytics Stack"]
        D["Unprivileged Web Backend<br/>Waitress WSGI / traderweb"]
        E["Hardened Nginx Reverse Proxy<br/>Ports 80 and 443 + SSL"]
        F["Public Web Dashboard<br/>adria-trading-bot.duckdns.org"]

        D -- "Internal HTTP (127.0.0.1:8080)" --> E
        E -- "HTTPS / HTTP2" --> F
    end

    S -- "Read-Only Bind Mount" --> D

    style A fill:#4a86e8,stroke:#333,stroke-width:2px,color:white
    style B fill:#e65c00,stroke:#333,stroke-width:2px,color:white
    style C fill:#2b5c8f,stroke:#333,stroke-width:2px,color:white
    style H fill:#2b5c8f,stroke:#333,stroke-width:2px,color:white
    style S fill:#1e293b,stroke:#333,stroke-width:2px,color:white
    style D fill:#4b5563,stroke:#333,stroke-width:2px,color:white
    style E fill:#0d6efd,stroke:#333,stroke-width:2px,color:white
    style F fill:#28a745,stroke:#333,stroke-width:2px,color:white
    style G fill:#334155,stroke:#333,stroke-width:2px,color:white
```

---

## 🔧 Core Components

* **Unified Trading Engine (Rust 2021 + Tokio + `rust_decimal`):**
  * Consolidates strategy, exact fixed-point pricing, broker reconciliation, and metrics into a single native static binary, eliminating IPC fragility and floating-point rounding drift.
  * Employs compile-time memory safety, strict non-blocking async I/O (`reqwest` with pure `rustls`), and atomic file checkpointing (`fsync` + rename).
* **Strategy Brain (Adaptive 1D Kalman Filter & Regime Controller):**
  * State-space latent fair-price estimator with spread-adaptive measurement variance $`R_t`$ and Myers-Tapley innovation variance tracking $`Q_t`$.
  * **Regime-Adaptive Risk Controller:** Tracks fast/slow trend vs. realized volatility to dynamically scale per-hunt USD notional and total concurrent exposure caps, with instant downward de-risking, slow upward ramp-up, and automatic post-stale cooldowns.
* **Execution, Pricing & Reconciliation FSM ("HiddenMM"):**
  * **Strict Non-Crossing Entry & Fresh Pre-Order Quote:** Re-fetches NBBO immediately before order submission and places passive maker bids strictly below the ask, paired with a configurable post-fill entry cooldown to prevent flash-crash stacking.
  * **Fee-Guaranteed Exit Pricing & Fair-Value Discount:** Computes exit limit prices using exact `Decimal` math with a configurable discount below Kalman fair value while strictly enforcing a worst-case fee + `CFEE` rounding floor so completed limit exits always close net-profitable.
  * **Dynamic Fee Tier & `CFEE` Reconciliation:** Queries Alpaca `CFEE` activities to record penny-exact realized fees and auto-calibrate the active volume tier.
  * **4-Step Reconciliation FSM & Bull-to-Bear Reversal Liquidation:** Manages an 8-state finite state machine with orphan auto-protection, anti-phantom order adoption, and dynamic stale timeouts—immediately liquidating any hunt exceeding the tighter bearish horizon once the regime turns bearish (even if opened during an uptrend).
* **Read-Only Analytics Dashboard (`dashboard/app.py`):**
  * Strictly read-only JSON consumer with zero broker or trading logic, rendering real-time telemetry, **Sharpe Ratio**, **Max Drawdown**, **Volatility**, **Win Rate**, and **P&L** computed by the Rust engine.
  * Bound strictly to `127.0.0.1:8080` behind Nginx with zero-reset persistence across restarts.

---

## 🧠 Decision Algorithm & Capital Allocation

### 1. Market Cycle & Anomaly Detection (Every 30 Seconds)

Every 30 seconds, the engine queries the latest National Best Bid and Offer (NBBO) quote $`(B_t, A_t)`$, computes mid-price $`z_t = \frac{1}{2}(B_t + A_t)`$, and updates both the Kalman filter and the market regime controller:

1. **Prior Prediction:** $`\hat{x}_{t|t-1} = \hat{x}_{t-1|t-1}, \quad P_{t|t-1} = P_{t-1|t-1} + Q_{t-1}`$
2. **Spread-Adaptive Measurement Noise:** $`R_t = r_{\text{base}} \cdot z_t^2 + \gamma_s \left(\frac{A_t - B_t}{2}\right)^2`$
3. **Innovation & Mispricing Ratio:** $`\nu_t = z_t - \hat{x}_{t|t-1}, \quad m_t = \frac{\hat{x}_{t|t-1} - z_t}{\hat{x}_{t|t-1}}`$

### 2. Thresholding, Entry Spacing & Circuit Breaker

* **Buy Signal:** Triggered when $`m_t \ge m_{\min}`$ (`min_margin`) and the configurable post-fill entry cooldown (`min_entry_spacing_seconds`) has elapsed since the last bot-originated buy fill, preventing multi-order stacking during flash crashes.
* **Circuit Breaker / Volatility Ceiling (`max_margin`):** If $`m_t > m_{\max}`$ (e.g., flash crash or news dump), **trading halts immediately**. The state update is heavily gated ($`K_{\text{gated}} \le 0.25`$) to prevent poisoning the filter with extreme anomalies.

### 3. Regime-Adaptive USD Position Sizing & Concurrent Exposure Caps

Rather than committing a fixed percentage of total portfolio equity (which scales unboundedly with account size and causes liquidity-induced stale liquidations in bear markets), v2.1 sizes each hunt in **fixed USD notional** regulated dynamically by the current market regime:

$$
\text{Factor}(x) = 1 - \left(1 - x^{\text{level}}\right)^{\frac{1}{\text{level}}}
$$

$$
\text{Allocated Capital} = \min\!\big(\text{Factor}(x) \times C_{\text{hunt}}(t),\; C_{\text{exposure}}(t) - E_{\text{active}},\; \text{Available Cash}\big)
$$

$$
\text{Shares / Units} = \left\lfloor \frac{\text{Allocated Capital}}{P_{\text{buy}}} \right\rfloor_{\text{precision}}
$$

*Where:*
* $`x`$: Normalized deviation ratio scaled between `min_margin` and `max_margin`: $`x = \mathrm{clamp}\!\left(\frac{m_t - m_{\min}}{m_{\max} - m_{\min}},\, 0,\, 1\right)`$.
* $`C_{\text{hunt}}(t)`$ & $`C_{\text{exposure}}(t)`$: Dynamic per-hunt notional cap and total concurrent exposure cap computed from a volatility-normalized fast/slow EMA trend score (`regime_sizing`). Caps **drop instantly** when the regime deteriorates or after a stale liquidation cooldown, and **ramp up slowly** only during sustained uptrends.
* **Exact `Decimal` Conservation:** Order quantities are strictly floored (4 decimal places for fractional crypto) so $`q \cdot P_{\text{buy}} \le \text{Allocated Capital}`$ always holds with zero rounding overshoot.

### 4. Exit Pricing, Reversal Protection & Multi-Regime Calibration

* **Discounted Fee-Guaranteed Exit:** Exit `Limit SELL` prices target a configurable discount below Kalman fair value (`exit_fair_discount`) for faster mean-reversion fills, while strictly enforcing a `Decimal` break-even floor covering worst-case taker fees, net profit margin, and `CFEE` rounding buffers.
* **Dynamic Stale Liquidation (Bull-to-Bear Reversal):** Stale age is anchored strictly to the original fill timestamp (`buy_timestamp`); if the regime turns bearish, any open or pending hunt exceeding the tighter bearish horizon is canceled and liquidated immediately—even if opened during an uptrend.
* **Multi-Regime Research & Adversarial Validation:** While early v2.0 single-regime tests explored 100% single-slot deployment, multi-regime 180-day empirical research and multi-iteration adversarial stress testing (walk-forward out-of-sample + block-bootstrap) replaced unconstrained equity sizing with the v2.1 joint regime-capped, fee-floored, and reversal-protected specification.

### Algorithm Flow Diagram

```mermaid
flowchart TD
    A(["Start 30s Cycle"]) --> B["Fetch Latest Market Quote (Bid / Ask)"]
    B --> C["Update Adaptive 1D Kalman Filter & Regime Controller"]
    C --> D{"Anomaly Ratio mt > max_margin?"}
    
    D -- "Yes" --> CB["🚨 CIRCUIT BREAKER: Halt Entries & Damp Filter"]
    CB --> H["4-Step Reconciliation FSM & Dynamic Stale / Bear Reversal Hygiene"]
    
    D -- "No" --> E{"mt >= min_margin & Entry Cooldown Clear?"}
    E -- "No" --> H
    E -- "Yes" --> F["Size via Regime-Adaptive USD & Exposure Caps"]
    
    F --> G["Fresh NBBO Quote & Strict Non-Crossing HiddenMM Buy Price"]
    G --> I["Submit Limit BUY Order with Maker Priority"]
    I --> J["Wait up to 20s for Fill"]
    
    J -- "Filled or Partial" --> K["Submit Exit Limit SELL (Kalman Discount, >= Fee-Safe Floor)"]
    J -- "20s Timeout" --> L["Cancel Unfilled Remainder"]
    L --> K
    
    K --> H
    H --> S["Atomic State, CFEE Metrics & Telemetry Save"]
    S --> W(["Wait for Next 30s Window"])
    W --> A

    style A fill:#4a86e8,stroke:#333,stroke-width:2px,color:white
    style B fill:#4a86e8,stroke:#333,stroke-width:2px,color:white
    style C fill:#2b5c8f,stroke:#333,stroke-width:2px,color:white
    style CB fill:#ef4444,stroke:#333,stroke-width:2px,color:white
    style G fill:#28a745,stroke:#333,stroke-width:2px,color:white
    style I fill:#28a745,stroke:#333,stroke-width:2px,color:white
    style K fill:#e65c00,stroke:#333,stroke-width:2px,color:white
    style H fill:#4b5563,stroke:#333,stroke-width:2px,color:white
```

---

## 🔬 Why Adaptive Kalman Filter instead of EMA or OU?

Following a rigorous quantitative evaluation against 30-second intraday bars:

1. **Ornstein-Uhlenbeck (OU):**
   * While theoretically ideal for mean-reverting pairs, raw single-stock/crypto prices are non-stationary. Intraday momentum drifts continuously shift the equilibrium $`\mu`$, causing severe finite-sample downward bias on mean-reversion speed $`\theta`$ over short rolling windows.
2. **Exponential Moving Average (EMA / DEMA):**
   * Standard EMA applies a static weight $`\alpha`$, treating bid-ask spread bounces as real trends.
   * DEMA eliminates linear-trend lag but applies negative weights to older observations, creating dangerous overshoot/ringing following sharp price drops and generating false buy signals into falling knives.
3. **Adaptive 1D Kalman Filter (Selected):**
   * **Spread-Aware:** Incorporates the instantaneous spread $`(A_t - B_t)`$ directly into observation variance $`R_t`$. When spreads widen during illiquid ticks, Kalman Gain drops, ignoring quote noise.
   * **Low-Latency Trend Tracking:** Myers-Tapley innovation adaptation expands process variance $`Q_t`$ during genuine moves, eliminating lag cleanly.
   * **Zero Space Leaks:** Consumes $`O(1)`$ memory with just 2 scalar state values $`(\hat{x}, P)`$.

---

## 🚀 Key Engineering & Security Features

1. **SEC Rule 612 Sub-Penny & Exact `Decimal` Compliance:**
   * Enforces legal tick increments and exact `rust_decimal` fixed-point math across all pricing, sizing, and `CFEE` fee-floor calculations to prevent `HTTP 422` rejections and floating-point drift.
2. **Zero-Crash & Zero-Leak Runtime (Rust-Only Policy):**
   * Compiled with Link-Time Optimization (LTO) and symbol stripping into a static MUSL binary; per [`AGENTS.md`](AGENTS.md), all operational bot/engine/API code is strictly **Rust-only** (legacy `live_bot.py` / `persistence.py` are frozen) and developed via a mandatory branch-first, test-gated workflow.
3. **Formal Mathematical Verification (7 Theorems, 71 Tests):**
   * Automated unit, integration, and adversarial formal-verification suites (`tests/formal_verification.rs`, `tests/engine_integration.rs`) prove positive net P&L on completed limit exits, strict passive non-crossing, Kalman stability, FSM safety, and exact exposure conservation.
4. **24/7 Multi-Asset Support (Equities & Crypto):**
   * Supports standard US equities (`SPY`, `AAPL`) with `time_in_force: "day"`, as well as 24/7 cryptocurrency pairs (`SOL/USD`, `BTC/USD`) with automatic routing to Alpaca's `v1beta3/crypto` endpoint and `time_in_force: "gtc"`.
5. **Hardened Non-Root Container & Crash-Safe Persistence:**
   * Runs under an unprivileged user with a read-only root filesystem, zero exposed ports, and atomic `fsync` + rename persistence for hunts (`data/hunts_history.json`), portfolio metrics (`data/metrics.json`), Kalman state (`data/kalman_state.json`), and regime state (`data/regime_state.json`).

---

## 📂 Project Structure

```text
├── AGENTS.md                   # Mandatory Rust-only & branch-first engineering policies
├── Cargo.toml                  # Rust 2021 manifest (Tokio, Reqwest, Serde, rust_decimal)
├── Dockerfile                  # Hardened multi-stage static MUSL container build
├── Makefile                    # Automation shortcuts (rust-test, rust-build, docker-run)
├── params.json                 # Dynamically configurable strategy & regime parameters
├── .env                        # Alpaca API keys and trading endpoint (gitignored)
├── src/                        # Operational trading engine (Rust-only)
│   ├── lib.rs                  # Public library exports for integration & formal tests
│   ├── main.rs                 # Entry point and graceful SIGINT/SIGTERM shutdown
│   ├── config.rs               # Strict validator & parser for params.json and .env
│   ├── model/
│   │   ├── mod.rs              # Re-exports model interfaces
│   │   ├── kalman.rs           # Adaptive 1D Kalman Filter & circuit breaker gating
│   │   ├── pricing.rs          # Fee-floor exit pricing, HiddenMM non-crossing & FeeTracker
│   │   └── sizing.rs           # Regime-adaptive USD notional & exposure sizing controller
│   ├── alpaca/
│   │   ├── mod.rs              # Re-exports Alpaca client and types
│   │   ├── types.rs            # Decimal-backed Serde models (quotes, orders, positions, CFEE)
│   │   └── client.rs           # Resilient REST client with pagination, retries & backoff
│   ├── engine/
│   │   ├── mod.rs              # 30-second cycle orchestrator & regime/spacing gating
│   │   ├── hunt.rs             # Market Hunt lifecycle (fresh quote -> HiddenMM -> exit sell)
│   │   └── reconciliation.rs   # 4-step reconciliation FSM, orphan protection & reversal hygiene
│   ├── metrics/
│   │   └── mod.rs              # Portfolio history & risk analytics (Sharpe, DD, Win Rate)
│   ├── state/
│   │   └── mod.rs              # Atomic state checkpointing (fsync + 0644 + rename)
│   └── telemetry/
│       └── mod.rs              # Real-time snapshot emitter for the read-only dashboard
├── dashboard/                  # Strictly read-only JSON web dashboard
│   ├── app.py                  # Waitress/Flask read-only telemetry web app
│   └── metrics.py              # Standalone analytics parity module
└── tests/                      # Automated Rust verification suites (71 tests)
    ├── engine_integration.rs   # End-to-end async mock-broker FSM & reversal tests
    └── formal_verification.rs  # Adversarial property proofs across all 7 theorems
```

---

## 🛠️ How to Run

### Prerequisites
* **Docker / Podman** (used to build/test the static `rust:alpine` binary and run the hardened container).
* **Alpaca API Keys** (Paper or Live).

### 1. Setup Environment
Ensure your `.env` file contains your Alpaca keys:
```bash
End point: https://paper-api.alpaca.markets/v2
Key: YOUR_ALPACA_KEY_ID
Secret: YOUR_ALPACA_SECRET_KEY
```

### 2. Configure Strategy (`params.json`)
Illustrative configuration schema *(example placeholder values — calibrate and validate parameters on historical data before deploying)*:
```json
{
  "symbol": "SOL/USD",
  "level": 0.10,
  "max_shares": 0.05,
  "min_margin": 0.0050,
  "max_margin": 0.0250,
  "exit_fair_discount": 0.0010,
  "min_entry_spacing_seconds": 120,
  "cycle_seconds": 30,
  "hidden_mm_timeout_seconds": 20,
  "stale_order_max_age_seconds": 43200,
  "kalman": {
    "q_base": 1.0e-7,
    "r_base": 1.0e-6,
    "spread_weight": 2.0,
    "adapt_lambda": 0.20
  },
  "regime_sizing": {
    "min_notional_usd": 1000.0,
    "max_notional_usd": 5000.0,
    "min_total_exposure_usd": 5000.0,
    "max_total_exposure_usd": 20000.0,
    "ema_fast_cycles": 720,
    "ema_slow_cycles": 5760,
    "vol_cycles": 720,
    "sigmoid_k": 2.0,
    "sigmoid_center": 0.25,
    "ramp_up_alpha": 0.01,
    "stale_cooldown_cycles": 1440,
    "bear_stale_order_max_age_seconds": 14400
  }
}
```

### 3. Run Rust Test & Formal Verification Suite
Validate all 71 unit, integration, and formal-verification tests with zero warnings via `rust:alpine`:
```bash
make rust-test
```

### 4. Build & Run Live Trading

**Option A: Containerized via Docker / Podman**
```bash
make docker-build
make docker-run
```

**Option B: Static Release Binary**
```bash
make rust-build
./target/release/anomalies-trading-engine --params params.json --env .env --data data
```

---

## 📊 Live Overnight Test Results (`SOL/USD`)

During a 7.7-hour continuous live test on Alpaca Paper Trading:
* **Total Cycles:** ~924 consecutive 30-second cycles without a single crash or memory leak.
* **Anomalies Detected:** 20 Market Hunt opportunities.
* **Executed Trades:** 10 filled and completed hunts.
* **Canceled Orders:** 10 orders canceled at 20 seconds with 0 leftover exposure.
* **Win Rate:** 100.0%.
* **Max Drawdown:** 0.0% (<span>$</span>0.00).
* **Net Realized P&L:** +<span>$</span>1.47 USD (on 1-unit lot sizes).

---

## 🌐 Live Public Monitoring & Cloud Deployment

The system is deployed on an autonomous cloud instance operating 24/7. Anyone can observe real-time telemetry, live execution orders, and quantitative metrics directly in their browser:

👉 **[https://adria-trading-bot.duckdns.org/](https://adria-trading-bot.duckdns.org/)**

### 📈 What You Can Observe Live
* **Real-Time Fair Price Tracking:** Discrete 1D Adaptive Kalman Filter state estimation overlaid against Live Bid, Ask, and Midpoint every 30 seconds.
* **Microstructure Margins:** Live computation of the market undervaluation margin against the dynamic entry threshold.
* **Execution Analytics:** Cumulative P&L curves, win rates, historical trade executions, and Sharpe ratio updated continuously.
* **Circuit Breakers:** Real-time monitoring of active risk margins against the maximum allowable spread thresholds.

### 🛡️ Production Security Architecture
The public dashboard is protected by an enterprise-grade, multi-layered defensive posture:
1. **SSL/TLS Encryption & HTTP/2:** Full end-to-end encryption with official **Let's Encrypt** certificates and automatic HTTP-to-HTTPS upgrades with HSTS enabled (`Strict-Transport-Security: max-age=31536000`).
2. **Anti-DDoS & Rate Limiting:** Edge protection via Nginx (`limit_req_zone` 10 req/s, burst 15, max 12 concurrent connections) returning custom `HTTP 429` on traffic spikes.
3. **HTTP Method Whitelisting:** Strictly limited to `GET` and `HEAD` requests (rejecting all write attempts with `HTTP 405`).
4. **Exploit & Scanner Shields:** Immediate `HTTP 403` blocking of directory traversal probes (`../`), dotfiles (`.env`, `.git`), sensitive file extensions (`.json`, `.py`, `.sql`), and known automated vulnerability scanners (`sqlmap`, `nikto`, `nmap`).
5. **Operating System Sandboxing:**
   * The live trading engine runs under the dedicated user `adria`, with Alpaca API secrets hardened to `chmod 0600`.
   * The web dashboard executes as an unprivileged system daemon (`traderweb`, `/usr/sbin/nologin`) with `ProtectHome=yes`, `ProtectSystem=strict`, and reads metrics exclusively through a read-only Linux kernel bind mount (`ro,nosuid`).

---

## 🤖 Engineering Methodology & Multi-Agent Autonomous Development

This system was engineered from inception to production using a collaborative **Multi-Agent Autonomous Development Workflow**, governed by [`AGENTS.md`](AGENTS.md) (**Rust-only** for all operational trading code and mandatory **branch-first** validation before merging):

```mermaid
flowchart TD
    Spec["1. Specification & Engineering Rules<br/>AGENTS.md & SPECIFICATION.md"] --> Agent1["Quantitative & Adversarial Research Agents<br/>- 180-Day Multi-Regime Calibration<br/>- Iterative Adversarial Review & Bootstrap<br/>- Formal Mathematical Verification (7 Theorems)"]
    Spec --> Agent2["Rust Systems & DevOps Security Agents<br/>- Rust 2021 + Tokio + rust_decimal Engine<br/>- Systemd Sandboxing (traderweb & adria)<br/>- Nginx Edge Defense & Let's Encrypt SSL"]
    Agent1 --> Core["Production Rust Engine (v2.1)<br/>- 4-Step Reconciliation FSM & Fee-Safe Exits<br/>- Regime-Adaptive Sizing & Reversal Hygiene<br/>- 71/71 Rust Tests + Clippy 0 Warnings"]
    Agent2 --> Cloud["Cloud Deployment & Hardened Public Edge<br/>- 24/7 Autonomous Service Daemons<br/>- Read-Only Kernel Bind Mount Isolation<br/>- HTTPS Public Telemetry Dashboard"]
    Core --> Live["24/7 Live Alpaca Paper Trading<br/>https://adria-trading-bot.duckdns.org/"]
    Cloud --> Live


    style Spec fill:#2b5c8f,stroke:#333,stroke-width:2px,color:white
    style Agent1 fill:#e65c00,stroke:#333,stroke-width:2px,color:white
    style Agent2 fill:#6f42c1,stroke:#333,stroke-width:2px,color:white
    style Core fill:#198754,stroke:#333,stroke-width:2px,color:white
    style Cloud fill:#0d6efd,stroke:#333,stroke-width:2px,color:white
    style Live fill:#20c997,stroke:#333,stroke-width:2px,color:white
```

### 1. Specification & Engineering Governance (`AGENTS.md` & `prompt engineering/`)
Before writing or modifying operational code, strict mathematical and systems directives were established:
* **Core Trading Protocol:** Discrete 30-second market sampling, strict non-crossing "HiddenMM" maker entry with fresh pre-order quotes, fee-safe discounted exits, and regime-aware stale liquidation.
* **Non-Linear Regime-Adaptive Sizing:** Combines the asymptotic deviation curve $`\text{Factor}(x) = 1 - \left(1 - x^{\text{level}}\right)^{1/\text{level}}`$ with volatility-normalized USD notional and concurrent exposure caps.
* **Strict Risk & Workflow Policies:** Circuit breaker ceilings (`max_margin`), post-fill entry cooldowns, Rust-only operational code, and mandatory branch-first testing prior to merging.

### 2. Multi-Agent Autonomous Collaboration
Specialized AI agents collaborate across distinct roles to research, challenge, implement, and verify every change:

* **Quantitative Research & Adversarial Review Agents:**
  * **Multi-Regime Research:** Modeled short-horizon stochastic dynamics (Adaptive 1D Kalman vs. OU/EMA) and ran multi-regime empirical studies with iterative adversarial critics challenging overfitting, liquidity impact, fee floors, and bull-to-bear reversals.
  * **Formal Mathematical Verifier:** Independently audits every pricing, sizing, Kalman, and FSM invariant with adversarial property-based proofs (`tests/formal_verification.rs`).

* **Rust Systems & Production Security Architects:**
  * **Rust Engine Architecture:** Built the unified static MUSL binary (`Rust 2021 + Tokio + rust_decimal`) with exact fee-floor pricing, `CFEE` reconciliation, and an 8-state fault-tolerant reconciliation FSM.
  * **OS-Level Sandboxing & Edge Defense:** Configured isolated systemd daemons (`anomalies-bot.service` and `anomalies-dashboard.service`), unprivileged `traderweb` read-only bind mounts (`ro,nosuid`), Nginx rate limiting/WAF, and Let's Encrypt HTTPS/HSTS at `https://adria-trading-bot.duckdns.org/`.

### 3. Verification & Live Validation
* **100% Rust Verification Pass:** `cargo clippy --all-targets -- -D warnings` (0 warnings), **`71/71` tests passing** (`26` unit + `20` async mock-broker integration + `25` formal verification tests covering all 7 theorems), and clean static release build via Docker `rust:alpine`.
* **Live Continuous Execution:** Validated 24/7 on Alpaca Paper Trading for `SOL/USD` with zero crashes, zero memory leaks, and full crash-safe state persistence across restarts.

---

*Disclaimer: This software is provided strictly for quantitative research, educational, and personal experimentation purposes. It does not constitute financial, investment, or trading advice, nor a recommendation or solicitation to invest in or use this bot. You are solely responsible for your own trades, parameter choices, and financial decisions. Ensure all parameters are thoroughly tested on paper accounts before deploying real capital.*

