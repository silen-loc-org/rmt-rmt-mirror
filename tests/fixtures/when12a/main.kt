fun label(n: Int): String = when (n) {
    1 -> "one"
    2 -> "two"
    else -> "many"
}

fun sign(n: Int): Int {
    when (n) {
        0 -> return 0
        else -> return 1
    }
}

fun single(n: Int): Int = when (n) {
    7 -> 1
    else -> 2
}

fun ifzero(n: Int): Int {
    if (n == 0) return 5
    return 6
}

fun sparse(n: Int): Int = when (n) {
    1 -> 10
    100 -> 20
    else -> 30
}

fun multi(n: Int): Int = when (n) {
    1, 2 -> 10
    3 -> 20
    else -> 30
}

fun stmt(n: Int): Int {
    when (n) {
        1 -> return 10
        2 -> return 20
        else -> return 30
    }
}

fun stmt2(n: Int) {
    when (n) {
        1 -> println("a")
        2 -> println("b")
    }
}

fun main() {
    println(label(1))
    println(label(5))
    println(sign(0))
    println(single(7))
    println(ifzero(0))
    println(sparse(100))
    println(multi(2))
    println(stmt(2))
    stmt2(1)
}
