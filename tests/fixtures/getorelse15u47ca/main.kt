fun parse(s: String): Int = s.trim().toInt()

fun main() {
    val ok = runCatching { parse("8") * 2 }.getOrElse { 0 }
    println(ok)
    val bad = runCatching { parse("x") }.getOrElse { -1 }
    println(bad)
}
