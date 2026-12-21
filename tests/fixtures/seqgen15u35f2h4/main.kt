class Ticker(private val label: String) {
    fun ticks(n: Int): Sequence<String> = sequence {
        for (i in 1..n) {
            yield("$label#$i")
        }
        yield("$label done")
    }
}

fun main() {
    println(Ticker("t").ticks(2).toList())
}
