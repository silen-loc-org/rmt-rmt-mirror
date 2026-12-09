class MyEx(msg: String) : Exception(msg)
fun main() { try { throw MyEx("m") } catch (e: Exception) { println("${e::class.simpleName} ${e.message}") } }
