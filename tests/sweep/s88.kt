fun check(x: Int): String { require(x > 0) { "neg" }; return "ok" }
fun main() { println(check(1)); try { check(-1) } catch (e: IllegalArgumentException) { println(e.message) } }
