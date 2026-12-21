enum class E { A, B, C }

fun w3(n: Int) {
    val y = when (n) { 1 -> { Unit }; 2 -> { println(2) }; else -> { println(n) } }
    println(y)
}

fun w6(n: Int) {
    val y = when (n) { 1 -> Unit; 5 -> println(2); else -> println(n) }
    println(y)
}

fun e1(e: E) {
    val y = when (e) { E.A -> { Unit }; E.B -> { println(2) }; else -> { println(e) } }
    println(y)
}

fun m1(n: Int) {
    val y = when (n) {
        1 -> { Unit }
        2 -> { println(2) }
        else -> { println(n) }
    }
    println(y)
}

fun m2(n: Int) {
    val y = when (n) {
        1 -> Unit
        5 -> println(2)
        else -> println(n)
    }
    println(y)
}

fun m3(n: Int) {
    val y = when (n) {
        1 -> {
            Unit
        }
        2 -> {
            println(2)
        }
        else -> {
            println(n)
        }
    }
    println(y)
}

fun m5(s: String) {
    val y = when (s) {
        "a" -> { Unit }
        "b" -> { println(2) }
        "c" -> { println(3) }
        else -> { println(s) }
    }
    println(y)
}

fun m6(e: E) {
    val y = when (e) {
        E.A -> { Unit }
        E.B -> { println(2) }
        else -> { println(e) }
    }
    println(y)
}

fun m9(n: Int) {
    val y = when (n) {
        1 -> { Unit }
        2 -> { Unit }
        else -> { Unit }
    }
    println(y)
}

fun m10(n: Int) {
    val y = when (n) {
        1 -> { Unit }
        2 -> { println(2) }
        3 -> { println(3) }
        else -> { println(n) }
    }
    println(y)
}

fun main() {
    w3(1); w3(2); w3(3)
    w6(1); w6(5); w6(7)
    e1(E.A); e1(E.B); e1(E.C)
    m1(1); m1(2); m1(3)
    m2(1); m2(5); m2(7)
    m3(1); m3(2); m3(3)
    m5("a"); m5("b"); m5("c"); m5("d")
    m6(E.A); m6(E.B); m6(E.C)
    m9(1); m9(2); m9(3)
    m10(1); m10(2); m10(3); m10(4)
}
