# 🚀 Polymarket SOTA Arb Bot: Beginner's Deployment Guide

This guide will walk you through deploying your industrial-grade Polymarket arbitrage bot from scratch.

## 🏗️ Architecture Overview
- **Core Engine (Rust):** High-performance detection logic using WebSockets and the CLOB API.
- **Monitoring Dashboard (Next.js):** Real-time visualization of opportunities and bot status.

---

## 🛠️ Prerequisites
1. **Rust & Cargo:** Install from [rustup.rs](https://rustup.rs/)
2. **Node.js & npm:** Install from [nodejs.org](https://nodejs.org/)
3. **Polymarket Account:** You need a Polymarket account with some USDC on Polygon.

---

## 🚦 Step 1: Environment Setup
1. Create a `.env` file in the root directory (refer to `.env.example`).
2. **Get your API Keys:**
   - Go to [clob.polymarket.com/api-keys](https://clob.polymarket.com/api-keys)
   - Generate an API Key, Secret, and Passphrase.
3. **Private Key:** Export your Polygon private key from your wallet (e.g., MetaMask). **Never share this!**

---

## 🦀 Step 2: Build the Rust Backend
1. Open your terminal and navigate to the `bot-backend` folder:
   ```bash
   cd bot-backend
   ```
2. Build the optimized release binary:
   ```bash
   cargo build --release
   ```
   *Note: This might take a few minutes as it compiles dependencies.*

---

## 🌐 Step 3: Launch the Monitoring Dashboard
1. Navigate back to the root directory:
   ```bash
   cd ..
   ```
2. Install frontend dependencies:
   ```bash
   npm install
   ```
3. Start the development server:
   ```bash
   npm run dev
   ```
4. Open [http://localhost:3000](http://localhost:3000) in your browser.

---

## 🤖 Step 4: Run the Bot
1. In a new terminal window, execute the compiled Rust bot:
   ```bash
   ./bot-backend/target/release/polymarket-arb-bot
   ```
2. Watch the terminal for live arbitrage logs.
3. Use the dashboard to visualize the data and "Deep Scan" for irregularities.

---

## ⚠️ Critical Strategy Notes
- **Fees & Slippage:** Arbitrage profit must be > 1% to cover Polygon gas and CLOB slippage.
- **Liquidity:** The bot records "mid-price" mismatches. Always check the Order Book depth before manually executing large trades.
- **Hot Wallet:** Use a dedicated wallet for the bot with limited funds for safety.

---

## 🛡️ Troubleshooting
- **Rate Limits:** If you see 429 errors, reduce the number of markets you are subscribing to in `main.rs`.
- **WS Connection:** Ensure your internet connection is stable; the bot has auto-reconnection logic but high-frequency data requires low jitter.

---
**Happy Arbitraging!** 💸
