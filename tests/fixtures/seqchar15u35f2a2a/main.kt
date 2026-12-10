fun gen(): Sequence<Char> = sequence {
    yield('a')
    yield('b')
}

fun main() {
    println(gen().toList())
}
