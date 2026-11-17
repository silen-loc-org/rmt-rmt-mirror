fun values(headers: List<Pair<String, String>>): List<String> = headers.map { it.first }

fun main(args: Array<String>) {
    println(values(listOf("a" to "b")))
}
