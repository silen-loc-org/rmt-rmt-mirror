fun quiet(text: String) {
    try {
        println(text.length)
    } catch (_: Exception) {
    }
}

fun main(args: Array<String>) {
    quiet("x")
}
