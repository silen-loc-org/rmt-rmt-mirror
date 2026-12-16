// Library inline bodies with a `when (val x = ..)` subject (`getOrElse`): the subject stays on the stack,
// so the lambda's parameter takes the next slot after the body's locals.
fun parse(s: String): Int = s.trim().toInt()

fun pick(s: String, fallback: Int): Int {
    val value = runCatching { parse(s) * 3 }.getOrElse { fallback + 1 }
    val label = runCatching { parse(s) }.getOrElse { -fallback }
    return value + label
}

fun main() {
    val ok = runCatching { parse("8") * 2 }.getOrElse { 0 }
    println(ok)
    val bad = runCatching { parse("x") }.getOrElse { -1 }
    println(bad)
    for (s in listOf("4", "zz", " 7 ")) println("pick($s)=${pick(s, 5)}")
    val text = runCatching { "abc".substring(5) }.getOrElse { e -> "fail:${e.javaClass.simpleName}" }
    println(text)
}
