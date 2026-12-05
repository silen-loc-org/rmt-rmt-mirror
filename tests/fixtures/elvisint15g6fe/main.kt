package p

fun f(m: Map<String, Int>, k: String): Int = m[k] ?: 0
fun g(m: Map<String, Int>, k: String): Int { return m[k] ?: 1 }
