fun parse(s: String): Int = try { s.toInt() } catch (e: NumberFormatException) { -1 } finally { println("parsed $s") }
fun main() { println(parse("12")); println(parse("x")) }
