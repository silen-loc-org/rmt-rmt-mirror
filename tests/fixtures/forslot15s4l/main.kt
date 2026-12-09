fun a(): Int { var n = 0; for (f in listOf("a", "b")) { n += f.length }; return n }
fun b(): Int { val l = listOf("a", "b"); return l.size }
fun c(s: String): String? { for (f in listOf("a", "b")) { try { return f + s } catch (_: Exception) { } }; return null }
fun d(): Int { for (f in listOf("a", "b")) { return f.length }; return 0 }
fun main() { println(a() + b() + d()); println(c("x")) }
