fun f(m: MutableMap<String, Int>) { m["b"] = (m["a"] ?: 0) + 1 }
fun g(m: MutableMap<String, Int>) { m["b"] = (m["a"] ?: 0) }
fun main() { val m = mutableMapOf("a" to 1); f(m); g(m); println(m) }
