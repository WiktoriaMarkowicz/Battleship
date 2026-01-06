# 🛳️ Battleship Game (Rust + Axum + Yew)

A two-player Battleship game implemented entirely in Rust, featuring:

- **Backend server** built with Axum (async HTTP + WebSockets),
- **Frontend** written in Rust using Yew and WebAssembly,
- Full turn-based Battleship gameplay with real-time updates.

The project was developed as a **two-stage assignment**.  
Both **Part 1 (core gameplay)** and **Part 2 (networking and UI extensions)** are fully implemented.

---

## Part 1 – Core Game Mechanics

### Game Rules
- Two players: **Player1** and **Player2**
- Standard Battleship fleet for each player:
  - 1 ship of length 4  
  - 2 ships of length 3  
  - 3 ships of length 2  
  - 4 ships of length 1
- Ship placement rules:
  - Ships must be straight (horizontal or vertical),
  - Ships must **not touch**, including diagonally.
- Shooting logic:
  - Hit  
  - Miss  
  - Sunk (entire ship destroyed)  
  - Win (last ship destroyed)  
  - Already shot  
  - Invalid coordinate  
  - Out-of-turn handling
- All rules are **validated on the backend**, which acts as the single source of truth.

---

## Backend API

### HTTP Endpoints

- **GET /health**  
  Returns basic server status.

- **POST /games**  
  Creates a new game room and returns its UUID.

- **GET /games**  
  Returns a list of active game rooms (used by the lobby).

- **POST /games/:id/join**  
  Assigns the client as Player1 or Player2 and returns a secret auth token.

- **GET /games/:id/state**  
  Returns the game state **masked for the requesting player** (requires token).

- **POST /games/:id/place**  
  Places ships for the authenticated player (requires token).

- **POST /games/:id/shoot**  
  Performs a shot at the given coordinates (requires token).

---

## Part 2 – Networking and UI Extensions (Implemented)

### 1. Real-Time Updates with WebSockets

Periodic polling has been replaced with **event-driven WebSocket communication**.

The server emits domain-level events, including:
- ship placement updates,
- shot results (hit / miss),
- sunk ship notifications,
- turn changes,
- game start and game over events.

---

### 2. Multiple Game Rooms

- Each game runs in an independent room identified by a **UUID**.
- Players can create private rooms.
- Players can join existing games by sharing a direct link or room ID.
- Multiple games can run in parallel on the server.

---

### 3. Player Authentication and Authorization

- Each player receives a **secret per-room token** upon joining.
- Tokens are required for all gameplay actions and WebSocket connections.
- Player identity is derived exclusively from the token.
- The backend masks opponent ship positions when returning game state.
- Unauthorized access and player impersonation are prevented.

---

### 4. Frontend User Interface Improvements

- Lobby screen displaying active rooms.
- Ship placement with:
  - hover-based previews,
  - selectable ship length,
  - rotation (horizontal / vertical).
- Animated feedback for:
  - hits,
  - misses,
  - sunk ships.
- Fully event-driven UI updates via WebSockets.

---

## Frontend (Yew + WebAssembly)

Players can:
- create or join game rooms,
- place and confirm ships,
- fire shots on the opponent’s board,
- observe real-time game progress,
- see game phase, turn information, and final outcome.

Enemy ship positions remain hidden throughout gameplay.

---

## Technologies Used

- **Rust**
- **Axum**
- **Tokio**
- **Yew**
- **WebAssembly**
- **Trunk**
- **Serde**

---

## How to Run the Project

### Run the backend
```bash
cargo run -p battleship-server
```

### Run the frontend
```bash
cd frontend
trunk serve --open
```