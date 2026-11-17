fun parse(text: String): Int? {
    for (i in 0..2) {
        try {
            return text.length + i
        } catch (_: Exception) {
        }
    }
    return null
}

fun main(args: Array<String>) {
    println(parse("1"))
}
