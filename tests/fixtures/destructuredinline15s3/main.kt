private val PAIR = Regex("([a-z]+)=([a-z]*)")

fun parse(value: String): String {
    val result = PAIR.matchEntire(value) ?: throw RuntimeException("Invalid: $value")
    val (key, rest) = result.destructured
    return key + rest
}

fun first(value: String): String {
    val m = PAIR.matchEntire(value) ?: return ""
    return m.destructured.component2()
}

fun auth(value: String): String {
    val (a, b) = PAIR.matchEntire(value)?.destructured
        ?: throw RuntimeException("Invalid: $value")
    return a + b
}

fun main() {
    println(parse("a=b"))
    println(first("c=d"))
    println(auth("e=f"))
}
