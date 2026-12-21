# Project Rules & Guidelines (Single Source of Truth)

## Tech Stack
- **Language / Build:** Rust (edition `2024`), Cargo — single binary crate (`rust-token-budget-and-rule-audit`)
- **Dependencies:** Pure `std` baseline (ask before adding crates such as `clap`, `serde`, `serde_json`)
- **Structure:** `src/` (CLI modules) + `tests/` (fixtures & integration tests)
- **Test/Lint/Fmt:** `cargo test`, `cargo clippy`, `cargo fmt`

## Commands (รันเฉพาะโมดูล/เทสต์ที่แก้ก่อนเสมอเพื่อประหยัด Output)
- Check: `rtk cargo check`
- Unit Test (single): `rtk cargo test <module_or_test_name>`
- All Tests: `rtk cargo test`
- Lint: `rtk cargo clippy --all-targets -- -D warnings`
- Format check: `rtk cargo fmt --check`
- Run (self-audit): `rtk cargo run -- .`

## Token-Saving CLI Rule (RTK)
- For non-hooked agents (e.g., Antigravity, OpenCode, Codex, Gemini), prefix noisy shell commands (`git status`, `git diff`, `git log`, `ls`, `grep`, test runners, build logs) with `rtk` (e.g., `rtk git diff`, `rtk ls`, `rtk cargo test`) when available to minimize output tokens.

## Core Principles (Karpathy Guidelines)
1. **Think Before Coding:** ระบุสมมติฐานและทางเลือกให้ชัด หากโจทย์กำกวมหรือมีหลายแนวทางให้ถามก่อน อย่าเดาแล้วเขียนยาว
2. **Simplicity First:** เขียนโค้ดเท่าที่จำเป็นเพื่อแก้โจทย์ ห้าม over-engineer, ห้ามสร้าง abstraction/helper เผื่ออนาคตที่ไม่ได้สั่ง
3. **Surgical Changes:** แก้เฉพาะบรรทัดและไฟล์ที่เกี่ยวข้องกับงาน ห้าม refactor โค้ดเดิมที่ไม่ได้ขอ และห้ามลบไฟล์/รีเซ็ต git โดยไม่ถาม
4. **Goal-Driven Execution:** ทุกงานต้องมีเงื่อนไขตรวจสอบ (Test / Type check / Repro step) แปลงโจทย์เป็นขั้นตอนที่ยืนยันผลได้จริงก่อนจบงาน

## Model Routing (3-Tier Setup)
| Tier / Role | Tool / Model | หน้าที่หลัก | ข้อห้าม (Do NOT Use For) |
|---|---|---|---|
| **Tier 1: Advisor** | **Antigravity (`Helium`)** | วางแผน Architecture, แตกงาน, Review diff/edge case, วิเคราะห์บั๊กที่แก้ไม่ตก | อ่าน log ยาวๆ ดิบๆ, ค้นหาไฟล์ทั้งโปรเจกต์, สรุปเอกสาร |
| **Tier 2: Worker** | **Antigravity (`Helium`)** | ลงมือเขียนโค้ดตามแผน, แก้บั๊ก, เขียน Test, ส่ง diff | แก้โค้ดข้ามขอบเขตที่ยังไม่ผ่านการยืนยันแผน (สำหรับงานใหญ่) |
| **Tier 3: Assistant** | **OpenCode (`DeepSeek v4.1 flash`)** | ค้นหาไฟล์/บริบท, อ่านและสรุปไฟล์/log ยาวๆ, แก้ typo/boilerplate, อัปเดตเอกสารและ `.ai/HANDOFF.md` | ตัดสินใจ Architecture หรือแก้ logic ซับซ้อนหลายไฟล์ |

### Escalation & Handoff Rules
- **Offload First (ประหยัดโควตา Helium):** งานกวาดอ่านไฟล์ สรุป error log ยาวๆ อัปเดต README/HANDOFF ให้โยนให้ **OpenCode (`DeepSeek v4.1 flash`)** ทำก่อนเสมอ
- **Single-Tool Flow สำหรับงานโค้ด:** ให้ **Antigravity (`Helium`)** คุมทั้งการวางแผน (Advisor) และลงมือเขียน (Worker) โดย **แยกแชทหรือแยกขั้นชัดเจน** (Plan → Confirm → Implement) เพื่อกัน context ปนกัน
- **Escalate Up:** หากติดปัญหาเดิมเกิน **2 รอบ** ให้หยุด สรุปสิ่งที่ลองแล้วลง `.ai/HANDOFF.md` แล้วเปิดแชทใหม่ในโหมด **Advisor**
- **CLI Compression:** ทั้งสองตัวให้เรียกคำสั่งที่ output ยาวผ่าน `rtk` (เช่น `rtk git diff`, `rtk cargo test`, `rtk ls`)

## Context & Rules Map
- อ่าน `CONTEXT.md` เมื่อต้องการภาพรวมโปรเจกต์, Core Entities, โครงสร้างไฟล์ หรือสถานะงานปัจจุบัน
- อ่าน `DESIGN.md` เมื่อต้องเพิ่ม/แก้โมดูล CLI, error handling, exit codes หรือ output schema
- อ่าน `PLAN.md` เมื่อต้องการดูลำดับ Phase/Task และเกณฑ์ตรวจสอบแต่ละงาน

## Hard Constraints
- ห้ามอ่านหรือแก้ไฟล์ใน `.claudeignore` / `.aiignore` และ `.env*`
- ห้ามลง package / crate ใหม่โดยไม่ขออนุญาตก่อน
- หากลองแก้ปัญหาเดิมเกิน 2 รอบแล้วไม่ผ่าน ให้หยุด สรุปสิ่งที่ลองแล้ว และถามแนวทางใหม่
