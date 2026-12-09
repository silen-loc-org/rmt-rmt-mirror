fun main() { try { println("a") } catch (e: IllegalStateException) { println(e.message) } finally { println("fin") } }
