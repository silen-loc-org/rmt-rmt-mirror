// Sequences of Double, Char and Boolean literals (row 15u35f2a2a).
fun doubles(): Sequence<Double> = sequence {
    yield(1.5)
    yield(-2.25)
    yield(3.0e10)
}

fun chars(): Sequence<Char> = sequence {
    yield('a')
    yield('z')
}

fun flags(): Sequence<Boolean> = sequence {
    yield(true)
    yield(false)
}

fun main() {
    println(doubles().toList())
    println(chars().toList())
    println(flags().toList())
}
