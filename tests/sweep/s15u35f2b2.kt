fun counter(): Sequence<Int> = sequence {
    var n = -2
    while (true) {
        yield(n * 2)
        n++
    }
}

fun main() {
    println(counter().take(3).toList())
}
