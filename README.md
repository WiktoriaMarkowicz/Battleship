# 🛳️ Battleship Game (Rust + Axum + Yew)

A two-player Battleship game implemented entirely in Rust, featuring:

- **Backend server** using Axum (async HTTP),
- **Frontend** in Rust using Yew + WebAssembly,
- Full turn-based game logic, including ship placement, validation, shooting, sinking, and win condition.

This project represents **Part 1** of a two-stage assignment.  
All essential game mechanics and UI are implemented here. Part 2 will introduce more advanced networking features.

---

## Features Implemented in Part 1

### Game Mechanics
- Two players: **Player1** and **Player2**.
- Standard Battleship fleet for each player:
  - 1 ship of length 4  
  - 2 ships of length 3  
  - 3 ships of length 2  
  - 4 ships of length 1  
- Ships must:
  - Be straight (vertical or horizontal),
  - **Not touch each other**, even diagonally.
- Shooting logic:
  - Hit  
  - Miss  
  - Sunk (entire ship destroyed)  
  - Win (last ship destroyed)  
  - Already shot  
  - Invalid coordinate  
  - Out-of-turn handling  
- Full backend validation.


## HTTP Endpoints

### Five HTTP endpoints implemented in the backend:

- **GET /health** – returns basic server status  
- **GET /state** – returns the full game state  
- **POST /join** – assigns the client as Player1 or Player2  
- **POST /place** – places ships on the player's board  
- **POST /shoot** – performs a shot at given coordinates   

---

## Frontend (Yew + WebAssembly)

Players can:

- join the game  
- place ships by clicking cells  
- confirm ship placement  
- shoot at the opponent's board  
- view:
  - both boards  
  - current game phase  
  - whose turn it is  
  - win/loss status  

Additional frontend features:

- Automatic `/state` polling every 1 second
- Immediate state refresh after any action  
- Enemy ships are hidden on the opponent board  

---

## Technologies Used

- **Rust**  
- **Axum**  
- **Tokio**  
- **Yew**  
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

## Part 2 – Planned extensions

Part 2 will enhance the project with real-time networking, multiple rooms, and a more advanced user experience.

---

### 1. WebSockets for live updates

Replace periodic polling with real-time server push:

- ship placement updates  
- live hit/miss notifications  
- sunk ship events  
- turn changes appear instantly  

This will make gameplay feel much more responsive.

---

### 2. Multiple Game Rooms

Introduce persistent storage for multiple parallel games:

- each game will have a unique ID (UUID)
- players can create private rooms
- players can join existing matches by sharing the game link

This allows many independent Battleship games to run simultaneously.

---

### 3. Player Authentication

Use secret tokens to ensure:

- only the correct player can view their own ships
- unauthorized users cannot impersonate a player
- spectators cannot cheat by viewing hidden information

---

### 4. Advanced UI Improvements
Planned frontend enhancements:

- drag & drop ship placement
- hover highlighting for ship previews
- animations for hits, misses, and sunk ships
- a game lobby screen with active rooms