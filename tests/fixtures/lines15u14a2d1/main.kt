fun main() { try { throw IllegalStateException("boom") } finally { println("fin") } }
