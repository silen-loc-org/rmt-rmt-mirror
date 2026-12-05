fun matcher(pattern: String): (String) -> String = pattern.toRegex().run { { s: String -> matchEntire(s)?.value ?: "none" } }

fun main() {
    println(matcher("a+")("aaa"))
    println(matcher("a+")("b"))
}
