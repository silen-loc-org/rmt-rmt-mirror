fun gen(): Sequence<Int> = sequence {
    var i = 0
    while (true) {
        yield(i)
        i++
    }
}

fun main() {
    println(gen().take(5).toList())
}
