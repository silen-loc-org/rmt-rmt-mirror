fun primes(): Sequence<Int> = sequence {
    var n = 2
    while (true) {
        if ((2 until n).none { n % it == 0 }) yield(n)
        n++
    }
}

fun main() {
    println(primes().take(8).toList())
}
