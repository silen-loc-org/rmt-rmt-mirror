fun parse(value: String): Int {
    val values = value.split(" ", limit = 3)
    val code = values[1].toIntOrNull() ?: throw IllegalArgumentException("Invalid status: ${values[1]}")
    return code
}

fun third(xs: List<Int>): Int = xs.getOrElse(2) { 0 } + 1

class Status(val code: Int, val text: String)

fun status(values: List<String>, code: Int): Status = Status(code, values.getOrElse(2) { "" })

fun main() {
    println(status(listOf("a"), 7).text.length)
    println(parse("HTTP/1.1 200 OK"))
    println(third(listOf(1, 2, 3)))
}
