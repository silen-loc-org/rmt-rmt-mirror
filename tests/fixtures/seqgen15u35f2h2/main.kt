fun gen(n: Int): Sequence<Int> = sequence {
    var i = 0
    while (i < n) {
        yield(i)
        i++
    }
}

fun main() {
    println(gen(4).toList())
}
