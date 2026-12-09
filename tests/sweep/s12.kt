fun main() { try { throw IllegalStateException("boom") } catch (e: IllegalStateException) { println(e.message) } finally { println("fin") } }
