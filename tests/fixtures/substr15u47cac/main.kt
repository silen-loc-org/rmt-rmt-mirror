fun main() {
    val text = runCatching { "abc".substring(5) }.getOrElse { e -> "fail:${e.javaClass.simpleName}" }
    println(text)
}
