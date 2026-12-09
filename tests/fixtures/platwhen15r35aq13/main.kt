fun ai(n: Int) = Integer.valueOf(n)

fun one(n: Int): Int = when (ai(n)) {
    1 -> 10
    else -> 20
}

fun four(n: Int): Int = when (ai(n)) {
    1 -> 10
    2 -> 30
    3 -> 40
    4 -> 50
    else -> 20
}

fun main() {
    println(one(4))
    println(four(4))
}
