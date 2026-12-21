fun pairs(): Iterator<Int> = iterator {
    var total = 0
    for (k in 1..3) {
        total = total + k
        yield(total)
    }
}

fun main() {
    println(pairs().asSequence().toList())
}
