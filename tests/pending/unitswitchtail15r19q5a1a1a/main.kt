fun m4(n: Int) {
    when (n) {
        1 -> { Unit }
        2 -> { println(2) }
        else -> { println(n) }
    }
    println(n)
}

fun m7(n: Int): () -> Unit = {
    when (n) {
        1 -> { Unit }
        2 -> { println(2) }
        else -> { println(n) }
    }
}

fun m8(n: Int) {
    run {
        when (n) {
            1 -> { Unit }
            2 -> { println(2) }
            else -> { println(n) }
        }
    }
}

fun t1(n: Int) {
    run { when (n) { 1 -> { Unit }; 2 -> { println(2) }; else -> { println(n) } } }
    println(n)
}

fun s1(s: String) {
    val y = when (s) { "a" -> { Unit }; "b" -> { println(2) }; else -> { println(s) } }
    println(y)
}

fun main() {
    m4(1); m4(2); m4(3)
    m7(1)(); m7(2)(); m7(3)()
    m8(1); m8(2); m8(3)
    t1(1); t1(2); t1(3)
    s1("a"); s1("b"); s1("c")
}
