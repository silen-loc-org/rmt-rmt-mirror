fun parse(text: String): Int? {
    try {
        return text.length
    } catch (_: Exception) {
    }
    return null
}

fun main(args: Array<String>) {
    println(parse("1"))
}
